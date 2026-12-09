//! `api/tjeneste/…`: lese-API for andre tjenester, med `Authorization: Bearer`.
//! Ingen sesjon og ingen `X-Kontakter`. Utløpt adgang tas ut i spørringen, når
//! kallet kommer.

use axum::extract::{Path, State};
use axum::http::header::AUTHORIZATION;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::feil::Feil;
use crate::firma::json_fra;
use crate::Tilstand;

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

fn person_json() -> String {
    format!(
        "json_build_object('id', p.id, 'navn', p.navn, 'mobil', p.mobil, 'epost', p.epost, \
           'aktiv', p.aktiv, \
           'roller', coalesce((select json_agg(x.rolle order by x.rolle) from person_rolle x where x.person_id = p.id), '[]'::json), \
           'firma', json_build_object('id', f.id, 'navn', f.navn), \
           'adgang', coalesce((select json_agg(json_build_object('gruppe', a.gruppe, \
                'gyldig_til', to_char(a.gyldig_til at time zone 'UTC', {TID})) order by a.id) \
              from person_adgang a where a.person_id = p.id \
              and (a.gyldig_til is null or a.gyldig_til > now())), '[]'::json), \
           'endret', to_char(p.endret at time zone 'UTC', {TID}))"
    )
}

pub async fn personer(State(t): State<Tilstand>, headere: HeaderMap) -> Result<Json<Value>, Feil> {
    tillat(&t, &headere)?;
    let tekst: String = sqlx::query_scalar(&format!(
        "select json_build_object('hentet', to_char(now() at time zone 'UTC', {TID}), \
            'personer', coalesce(json_agg(r.j order by r.id), '[]'::json))::text \
         from (select p.id, {} as j from person p join firma f on f.id = p.firma_id) r",
        person_json()
    ))
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json_fra(tekst)))
}

pub async fn person(
    State(t): State<Tilstand>,
    headere: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, Feil> {
    tillat(&t, &headere)?;
    let id: i64 = id.parse().map_err(|_| Feil::bad("Id må være et tall"))?;
    let tekst: Option<String> = sqlx::query_scalar(&format!(
        "select json_build_object('hentet', to_char(now() at time zone 'UTC', {TID}), 'person', {})::text \
         from person p join firma f on f.id = p.firma_id where p.id = $1",
        person_json()
    ))
    .bind(id)
    .fetch_optional(&t.db)
    .await?;
    tekst
        .map(|t| Json(json_fra(t)))
        .ok_or_else(Feil::ikke_funnet)
}

pub async fn adgangsgrupper(
    State(t): State<Tilstand>,
    headere: HeaderMap,
) -> Result<Json<Value>, Feil> {
    tillat(&t, &headere)?;
    let tekst: String = sqlx::query_scalar(
        "select coalesce(json_agg(json_build_object('slug', slug, 'navn', navn) order by slug), '[]'::json)::text \
         from adgangsgruppe",
    )
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json!({ "adgangsgrupper": json_fra(tekst) })))
}
