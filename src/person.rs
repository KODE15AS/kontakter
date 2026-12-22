//! Personer: liste, personkort, ny (også i et firma til), endre og
//! tilknytningene til firmaer. Mobil og e-post er unike i hele registeret.

use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Map, Value};
use sqlx::PgConnection;

use crate::feil::{id_fra, Feil};
use crate::firma::{json_fra, objekt, opprett as opprett_firma, valgfri_bool, valgfri_id};
use crate::tilgang::{self, Innlogget};
use crate::tildeling::{self, gitt_svar, valg_fra};
use crate::{hendelse, normaliser, Tilstand};

fn mobil_felt(o: &Map<String, Value>) -> Result<Option<Option<String>>, Feil> {
    normaliser::valgfri_tekst(o, "mobil")?
        .map(|v| v.map(|s| normaliser::mobil(&s)).transpose())
        .transpose()
}

fn epost_felt(o: &Map<String, Value>) -> Result<Option<Option<String>>, Feil> {
    normaliser::valgfri_tekst(o, "epost")?
        .map(|v| v.map(|s| normaliser::epost(&s)).transpose())
        .transpose()
}

/// Personen som alt har mobilen eller e-posten, unntatt `unntatt`.
pub async fn finnes(
    conn: &mut PgConnection,
    mobil: Option<&str>,
    epost: Option<&str>,
    unntatt: Option<i64>,
) -> Result<Option<(i64, String, bool)>, sqlx::Error> {
    // (id, navn, treff på mobil)
    sqlx::query_as(
        "select id, navn, coalesce(mobil = $1, false) as paa_mobil from person \
         where ((mobil = $1) or (epost = $2)) and id <> coalesce($3, 0) \
         order by coalesce(mobil = $1, false) desc limit 1",
    )
    .bind(mobil)
    .bind(epost)
    .bind(unntatt)
    .fetch_optional(conn)
    .await
}

fn opptatt(paa_mobil: bool) -> Feil {
    if paa_mobil {
        Feil::bad("Mobilnummeret er alt registrert på en annen person")
    } else {
        Feil::bad("E-postadressen er alt registrert på en annen person")
    }
}

// --- Lesing --------------------------------------------------------------------

/// Personen med firmaene og rollene i firmaene den innloggede ser.
const PERSON_JSON: &str = "json_build_object('id', p.id, 'navn', p.navn, 'mobil', p.mobil, 'epost', p.epost, \
    'mobil_bekreftet', p.mobil_bekreftet, 'epost_bekreftet', p.epost_bekreftet, 'aktiv', p.aktiv, \
    'bekreft_minutter', p.bekreft_minutter, \
    'firmaer', coalesce((select json_agg(json_build_object('id', f.id, 'navn', f.navn, 'privat', f.privat, \
            'fiken_kontaktperson_id', k.fiken_kontaktperson_id, 'fiken_kontakt_id', f.fiken_kontakt_id) \
            order by lower(f.navn)) \
        from tilknytning k join firma f on f.id = k.firma_id \
        where k.person_id = p.id and ($1::bigint[] is null or k.firma_id = any($1))), '[]'::json), \
    'roller', coalesce((select json_agg(distinct r.navn) from tildeling t join rolle r on r.id = t.rolle_id \
        where t.person_id = p.id and (t.gyldig_til is null or t.gyldig_til > now()) \
          and ($1::bigint[] is null or t.firma_id = any($1))), '[]'::json), \
    'rolle_ider', coalesce((select json_agg(distinct t.rolle_id) from tildeling t \
        where t.person_id = p.id and (t.gyldig_til is null or t.gyldig_til > now()) \
          and ($1::bigint[] is null or t.firma_id = any($1))), '[]'::json), \
    'utloper_i_dag', (select min(t.gyldig_til) from tildeling t where t.person_id = p.id \
        and t.gyldig_til > now() \
        and t.gyldig_til < ((date_trunc('day', now() at time zone 'Europe/Oslo') + interval '1 day') at time zone 'Europe/Oslo') \
        and ($1::bigint[] is null or t.firma_id = any($1))), \
    'opprettet', p.opprettet, 'endret', p.endret)";

/// Personene den innloggede ser, også de inaktive. Flaten filtrerer selv.
pub async fn liste(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
) -> Result<Json<Value>, Feil> {
    let tekst: String = sqlx::query_scalar(&format!(
        "select coalesce(json_agg(r.j order by lower(r.navn), r.id), '[]'::json)::text from ( \
           select p.id, p.navn, {PERSON_JSON} as j from person p \
           where ($1::bigint[] is null or exists (select 1 from tilknytning k \
                  where k.person_id = p.id and k.firma_id = any($1)))) r"
    ))
    .bind(inn.omfang())
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json_fra(tekst)))
}

async fn person_json(conn: &mut PgConnection, inn: &Innlogget, id: i64) -> Result<Value, Feil> {
    let tekst: Option<String> = sqlx::query_scalar(&format!(
        "select {PERSON_JSON}::text from person p where p.id = $2"
    ))
    .bind(inn.omfang())
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    tekst.map(json_fra).ok_or_else(Feil::ikke_funnet)
}

/// Personkortet: personen, firmaene, tildelingene (også utløpte),
/// invitasjonene, og om den innloggede kan endre personen.
async fn kort(conn: &mut PgConnection, inn: &Innlogget, id: i64) -> Result<Value, Feil> {
    tilgang::krev_se_person(&mut *conn, inn, id).await?;
    let mut p = person_json(&mut *conn, inn, id).await?;
    let tildelinger = tildeling::for_person(&mut *conn, inn, id).await?;
    let invitasjoner: String = sqlx::query_scalar(
        "select coalesce(json_agg(r order by r.tid desc, r.id desc), '[]'::json)::text from ( \
           select id, tid, status, melding, kanal, sendt_av from invitasjon where person_id = $1) r",
    )
    .bind(id)
    .fetch_one(&mut *conn)
    .await?;
    let kan_endre = tilgang::krev_person(&mut *conn, inn, id).await.is_ok();
    if let Value::Object(o) = &mut p {
        o.insert("tildelinger".into(), tildelinger);
        o.insert("invitasjoner".into(), json_fra(invitasjoner));
        o.insert("kan_endre".into(), Value::Bool(kan_endre));
    }
    Ok(p)
}

pub async fn hent(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let mut c = t.db.acquire().await?;
    Ok(Json(kort(&mut c, &inn, id).await?))
}

// --- Ny ------------------------------------------------------------------------

async fn aktivt_firma(conn: &mut PgConnection, id: i64) -> Result<(), Feil> {
    let aktiv: Option<bool> = sqlx::query_scalar("select aktiv from firma where id = $1")
        .bind(id)
        .fetch_optional(conn)
        .await?;
    match aktiv {
        None => Err(Feil::bad("Firmaet finnes ikke")),
        Some(false) => Err(Feil::bad("Firmaet er deaktivert")),
        Some(true) => Ok(()),
    }
}

async fn knytt(
    conn: &mut PgConnection,
    inn: &Innlogget,
    person_id: i64,
    firma_id: i64,
) -> Result<bool, Feil> {
    let ny = sqlx::query(
        "insert into tilknytning (person_id, firma_id) values ($1, $2) on conflict do nothing",
    )
    .bind(person_id)
    .bind(firma_id)
    .execute(&mut *conn)
    .await?
    .rows_affected()
        > 0;
    if ny {
        hendelse::skriv(
            &mut *conn,
            Some(inn.person_id),
            "tilknytning.ny",
            Some(&format!("person:{person_id}")),
            Some(firma_id),
            Some(json!({ "firma_id": firma_id })),
        )
        .await?;
    }
    Ok(ny)
}

/// `POST api/personer`. Firma er `firma_id`, `nytt_firma` eller
/// `privatperson`. Med `rolle_id` og `valg` gis rollen i samme kall («Gi
/// adgang»). Finnes mobilen eller e-posten alt, er svaret 409 med personen og
/// firmaene; med `bekreft: true` knyttes personen da til firmaet i stedet.
pub async fn ny(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let o = objekt(&kropp)?;
    let navn = normaliser::krev_navn(&o)?;
    let firma_id = valgfri_id(&o, "firma_id", "Firma må være et tall")?;
    let nytt_firma = match o.get("nytt_firma") {
        None | Some(Value::Null) => None,
        Some(Value::Object(f)) => {
            let fnavn = normaliser::krev_navn(f)?;
            let orgnr = match normaliser::valgfri_tekst(f, "orgnr")? {
                Some(Some(s)) => Some(normaliser::orgnr(&s)?),
                _ => None,
            };
            Some((fnavn, orgnr))
        }
        Some(_) => return Err(Feil::ugyldig()),
    };
    let privat = valgfri_bool(&o, "privatperson")?.unwrap_or(false);
    let bekreft = valgfri_bool(&o, "bekreft")?.unwrap_or(false);
    let antall = firma_id.is_some() as u8 + nytt_firma.is_some() as u8 + privat as u8;
    if antall == 0 {
        return Err(Feil::bad("Personen må høre til et firma"));
    }
    if antall > 1 {
        return Err(Feil::bad("Velg bare ett av firma, nytt firma og privatperson"));
    }
    if (nytt_firma.is_some() || privat) && !inn.super_admin {
        return Err(Feil::forbudt("Bare super admin kan lage nye firmaer"));
    }
    if let Some(f) = firma_id {
        inn.krev_firma(f)?;
    }

    let mobil = mobil_felt(&o)?.flatten();
    let epost = epost_felt(&o)?.flatten();
    if mobil.is_none() && epost.is_none() {
        return Err(Feil::bad("Mobil eller e-post må være satt"));
    }
    let rolle_id = valgfri_id(&o, "rolle_id", "Rollen må være et tall")?;
    let valg = if rolle_id.is_some() { Some(valg_fra(&o)?) } else { None };

    let mut tx = t.db.begin().await?;
    let funnet = finnes(&mut tx, mobil.as_deref(), epost.as_deref(), None).await?;

    let (id, firma) = match funnet {
        Some((eksisterende, enavn, paa_mobil)) => {
            let firmaer: Vec<(i64, String)> = sqlx::query_as(
                "select f.id, f.navn from tilknytning k join firma f on f.id = k.firma_id \
                 where k.person_id = $1 order by lower(f.navn)",
            )
            .bind(eksisterende)
            .fetch_all(&mut *tx)
            .await?;
            let Some(firma) = firma_id else {
                return Err(opptatt(paa_mobil));
            };
            if firmaer.iter().any(|(f, _)| *f == firma) {
                return Err(opptatt(paa_mobil));
            }
            if !bekreft {
                let mut f = Feil::ny(
                    StatusCode::CONFLICT,
                    if paa_mobil {
                        "Mobilnummeret er alt registrert i et annet firma"
                    } else {
                        "E-postadressen er alt registrert i et annet firma"
                    },
                );
                f = f.med(json!({ "finnes": {
                    "id": eksisterende,
                    "navn": enavn,
                    "firmaer": firmaer.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>(),
                }}));
                return Err(f);
            }
            aktivt_firma(&mut tx, firma).await?;
            knytt(&mut tx, &inn, eksisterende, firma).await?;
            (eksisterende, firma)
        }
        None => {
            let firma = if let Some(id) = firma_id {
                aktivt_firma(&mut tx, id).await?;
                id
            } else if let Some((fnavn, orgnr)) = nytt_firma {
                opprett_firma(&mut tx, &fnavn, orgnr.as_deref(), false, Some(inn.person_id)).await?
            } else {
                opprett_firma(&mut tx, &navn, None, true, Some(inn.person_id)).await?
            };
            let id: i64 = sqlx::query_scalar(
                "insert into person (navn, mobil, epost) values ($1, $2, $3) returning id",
            )
            .bind(&navn)
            .bind(&mobil)
            .bind(&epost)
            .fetch_one(&mut *tx)
            .await?;
            sqlx::query("insert into tilknytning (person_id, firma_id) values ($1, $2)")
                .bind(id)
                .bind(firma)
                .execute(&mut *tx)
                .await?;
            hendelse::skriv(
                &mut *tx,
                Some(inn.person_id),
                "person.opprettet",
                Some(&format!("person:{id}")),
                Some(firma),
                Some(json!({ "firma_id": firma })),
            )
            .await?;
            (id, firma)
        }
    };

    let gitt = match (rolle_id, valg) {
        (Some(r), Some((v, tid))) => Some(tildeling::gi_i(&mut tx, &inn, id, firma, r, &v, tid).await?),
        _ => None,
    };
    let person = person_json(&mut tx, &inn, id).await?;
    tx.commit().await?;
    if gitt.as_ref().map(|g| g.fiken).unwrap_or(false) {
        t.vekk_fiken();
    }
    let mut svar = person;
    if let (Value::Object(o), Some(g)) = (&mut svar, &gitt) {
        o.insert("gitt".into(), gitt_svar(g));
    }
    Ok(Json(svar))
}

// --- Endre ---------------------------------------------------------------------

pub async fn endre(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let o = objekt(&kropp)?;

    let mut tx = t.db.begin().await?;
    tilgang::krev_person(&mut tx, &inn, id).await?;
    let rad: Option<(String, Option<String>, Option<String>, bool)> = sqlx::query_as(
        "select navn, mobil, epost, aktiv from person where id = $1 for update",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let (navn0, mobil0, epost0, aktiv0) = rad.ok_or_else(Feil::ikke_funnet)?;

    let mut felter: Vec<&str> = Vec::new();
    let mut navn = navn0.clone();
    if o.contains_key("navn") {
        let n = normaliser::krev_navn(&o)?;
        if n != navn0 {
            navn = n;
            felter.push("navn");
        }
    }
    let mut mobil = mobil0.clone();
    if let Some(v) = mobil_felt(&o)? {
        if v != mobil0 {
            if v.is_some() && finnes(&mut tx, v.as_deref(), None, Some(id)).await?.is_some() {
                return Err(opptatt(true));
            }
            mobil = v;
            felter.push("mobil");
        }
    }
    let mut epost = epost0.clone();
    if let Some(v) = epost_felt(&o)? {
        if v != epost0 {
            if v.is_some() && finnes(&mut tx, None, v.as_deref(), Some(id)).await?.is_some() {
                return Err(opptatt(false));
            }
            epost = v;
            felter.push("epost");
        }
    }
    if mobil.is_none() && epost.is_none() {
        return Err(Feil::bad("Mobil eller e-post må være satt"));
    }
    let mut aktiv = aktiv0;
    let mut aktiv_endret = false;
    if let Some(a) = valgfri_bool(&o, "aktiv")? {
        if a != aktiv0 {
            aktiv = a;
            aktiv_endret = true;
        }
    }
    if aktiv_endret && !aktiv {
        if id == inn.person_id {
            return Err(Feil::bad("Du kan ikke deaktivere deg selv"));
        }
        let er_super: bool = sqlx::query_scalar(
            "select exists (select 1 from gjeldende_rettighet where person_id = $1 and rettighet = 'kontakter:alt')",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if er_super && tilgang::andre_super_admin(&mut tx, None, Some(id)).await? == 0 {
            return Err(Feil::bad("Den siste super admin kan ikke deaktiveres"));
        }
    }

    if !felter.is_empty() || aktiv_endret {
        sqlx::query(
            "update person set navn = $2, mobil = $3, epost = $4, aktiv = $5, \
               mobil_bekreftet = case when $6 then false else mobil_bekreftet end, \
               epost_bekreftet = case when $7 then false else epost_bekreftet end, \
               endret = now() where id = $1",
        )
        .bind(id)
        .bind(&navn)
        .bind(&mobil)
        .bind(&epost)
        .bind(aktiv)
        .bind(felter.contains(&"mobil"))
        .bind(felter.contains(&"epost"))
        .execute(&mut *tx)
        .await?;
        let firma: Option<i64> = sqlx::query_scalar(
            "select min(firma_id) from tilknytning where person_id = $1 having count(*) = 1",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .flatten();
        let gjelder = format!("person:{id}");
        if !felter.is_empty() {
            hendelse::skriv(&mut *tx, Some(inn.person_id), "person.endret", Some(&gjelder), firma,
                Some(json!({ "felter": felter }))).await?;
        }
        if aktiv_endret {
            if !aktiv {
                tildeling::avslutt_alle(&mut tx, id).await?;
            }
            hendelse::skriv(&mut *tx, Some(inn.person_id),
                if aktiv { "person.aktivert" } else { "person.deaktivert" }, Some(&gjelder), firma, None).await?;
        }
    }
    let svar = kort(&mut tx, &inn, id).await?;
    tx.commit().await?;
    Ok(Json(svar))
}

/// `POST api/personer/{id}/firmaer` med `firma_id`: personen hører også til
/// firmaet.
pub async fn legg_til_firma(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let o = objekt(&kropp)?;
    let firma = valgfri_id(&o, "firma_id", "Velg firma")?.ok_or_else(|| Feil::bad("Velg firma"))?;
    inn.krev_firma(firma)?;
    let mut tx = t.db.begin().await?;
    let aktiv: Option<bool> = sqlx::query_scalar("select aktiv from person where id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    if aktiv.is_none() {
        return Err(Feil::ikke_funnet());
    }
    aktivt_firma(&mut tx, firma).await?;
    knytt(&mut tx, &inn, id, firma).await?;
    let svar = kort(&mut tx, &inn, id).await?;
    tx.commit().await?;
    Ok(Json(svar))
}

/// `POST api/personer/{id}/firmaer/{firma_id}/fjern`: personen hører ikke
/// lenger til firmaet. Rollene der avsluttes. Personen må ha minst ett firma.
/// `PUT api/personer/{id}/bekreftelse` med `minutter`: hvor lenge en
/// innlogging eller bekreftelse gjelder for personen før de farligste
/// handlingene krever en ny. Bare super admin, og bare med en innlogging
/// som selv er bekreftet: en gammel økt kan ikke forlenge seg selv.
pub async fn bekreftelse(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    inn.krev_super()?;
    inn.krev_bekreftet()?;
    let id = id_fra(&id)?;
    let o = objekt(&kropp)?;
    let minutter = o
        .get("minutter")
        .and_then(Value::as_i64)
        .filter(|m| tilgang::BEKREFT_VALG.contains(m))
        .ok_or_else(|| Feil::bad("Velg 15 minutter, 1 time, 4 timer eller 12 timer"))?;
    let mut tx = t.db.begin().await?;
    let fra: Option<i32> = sqlx::query_scalar("select bekreft_minutter from person where id = $1 for update")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let fra = i64::from(fra.ok_or_else(Feil::ikke_funnet)?);
    if fra != minutter {
        sqlx::query("update person set bekreft_minutter = $2 where id = $1")
            .bind(id)
            .bind(minutter as i32)
            .execute(&mut *tx)
            .await?;
        hendelse::skriv(&mut *tx, Some(inn.person_id), "person.bekreftelse_endret", Some(&format!("person:{id}")), None,
            Some(json!({ "fra": fra, "til": minutter }))).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "bekreft_minutter": minutter })))
}

pub async fn fjern_firma(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path((id, firma)): Path<(String, String)>,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let firma = id_fra(&firma)?;
    inn.krev_firma(firma)?;
    let mut tx = t.db.begin().await?;
    let antall: i64 = sqlx::query_scalar("select count(*) from tilknytning where person_id = $1")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if antall <= 1 {
        return Err(Feil::bad("Personen må høre til minst ett firma. Deaktiver personen i stedet."));
    }
    if id == inn.person_id {
        return Err(Feil::bad("Du kan ikke fjerne deg selv fra et firma"));
    }
    let fjernet = sqlx::query("delete from tilknytning where person_id = $1 and firma_id = $2")
        .bind(id)
        .bind(firma)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if fjernet == 0 {
        return Err(Feil::ikke_funnet());
    }
    sqlx::query(
        "update tildeling set gyldig_til = now() where person_id = $1 and firma_id = $2 \
         and (gyldig_til is null or gyldig_til > now())",
    )
    .bind(id)
    .bind(firma)
    .execute(&mut *tx)
    .await?;
    hendelse::skriv(&mut *tx, Some(inn.person_id), "tilknytning.fjernet", Some(&format!("person:{id}")),
        Some(firma), Some(json!({ "firma_id": firma }))).await?;
    let svar = if inn.super_admin || tilgang::krev_se_person(&mut tx, &inn, id).await.is_ok() {
        kort(&mut tx, &inn, id).await?
    } else {
        json!({ "id": id, "fjernet": true })
    };
    tx.commit().await?;
    Ok(Json(svar))
}
