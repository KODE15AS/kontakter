//! Loggen over hva som er gjort. Bare ID-er, feltnavn, roller og slugger:
//! aldri navn, mobil eller e-post.

use serde_json::Value;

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
