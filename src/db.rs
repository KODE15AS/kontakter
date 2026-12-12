//! Tilkobling, migreringer og logglinja om skjemaet.

use std::time::{Duration, Instant};

use sqlx::migrate::{MigrateError, Migrator};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Kobler til med nye forsøk i 60 sekunder. Feilteksten logges ikke,
/// så adressen med passordet aldri havner i loggen.
pub async fn koble(url: &str) -> Result<PgPool, sqlx::Error> {
    let start = Instant::now();
    loop {
        let forsok = PgPoolOptions::new()
            .max_connections(10)
            .acquire_timeout(Duration::from_secs(5))
            .connect(url)
            .await;
        match forsok {
            Ok(pool) => return Ok(pool),
            Err(_) if start.elapsed() < Duration::from_secs(60) => {
                tracing::warn!("Databasen svarer ikke ennå. Prøver igjen.");
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            Err(e) => return Err(e),
        }
    }
}

async fn antall_migreringer(pool: &PgPool) -> i64 {
    sqlx::query_scalar("select count(*) from _sqlx_migrations")
        .fetch_one(pool)
        .await
        .unwrap_or(0)
}

/// Kjører migreringene. Gir (nye, i alt).
pub async fn migrer(pool: &PgPool) -> Result<(i64, i64), MigrateError> {
    let for_ = antall_migreringer(pool).await;
    MIGRATOR.run(pool).await?;
    let etter = antall_migreringer(pool).await;
    Ok((etter - for_, etter))
}

/// Kjører migreringene og logger resultatet.
pub async fn migrer_og_logg(pool: &PgPool) -> Result<(), MigrateError> {
    let (nye, alle) = migrer(pool).await?;
    tracing::info!("Skjemaet er oppdatert: {nye} nye migreringer, {alle} i alt.");
    Ok(())
}
