//! Tilgangsstyring for super admin: rettighetene (katalogen, per Drengr) og
//! rollene (samlinger av rettigheter). Alt forvaltes her; Drengene spør
//! Kontakter.
//! Endringer krever bekreftet innlogging (`krev_bekreftet`).
//!
//! En agent som kobler en Drengr til innloggingen, registrerer rettighetene
//! til Drengr'en selv fra kommandolinjen (`registrer_rettighet`). Hvem som
//! får dem, bestemmer super admin ved å legge dem i roller. Hver rettighet
//! viser når den sist ble endret og av hvem.

use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::Json;
use serde_json::{json, Map, Value};
use sqlx::{PgConnection, PgPool};

use crate::feil::{id_fra, Feil};
use crate::firma::{json_fra, objekt, tekst_liste, valgfri_bool};
use crate::tilgang::{Innlogget, ALT};
use crate::{hendelse, normaliser, Tilstand};

/// Rollene der Kontakters egne rettigheter står fast. De kan få nytt navn,
/// og de kan få rettigheter hos andre Drengir (Jørn 29.12.2026). Det gjør
/// super admin i flaten, ikke en agent fra kommandolinjen.
const FASTE: [&str; 2] = [SUPER_ADMIN, "firma-admin"];
const SUPER_ADMIN: &str = "super-admin";

/// Kontakters egne rettigheter i en liste (`kontakter:…`).
fn egne(rettigheter: &[String]) -> Vec<&String> {
    rettigheter.iter().filter(|r| r.starts_with("kontakter:")).collect()
}

pub async fn rettigheter(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
) -> Result<Json<Value>, Feil> {
    inn.krev_super()?;
    let tekst: String = sqlx::query_scalar(
        "select coalesce(json_agg(r order by r.drengr, r.slug), '[]'::json)::text from ( \
           select slug, drengr, navn, aktiv, endret, endret_agent, \
                  (select p.navn from person p where p.id = x.endret_av) as endret_av_navn, \
                  (select count(*) from rolle_rettighet rr where rr.rettighet = x.slug) as antall_roller \
           from rettighet x) r",
    )
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json_fra(tekst)))
}

const RETTIGHET_JSON: &str = "json_build_object('slug', x.slug, 'drengr', x.drengr, 'navn', x.navn, \
    'aktiv', x.aktiv, 'endret', x.endret, 'endret_agent', x.endret_agent, \
    'endret_av_navn', (select p.navn from person p where p.id = x.endret_av), \
    'antall_roller', (select count(*) from rolle_rettighet rr where rr.rettighet = x.slug))";

async fn rettighet_json(conn: &mut PgConnection, slug: &str) -> Result<Value, Feil> {
    let tekst: Option<String> =
        sqlx::query_scalar(&format!("select {RETTIGHET_JSON}::text from rettighet x where x.slug = $1"))
            .bind(slug)
            .fetch_optional(conn)
            .await?;
    tekst.map(json_fra).ok_or_else(Feil::ikke_funnet)
}

/// `POST api/rettigheter` med `drengr`, `slug` (typen, uten Drengr'en) og
/// `navn`. Lager nøyaktig én rettighet, `<drengr>:<type>`, for eksempel
/// `nokkel:port`. Super admin skriver begge delene selv; ingenting utledes
/// av navnet.
pub async fn ny_rettighet(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    inn.krev_super()?;
    inn.krev_bekreftet()?;
    let o = objekt(&kropp)?;
    let navn = normaliser::krev_navn(&o)?;
    let drengr = match normaliser::valgfri_tekst(&o, "drengr")? {
        Some(Some(d)) => d,
        _ => return Err(Feil::bad("Drengr mangler")),
    };
    if !normaliser::slug_gyldig(&drengr) {
        return Err(Feil::bad("Drengr kan bare ha små bokstaver, tall og bindestrek"));
    }
    if drengr == "kontakter" {
        return Err(Feil::bad("Rettighetene til Kontakter er faste"));
    }
    let slug = match normaliser::valgfri_tekst(&o, "slug")? {
        Some(Some(s)) => s,
        _ => return Err(Feil::bad("Typen mangler")),
    };
    if !normaliser::slug_gyldig(&slug) {
        return Err(Feil::bad("Typen kan bare ha små bokstaver, tall og bindestrek"));
    }
    let full = format!("{drengr}:{slug}");
    let mut tx = t.db.begin().await?;
    let ny: Option<String> = sqlx::query_scalar(
        "insert into rettighet (slug, drengr, navn, endret_av) values ($1, $2, $3, $4) \
         on conflict (slug) do nothing returning slug",
    )
    .bind(&full)
    .bind(&drengr)
    .bind(&navn)
    .bind(inn.person_id)
    .fetch_optional(&mut *tx)
    .await?;
    if ny.is_none() {
        return Err(Feil::bad(format!("Rettigheten {full} finnes alt")));
    }
    hendelse::skriv(&mut *tx, Some(inn.person_id), "rettighet.opprettet", Some(&format!("rettighet:{full}")), None,
        Some(json!({ "navn": navn }))).await?;
    let svar = rettighet_json(&mut tx, &full).await?;
    tx.commit().await?;
    Ok(Json(svar))
}

/// `tjeneste rettighet ny`: en agent registrerer en rettighet for Drengr'en
/// den kobler til innloggingen. `agent` er Drengr'en agenten arbeider i.
/// Samme regler som i flaten. Rettigheten ligger ikke i noen rolle før
/// super admin legger den der, så ingen får noe av registreringen alene.
/// Gir hele navnet (`<drengr>:<kortnavn>`), eller en melding.
pub async fn registrer_rettighet(
    db: &PgPool,
    drengr: &str,
    kortnavn: &str,
    navn: &str,
    agent: &str,
) -> Result<Result<String, String>, sqlx::Error> {
    let navn = navn.trim();
    if !normaliser::slug_gyldig(drengr) {
        return Ok(Err("Drengr kan bare ha små bokstaver, tall og bindestrek".into()));
    }
    if drengr == "kontakter" {
        return Ok(Err("Rettighetene til Kontakter er faste".into()));
    }
    if !normaliser::slug_gyldig(kortnavn) {
        return Ok(Err("Kortnavnet kan bare ha små bokstaver, tall og bindestrek".into()));
    }
    if navn.is_empty() || navn.chars().count() > 120 || navn.chars().any(char::is_control) {
        return Ok(Err("Navnet må være satt (høyst 120 tegn)".into()));
    }
    if let Some(feil) = agent_feil(agent) {
        return Ok(Err(feil));
    }
    let full = format!("{drengr}:{kortnavn}");
    let mut tx = db.begin().await?;
    let ny: Option<String> = sqlx::query_scalar(
        "insert into rettighet (slug, drengr, navn, endret_agent) values ($1, $2, $3, $4) \
         on conflict (slug) do nothing returning slug",
    )
    .bind(&full)
    .bind(drengr)
    .bind(navn)
    .bind(agent)
    .fetch_optional(&mut *tx)
    .await?;
    if ny.is_none() {
        return Ok(Err(format!("Rettigheten {full} finnes alt")));
    }
    hendelse::skriv_agent(&mut *tx, agent, "rettighet.opprettet", Some(&format!("rettighet:{full}")),
        Some(json!({ "navn": navn }))).await?;
    tx.commit().await?;
    Ok(Ok(full))
}

/// `tjeneste rettighet slett`: fjerner en rettighet som ikke ligger i noen
/// rolle. Ingen mister noe, for ingen har den. Ligger den i en rolle, tar
/// super admin den ut i flaten først. Rettighetene til Kontakter er faste.
/// Gir navnet rettigheten hadde, eller en melding.
pub async fn slett_rettighet(
    db: &PgPool,
    rettighet: &str,
    agent: &str,
) -> Result<Result<String, String>, sqlx::Error> {
    if let Some(feil) = agent_feil(agent) {
        return Ok(Err(feil));
    }
    let mut tx = db.begin().await?;
    let rad: Option<(String, String)> =
        sqlx::query_as("select drengr, navn from rettighet where slug = $1 for update")
            .bind(rettighet)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((drengr, navn)) = rad else {
        return Ok(Err(format!("Rettigheten {rettighet} finnes ikke (se tjeneste rettighet liste)")));
    };
    if drengr == "kontakter" {
        return Ok(Err("Rettighetene til Kontakter er faste".into()));
    }
    let roller: Vec<String> = sqlx::query_scalar(
        "select r.navn from rolle_rettighet rr join rolle r on r.id = rr.rolle_id \
         where rr.rettighet = $1 order by lower(r.navn)",
    )
    .bind(rettighet)
    .fetch_all(&mut *tx)
    .await?;
    if !roller.is_empty() {
        return Ok(Err(format!(
            "Rettigheten {rettighet} ligger i {}. Super admin tar den ut av rollen under Tilgangsstyring først.",
            roller.iter().map(|r| format!("«{r}»")).collect::<Vec<_>>().join(", ")
        )));
    }
    sqlx::query("delete from rettighet where slug = $1").bind(rettighet).execute(&mut *tx).await?;
    hendelse::skriv_agent(&mut *tx, agent, "rettighet.slettet", Some(&format!("rettighet:{rettighet}")),
        Some(json!({ "navn": navn }))).await?;
    tx.commit().await?;
    Ok(Ok(navn))
}

/// `tjeneste rolle rettighet`: en agent legger en rettighet i en rolle, når
/// super admin har sagt hvilken rolle. Alle som har rollen, får rettigheten
/// med det samme. Agenten kan bare legge til, og bare rettigheter som hører
/// til en annen Drengr enn Kontakter. Super admin og firma-admin røres
/// ikke herfra. `Ok(Ok(true))` når rettigheten ble lagt til, `Ok(Ok(false))`
/// når den lå der fra før.
pub async fn legg_rettighet_i_rolle(
    db: &PgPool,
    rolle: &str,
    rettighet: &str,
    agent: &str,
) -> Result<Result<bool, String>, sqlx::Error> {
    if let Some(feil) = agent_feil(agent) {
        return Ok(Err(feil));
    }
    let mut tx = db.begin().await?;
    let rad: Option<(i64, String)> = sqlx::query_as("select id, navn from rolle where slug = $1 for update")
        .bind(rolle)
        .fetch_optional(&mut *tx)
        .await?;
    let Some((id, _navn)) = rad else {
        return Ok(Err(format!("Rollen {rolle} finnes ikke (se tjeneste rolle liste)")));
    };
    if FASTE.contains(&rolle) {
        return Ok(Err("Denne rollen endres bare av super admin, under Tilgangsstyring → Roller".into()));
    }
    let funnet: Option<(String, bool)> = sqlx::query_as("select drengr, aktiv from rettighet where slug = $1")
        .bind(rettighet)
        .fetch_optional(&mut *tx)
        .await?;
    match funnet {
        None => return Ok(Err(format!("Rettigheten {rettighet} finnes ikke (se tjeneste rettighet liste)"))),
        Some((drengr, _)) if drengr == "kontakter" => {
            return Ok(Err("Rettighetene til Kontakter legges bare i roller av super admin".into()));
        }
        Some((_, false)) => return Ok(Err(format!("Rettigheten {rettighet} er inaktiv"))),
        Some(_) => {}
    }
    let lagt_til = sqlx::query(
        "insert into rolle_rettighet (rolle_id, rettighet) values ($1, $2) on conflict do nothing",
    )
    .bind(id)
    .bind(rettighet)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if lagt_til {
        hendelse::skriv_agent(&mut *tx, agent, "rolle.endret", Some(&format!("rolle:{id}")),
            Some(json!({ "felter": ["rettigheter"], "lagt_til": rettighet }))).await?;
    }
    tx.commit().await?;
    Ok(Ok(lagt_til))
}

/// `--av` på kommandolinjen: Drengr'en agenten arbeider i, for eksempel
/// `rutr-gateway`. Kontakter kan ikke kontrollere opplysningen.
pub fn agent_feil(agent: &str) -> Option<String> {
    if !normaliser::slug_gyldig(agent) || agent.len() > 60 {
        return Some("--av må være Drengr'en agenten arbeider i (små bokstaver, tall og bindestrek)".into());
    }
    None
}

/// `GET api/klienter`: tjenestene som logger inn gjennom Kontakter (OIDC),
/// med når de sist ble registrert og av hvilken agent. Bare lesing: de
/// registreres fra kommandolinjen (`tjeneste klient`).
pub async fn tjenester(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
) -> Result<Json<Value>, Feil> {
    inn.krev_super()?;
    let tekst: String = sqlx::query_scalar(
        "select coalesce(json_agg(k order by k.id), '[]'::json)::text from ( \
           select id, navn, adresser, aktiv, offentlig, opprettet, endret, endret_agent from klient) k",
    )
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json_fra(tekst)))
}

/// `PUT api/rettigheter/{slug}`: `navn` og `aktiv`. En inaktiv rettighet
/// gjelder ikke for noen, også om rollen har den.
pub async fn endre_rettighet(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(slug): Path<String>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    inn.krev_super()?;
    inn.krev_bekreftet()?;
    let o = objekt(&kropp)?;
    let mut tx = t.db.begin().await?;
    let rad: Option<(String, String, bool)> =
        sqlx::query_as("select drengr, navn, aktiv from rettighet where slug = $1 for update")
            .bind(&slug)
            .fetch_optional(&mut *tx)
            .await?;
    let (drengr, navn0, aktiv0) = rad.ok_or_else(Feil::ikke_funnet)?;
    if drengr == "kontakter" {
        return Err(Feil::bad("Rettighetene til Kontakter er faste"));
    }
    let navn = if o.contains_key("navn") { normaliser::krev_navn(&o)? } else { navn0.clone() };
    let aktiv = valgfri_bool(&o, "aktiv")?.unwrap_or(aktiv0);
    let mut felter: Vec<&str> = Vec::new();
    if navn != navn0 {
        felter.push("navn");
    }
    if aktiv != aktiv0 {
        felter.push("aktiv");
    }
    if !felter.is_empty() {
        sqlx::query(
            "update rettighet set navn = $2, aktiv = $3, endret = now(), endret_av = $4, endret_agent = null \
             where slug = $1",
        )
            .bind(&slug)
            .bind(&navn)
            .bind(aktiv)
            .bind(inn.person_id)
            .execute(&mut *tx)
            .await?;
        hendelse::skriv(&mut *tx, Some(inn.person_id), "rettighet.endret", Some(&format!("rettighet:{slug}")), None,
            Some(json!({ "felter": felter }))).await?;
    }
    let svar = rettighet_json(&mut tx, &slug).await?;
    tx.commit().await?;
    Ok(Json(svar))
}

const ROLLE_JSON: &str = "json_build_object('id', r.id, 'slug', r.slug, 'navn', r.navn, \
    'krever_sluttid', r.krever_sluttid, 'fiken', r.fiken, \
    'fast', r.slug in ('super-admin', 'firma-admin'), \
    'rettigheter', coalesce((select json_agg(rr.rettighet order by rr.rettighet) \
        from rolle_rettighet rr where rr.rolle_id = r.id), '[]'::json), \
    'antall_lopende', (select count(*) from tildeling t where t.rolle_id = r.id \
        and (t.gyldig_til is null or t.gyldig_til > now())))";

async fn rolle_json(conn: &mut PgConnection, id: i64) -> Result<Value, Feil> {
    let tekst: Option<String> =
        sqlx::query_scalar(&format!("select {ROLLE_JSON}::text from rolle r where r.id = $1"))
            .bind(id)
            .fetch_optional(conn)
            .await?;
    tekst.map(json_fra).ok_or_else(Feil::ikke_funnet)
}

pub async fn roller(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
) -> Result<Json<Value>, Feil> {
    inn.krev_super()?;
    let tekst: String = sqlx::query_scalar(&format!(
        "select coalesce(json_agg({ROLLE_JSON} order by lower(r.navn)), '[]'::json)::text from rolle r"
    ))
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json_fra(tekst)))
}

/// `super_admin` er rollen Super admin, den eneste som kan ha `kontakter:alt`.
async fn sett_rettigheter(
    conn: &mut PgConnection,
    rolle_id: i64,
    rettigheter: &[String],
    super_admin: bool,
) -> Result<(), Feil> {
    let kjente: i64 = sqlx::query_scalar("select count(*) from rettighet where slug = any($1)")
        .bind(rettigheter)
        .fetch_one(&mut *conn)
        .await?;
    if kjente as usize != rettigheter.len() {
        return Err(Feil::bad("Ukjent rettighet"));
    }
    if !super_admin && rettigheter.iter().any(|r| r == ALT) {
        return Err(Feil::bad("Bare rollen Super admin kan ha rettigheten kontakter:alt"));
    }
    sqlx::query("delete from rolle_rettighet where rolle_id = $1")
        .bind(rolle_id)
        .execute(&mut *conn)
        .await?;
    sqlx::query("insert into rolle_rettighet (rolle_id, rettighet) select $1, unnest($2::text[])")
        .bind(rolle_id)
        .bind(rettigheter)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

fn slug_eller_fra_navn(o: &Map<String, Value>, navn: &str) -> Result<String, Feil> {
    let slug = match normaliser::valgfri_tekst(o, "slug")? {
        Some(Some(s)) => s,
        _ => normaliser::slug_fra(navn),
    };
    if !normaliser::slug_gyldig(&slug) {
        return Err(Feil::bad("Kortnavnet kan bare ha små bokstaver, tall og bindestrek"));
    }
    Ok(slug)
}

/// `POST api/roller` med `navn`, og eventuelt `slug`, `krever_sluttid`,
/// `fiken` og `rettigheter`.
pub async fn ny_rolle(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    inn.krev_super()?;
    inn.krev_bekreftet()?;
    let o = objekt(&kropp)?;
    let navn = normaliser::krev_navn(&o)?;
    let slug = slug_eller_fra_navn(&o, &navn)?;
    let krever = valgfri_bool(&o, "krever_sluttid")?.unwrap_or(false);
    let fiken = valgfri_bool(&o, "fiken")?.unwrap_or(false);
    let rettigheter = match o.get("rettigheter") {
        Some(v) => tekst_liste(v, "Rettigheter må være en liste med tekst")?,
        None => Vec::new(),
    };
    let mut tx = t.db.begin().await?;
    let finnes: bool = sqlx::query_scalar("select exists (select 1 from rolle where slug = $1)")
        .bind(&slug)
        .fetch_one(&mut *tx)
        .await?;
    if finnes {
        return Err(Feil::bad("Det finnes alt en rolle med dette kortnavnet"));
    }
    let id: i64 = sqlx::query_scalar(
        "insert into rolle (slug, navn, krever_sluttid, fiken) values ($1, $2, $3, $4) returning id",
    )
    .bind(&slug)
    .bind(&navn)
    .bind(krever)
    .bind(fiken)
    .fetch_one(&mut *tx)
    .await?;
    sett_rettigheter(&mut tx, id, &rettigheter, false).await?;
    hendelse::skriv(&mut *tx, Some(inn.person_id), "rolle.opprettet", Some(&format!("rolle:{id}")), None,
        Some(json!({ "slug": slug, "rettigheter": rettigheter }))).await?;
    let svar = rolle_json(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(svar))
}

/// `PUT api/roller/{id}`: `navn`, `krever_sluttid`, `fiken` og `rettigheter`.
pub async fn endre_rolle(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    inn.krev_super()?;
    inn.krev_bekreftet()?;
    let id = id_fra(&id)?;
    let o = objekt(&kropp)?;
    let mut tx = t.db.begin().await?;
    let rad: Option<(String, String, bool, bool)> =
        sqlx::query_as("select slug, navn, krever_sluttid, fiken from rolle where id = $1 for update")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let (slug, navn0, krever0, fiken0) = rad.ok_or_else(Feil::ikke_funnet)?;
    let mut felter: Vec<&str> = Vec::new();
    let navn = if o.contains_key("navn") { normaliser::krev_navn(&o)? } else { navn0.clone() };
    if navn != navn0 {
        felter.push("navn");
    }
    let krever = valgfri_bool(&o, "krever_sluttid")?.unwrap_or(krever0);
    if krever != krever0 {
        felter.push("krever_sluttid");
    }
    let fiken = valgfri_bool(&o, "fiken")?.unwrap_or(fiken0);
    if fiken != fiken0 {
        felter.push("fiken");
    }
    if let Some(v) = o.get("rettigheter") {
        let nye = tekst_liste(v, "Rettigheter må være en liste med tekst")?;
        let gamle: Vec<String> = sqlx::query_scalar(
            "select rettighet from rolle_rettighet where rolle_id = $1 order by rettighet",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        if nye != gamle {
            if FASTE.contains(&slug.as_str()) && egne(&nye) != egne(&gamle) {
                return Err(Feil::bad("Rettighetene til Kontakter er faste i denne rollen"));
            }
            sett_rettigheter(&mut tx, id, &nye, slug == SUPER_ADMIN).await?;
            felter.push("rettigheter");
        }
    }
    if !felter.is_empty() {
        sqlx::query("update rolle set navn = $2, krever_sluttid = $3, fiken = $4 where id = $1")
            .bind(id)
            .bind(&navn)
            .bind(krever)
            .bind(fiken)
            .execute(&mut *tx)
            .await?;
        hendelse::skriv(&mut *tx, Some(inn.person_id), "rolle.endret", Some(&format!("rolle:{id}")), None,
            Some(json!({ "felter": felter }))).await?;
    }
    let svar = rolle_json(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(svar))
}
