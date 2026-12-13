//! Innstillinger som super admin setter i flaten. Drengir leser dem med
//! `api/tjeneste/innstillinger`, og `sjekk_minutter` står også i
//! OIDC-oppsettet.

use axum::body::Bytes;
use axum::extract::{Extension, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::feil::Feil;
use crate::innlogging::les;
use crate::tilgang::Innlogget;
use crate::{hendelse, tjeneste_api, Tilstand};

pub const SJEKK_MINUTTER_STANDARD: i64 = 5;
const SJEKK_MINUTTER_HOEYST: i64 = 60;

/// Hvor mange minutter en Drengr kan stole på et svar før den spør igjen.
pub async fn sjekk_minutter(db: &PgPool) -> Result<i64, sqlx::Error> {
    let verdi: Option<String> = sqlx::query_scalar("select verdi from innstilling where navn = 'sjekk_minutter'")
        .fetch_optional(db)
        .await?;
    Ok(verdi
        .and_then(|v| v.parse().ok())
        .filter(|m| (1..=SJEKK_MINUTTER_HOEYST).contains(m))
        .unwrap_or(SJEKK_MINUTTER_STANDARD))
}

async fn alle(db: &PgPool) -> Result<Value, sqlx::Error> {
    let m = sjekk_minutter(db).await?;
    Ok(json!({ "sjekk_minutter": m, "sjekk_sekunder": m * 60 }))
}

/// `GET api/innstillinger` (super admin).
pub async fn hent(State(t): State<Tilstand>, Extension(inn): Extension<Innlogget>) -> Result<Json<Value>, Feil> {
    inn.krev_super()?;
    Ok(Json(alle(&t.db).await?))
}

#[derive(Deserialize)]
struct EndreInn {
    sjekk_minutter: i64,
}

/// `PUT api/innstillinger` (super admin).
pub async fn endre(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    inn.krev_super()?;
    let b: EndreInn = les(&kropp)?;
    if !(1..=SJEKK_MINUTTER_HOEYST).contains(&b.sjekk_minutter) {
        return Err(Feil::bad(format!("Velg mellom 1 og {SJEKK_MINUTTER_HOEYST} minutter")));
    }
    let mut tx = t.db.begin().await?;
    sqlx::query(
        "insert into innstilling (navn, verdi) values ('sjekk_minutter', $1) \
         on conflict (navn) do update set verdi = excluded.verdi, endret = now()",
    )
    .bind(b.sjekk_minutter.to_string())
    .execute(&mut *tx)
    .await?;
    hendelse::skriv(&mut *tx, Some(inn.person_id), "innstilling.endret", Some("innstilling:sjekk_minutter"),
        None, Some(json!({ "sjekk_minutter": b.sjekk_minutter }))).await?;
    tx.commit().await?;
    Ok(Json(alle(&t.db).await?))
}

/// `GET api/tjeneste/innstillinger` (tjenestetokenet).
pub async fn for_tjeneste(State(t): State<Tilstand>, headere: HeaderMap) -> Result<Json<Value>, Feil> {
    tjeneste_api::tillat(&t, &headere)?;
    Ok(Json(alle(&t.db).await?))
}
