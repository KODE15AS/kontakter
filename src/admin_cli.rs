//! Kommandolinjen: `tjeneste skjema` (lesende).

use std::process::ExitCode;

use crate::{db, konfig::Konfig};

const TABELLER: [&str; 9] = [
    "firma",
    "person",
    "person_rolle",
    "adgangsgruppe",
    "person_adgang",
    "invitasjon",
    "hendelse",
    "engangskode",
    "sesjon",
];

/// Skriver tabellene, migreringene som er kjørt, og antall rader per tabell.
/// Ingen innhold, og aldri `DATABASE_URL`.
pub async fn skjema() -> ExitCode {
    let konfig = match Konfig::fra_miljo() {
        Ok(k) => k,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let pool = match db::koble(&konfig.database_url).await {
        Ok(p) => p,
        Err(_) => {
            eprintln!("Kunne ikke koble til databasen.");
            return ExitCode::from(1);
        }
    };

    println!("Tabeller:");
    for tabell in TABELLER {
        let finnes: bool = sqlx::query_scalar(
            "select exists (select 1 from information_schema.tables \
             where table_schema = 'public' and table_name = $1)",
        )
        .bind(tabell)
        .fetch_one(&pool)
        .await
        .unwrap_or(false);
        if !finnes {
            println!("  {tabell}: mangler");
            continue;
        }
        // Tabellnavnene er faste, ikke fra brukeren.
        let rader: i64 = sqlx::query_scalar(&format!("select count(*) from {tabell}"))
            .fetch_one(&pool)
            .await
            .unwrap_or(-1);
        println!("  {tabell}: {rader} rader");
    }

    println!("Migreringer:");
    let migreringer: Result<Vec<(i64, String, bool)>, _> = sqlx::query_as(
        "select version, description, success from _sqlx_migrations order by version",
    )
    .fetch_all(&pool)
    .await;
    match migreringer {
        Ok(rader) if !rader.is_empty() => {
            for (versjon, beskrivelse, ok) in rader {
                let status = if ok { "kjørt" } else { "feilet" };
                println!("  {versjon} {beskrivelse}: {status}");
            }
        }
        _ => println!("  ingen er kjørt"),
    }
    ExitCode::SUCCESS
}
