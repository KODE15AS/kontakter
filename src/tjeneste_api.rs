//! `api/tjeneste/…`: API for andre tjenester, med `Authorization: Bearer`.
//! Ingen sesjon og ingen `X-Kontakter`. Utløpte tildelinger tas ut i
//! spørringen, når kallet kommer.

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::header::AUTHORIZATION;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::feil::Feil;
use crate::firma::json_fra;
use crate::innlogging::les;
use crate::{hendelse, normaliser, Tilstand};

/// sha256 av tokenet, som hex. Tilstanden lagrer bare denne.
pub fn token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Sammenligner i konstant tid (på hashene, som har lik lengde).
fn lik(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub fn tillat(t: &Tilstand, headere: &HeaderMap) -> Result<(), Feil> {
    let Some(forventet) = &t.tjeneste_token_hash else {
        return Err(Feil::ny(StatusCode::SERVICE_UNAVAILABLE, "API-et er stengt"));
    };
    let gitt = headere
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .unwrap_or("");
    // Hashen regnes også uten token, så tiden ikke avslører noe.
    if lik(&token_hash(gitt), forventet) && !gitt.is_empty() {
        Ok(())
    } else {
        Err(Feil::ny(StatusCode::UNAUTHORIZED, "Token mangler eller er feil"))
    }
}

const TID: &str = "'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'";

fn drengr_gyldig(drengr: &str) -> Result<(), Feil> {
    if normaliser::slug_gyldig(drengr) {
        Ok(())
    } else {
        Err(Feil::bad("Navnet på Drengen kan bare ha små bokstaver, tall og bindestrek"))
    }
}

#[derive(Deserialize)]
struct Innmeldt {
    slug: String,
    navn: String,
}

/// `PUT api/tjeneste/rettigheter/{drengr}` med `[{"slug", "navn"}]`: Drengen
/// melder inn rettighetene sine. Slugen er uten Drengens navn (`port` blir
/// `nokkel:port`). Rettigheter som ikke er med lenger, blir inaktive.
pub async fn meld_inn(
    State(t): State<Tilstand>,
    headere: HeaderMap,
    Path(drengr): Path<String>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    tillat(&t, &headere)?;
    drengr_gyldig(&drengr)?;
    if drengr == "kontakter" {
        return Err(Feil::bad("Rettighetene til Kontakter er faste"));
    }
    let liste: Vec<Innmeldt> = match les::<Value>(&kropp)? {
        Value::Object(mut o) => match o.remove("rettigheter") {
            Some(v) => serde_json::from_value(v).map_err(|_| Feil::ugyldig())?,
            None => return Err(Feil::ugyldig()),
        },
        v => serde_json::from_value(v).map_err(|_| Feil::ugyldig())?,
    };
    let mut slugger: Vec<String> = Vec::new();
    let mut tx = t.db.begin().await?;
    for r in &liste {
        let s = r.slug.trim();
        let navn = r.navn.trim();
        if !normaliser::slug_gyldig(s) || navn.is_empty() {
            return Err(Feil::bad("Hver rettighet trenger slug (små bokstaver, tall og bindestrek) og navn"));
        }
        let full = format!("{drengr}:{s}");
        sqlx::query(
            "insert into rettighet (slug, drengr, navn) values ($1, $2, $3) \
             on conflict (slug) do update set navn = excluded.navn, aktiv = true, meldt = now()",
        )
        .bind(&full)
        .bind(&drengr)
        .bind(navn)
        .execute(&mut *tx)
        .await?;
        slugger.push(full);
    }
    sqlx::query("update rettighet set aktiv = false where drengr = $1 and slug <> all($2)")
        .bind(&drengr)
        .bind(&slugger)
        .execute(&mut *tx)
        .await?;
    hendelse::skriv(&mut *tx, None, "rettigheter.meldt", Some(&format!("drengr:{drengr}")), None,
        Some(json!({ "rettigheter": slugger }))).await?;
    let tekst: String = sqlx::query_scalar(
        "select coalesce(json_agg(json_build_object('slug', slug, 'navn', navn, 'aktiv', aktiv) order by slug), '[]'::json)::text \
         from rettighet where drengr = $1",
    )
    .bind(&drengr)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "rettigheter": json_fra(tekst) })))
}

#[derive(Deserialize)]
pub struct Sporsmal {
    person: Option<String>,
    rettighet: Option<String>,
}

/// `GET api/tjeneste/sjekk?person=12&rettighet=nokkel:port`: om personen har
/// rettigheten nå, og til når. `gyldig_til` er `null` uten sluttid.
pub async fn sjekk(
    State(t): State<Tilstand>,
    headere: HeaderMap,
    Query(sp): Query<Sporsmal>,
) -> Result<Json<Value>, Feil> {
    tillat(&t, &headere)?;
    let person: i64 = sp
        .person
        .as_deref()
        .and_then(|p| p.parse().ok())
        .ok_or_else(|| Feil::bad("person må være et tall"))?;
    let rettighet = sp
        .rettighet
        .filter(|r| !r.trim().is_empty())
        .ok_or_else(|| Feil::bad("rettighet mangler"))?;
    let finnes: bool = sqlx::query_scalar("select exists (select 1 from person where id = $1)")
        .bind(person)
        .fetch_one(&t.db)
        .await?;
    if !finnes {
        return Err(Feil::ikke_funnet());
    }
    let rad: (bool, bool, Option<String>) = sqlx::query_as(&format!(
        "select count(*) > 0, bool_or(gyldig_til is null), \
                to_char(max(gyldig_til) at time zone 'UTC', {TID}) \
         from gjeldende_rettighet where person_id = $1 and rettighet = $2"
    ))
    .bind(person)
    .bind(rettighet.trim())
    .fetch_one(&t.db)
    .await
    .map(|(a, b, c): (bool, Option<bool>, Option<String>)| (a, b.unwrap_or(false), c))?;
    let (tillatt, uten_slutt, til) = rad;
    Ok(Json(json!({
        "tillatt": tillatt,
        "gyldig_til": if tillatt && !uten_slutt { til.map(Value::String).unwrap_or(Value::Null) } else { Value::Null },
    })))
}

/// `GET api/tjeneste/rettigheter/{drengr}`: personene som har rettigheter hos
/// Drengen nå, med mobil, e-post og sluttid per rettighet.
pub async fn for_drengr(
    State(t): State<Tilstand>,
    headere: HeaderMap,
    Path(drengr): Path<String>,
) -> Result<Json<Value>, Feil> {
    tillat(&t, &headere)?;
    drengr_gyldig(&drengr)?;
    let tekst: String = sqlx::query_scalar(&format!(
        "select json_build_object('hentet', to_char(now() at time zone 'UTC', {TID}), \
           'personer', coalesce(json_agg(x.j order by x.id), '[]'::json))::text from ( \
           select p.id, json_build_object('id', p.id, 'navn', p.navn, 'mobil', p.mobil, 'epost', p.epost, \
             'rettigheter', (select json_agg(json_build_object('rettighet', r.rettighet, \
                   'gyldig_til', case when r.uten then null else to_char(r.til at time zone 'UTC', {TID}) end) \
                   order by r.rettighet) \
                from (select g.rettighet, bool_or(g.gyldig_til is null) as uten, max(g.gyldig_til) as til \
                      from gjeldende_rettighet g where g.person_id = p.id and g.drengr = $1 \
                      group by g.rettighet) r)) as j \
           from person p where exists (select 1 from gjeldende_rettighet g \
                where g.person_id = p.id and g.drengr = $1)) x"
    ))
    .bind(&drengr)
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json_fra(tekst)))
}

/// `GET api/tjeneste/personer/{id}`: personen med firmaene og rollene som
/// gjelder nå.
pub async fn person(
    State(t): State<Tilstand>,
    headere: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, Feil> {
    tillat(&t, &headere)?;
    let id: i64 = id.parse().map_err(|_| Feil::bad("Id må være et tall"))?;
    let tekst: Option<String> = sqlx::query_scalar(&format!(
        "select json_build_object('hentet', to_char(now() at time zone 'UTC', {TID}), 'person', \
           json_build_object('id', p.id, 'navn', p.navn, 'mobil', p.mobil, 'epost', p.epost, 'aktiv', p.aktiv, \
             'firmaer', coalesce((select json_agg(json_build_object('id', f.id, 'navn', f.navn, \
                 'roller', coalesce((select json_agg(json_build_object('slug', r.slug, 'navn', r.navn, \
                      'gyldig_til', to_char(t.gyldig_til at time zone 'UTC', {TID})) order by r.slug) \
                    from tildeling t join rolle r on r.id = t.rolle_id \
                    where t.person_id = p.id and t.firma_id = f.id \
                      and (t.gyldig_til is null or t.gyldig_til > now())), '[]'::json)) order by f.id) \
               from tilknytning k join firma f on f.id = k.firma_id where k.person_id = p.id), '[]'::json), \
             'endret', to_char(p.endret at time zone 'UTC', {TID})))::text \
         from person p where p.id = $1"
    ))
    .bind(id)
    .fetch_optional(&t.db)
    .await?;
    tekst
        .map(|t| Json(json_fra(t)))
        .ok_or_else(Feil::ikke_funnet)
}
