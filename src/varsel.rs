//! Varsler: det som venter på en person. Avvik fra Fiken og meldinger til
//! Nøkkel som ikke kom frem. Et åpent varsel av samme slag for samme firma
//! og person lages ikke to ganger.

use axum::extract::{Extension, Path, State};
use axum::Json;
use serde_json::{json, Value};

use crate::feil::{id_fra, Feil};
use crate::firma::json_fra;
use crate::tilgang::Innlogget;
use crate::{hendelse, Tilstand};

/// Lager varselet hvis det ikke alt står åpent. Gir sant når det er nytt.
pub async fn lag<'e, E>(
    utfoerer: E,
    type_: &str,
    firma_id: Option<i64>,
    person_id: Option<i64>,
    tekst: &str,
) -> Result<bool, sqlx::Error>
where
    E: sqlx::PgExecutor<'e>,
{
    let rader = sqlx::query(
        "insert into varsel (type, firma_id, person_id, tekst) \
         select $1, $2, $3, $4 where not exists (select 1 from varsel \
           where lost is null and type = $1 and firma_id is not distinct from $2 \
             and person_id is not distinct from $3)",
    )
    .bind(type_)
    .bind(firma_id)
    .bind(person_id)
    .bind(tekst)
    .execute(utfoerer)
    .await?
    .rows_affected();
    Ok(rader > 0)
}

/// `GET api/varsler`: de åpne varslene den innloggede ser, nyeste først.
pub async fn liste(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
) -> Result<Json<Value>, Feil> {
    let tekst: String = sqlx::query_scalar(
        "select coalesce(json_agg(r order by r.tid desc, r.id desc), '[]'::json)::text from ( \
           select v.id, v.tid, v.type, v.tekst, v.firma_id, f.navn as firma_navn, \
                  v.person_id, p.navn as person_navn \
           from varsel v left join firma f on f.id = v.firma_id left join person p on p.id = v.person_id \
           where v.lost is null and ($1::bigint[] is null or v.firma_id = any($1))) r",
    )
    .bind(inn.omfang())
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json_fra(tekst)))
}

/// `POST api/varsler/{id}/lost`.
pub async fn lost(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let mut tx = t.db.begin().await?;
    let firma: Option<Option<i64>> =
        sqlx::query_scalar("select firma_id from varsel where id = $1 and lost is null for update")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let firma = firma.ok_or_else(Feil::ikke_funnet)?;
    match firma {
        Some(f) if !inn.kan_firma(f) => return Err(Feil::ikke_funnet()),
        None if !inn.super_admin => return Err(Feil::ikke_funnet()),
        _ => {}
    }
    sqlx::query("update varsel set lost = now(), lost_av = $2 where id = $1")
        .bind(id)
        .bind(inn.person_id)
        .execute(&mut *tx)
        .await?;
    hendelse::skriv(&mut *tx, Some(inn.person_id), "varsel.lost", Some(&format!("varsel:{id}")), firma, None)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({ "lost": true })))
}
