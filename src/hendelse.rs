//! Loggen over hva som er gjort. Bare ID-er, feltnavn, roller og slugger:
//! aldri navn, mobil eller e-post.

use axum::extract::State;
use axum::Json;
use serde_json::Value;

use crate::feil::Feil;
use crate::firma::json_fra;
use crate::Tilstand;

pub async fn skriv<'e, E>(
    utfoerer: E,
    utfort_av: Option<i64>,
    hva: &str,
    gjelder: Option<&str>,
    detaljer: Option<Value>,
) -> Result<(), sqlx::Error>
where
    E: sqlx::PgExecutor<'e>,
{
    sqlx::query(
        "insert into hendelse (utfort_av, hva, gjelder, detaljer) \
         values ($1, $2, $3, $4::text::jsonb)",
    )
    .bind(utfort_av)
    .bind(hva)
    .bind(gjelder)
    .bind(detaljer.map(|v| v.to_string()))
    .execute(utfoerer)
    .await?;
    Ok(())
}

/// `api/logg`: de siste hendelsene, nyeste først. Navnet på utføreren slås
/// opp her, ved visning. Det lagres ikke i loggen.
pub async fn liste(State(t): State<Tilstand>) -> Result<Json<Value>, Feil> {
    let tekst: String = sqlx::query_scalar(
        "select coalesce(json_agg(r order by r.tid desc, r.id desc), '[]'::json)::text from ( \
           select h.id, h.tid, h.hva, h.gjelder, h.detaljer, h.utfort_av, p.navn as utfort_av_navn \
           from hendelse h left join person p on p.id = h.utfort_av \
           order by h.tid desc, h.id desc limit 500) r",
    )
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json_fra(tekst)))
}
