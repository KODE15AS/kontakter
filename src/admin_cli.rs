//! Kommandolinjen: `tjeneste skjema` (lesende).

use std::process::ExitCode;

use crate::{db, hendelse, innlogging::FIRMA, konfig::Konfig, normaliser};

/// `tjeneste admin "<navn>" <mobil>`: første admin i KODE15 AS. Lager firmaet
/// hvis det mangler. Utskriften har ID-ene, aldri nummeret.
pub async fn admin(navn: &str, mobil: &str) -> ExitCode {
    let navn = navn.trim();
    if navn.is_empty() {
        eprintln!("Navnet mangler.");
        return ExitCode::from(1);
    }
    let mobil = match normaliser::mobil(mobil) {
        Ok(m) => m,
        Err(f) => {
            eprintln!("{}", f.melding);
            return ExitCode::from(1);
        }
    };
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
    if db::migrer(&pool).await.is_err() {
        eprintln!("Migreringene feilet.");
        return ExitCode::from(1);
    }
    match lag_admin(&pool, navn, &mobil).await {
        Ok(Ok((person, firma))) => {
            println!("Admin opprettet: person {person} i firma {firma} ({FIRMA}).");
            ExitCode::SUCCESS
        }
        Ok(Err(melding)) => {
            eprintln!("{melding}");
            ExitCode::from(1)
        }
        Err(_) => {
            eprintln!("Databasefeil. Ingenting er endret.");
            ExitCode::from(1)
        }
    }
}

/// Gir (person, firma), eller en melding når nummeret hører til et annet firma.
pub async fn lag_admin(
    pool: &sqlx::PgPool,
    navn: &str,
    mobil: &str,
) -> Result<Result<(i64, i64), String>, sqlx::Error> {
    let mobil = match normaliser::mobil(mobil) {
        Ok(m) => m,
        Err(f) => return Ok(Err(f.melding)),
    };
    let mobil = mobil.as_str();
    let mut tx = pool.begin().await?;
    let firma: Option<i64> = sqlx::query_scalar("select id from firma where navn = $1 order by id limit 1")
        .bind(FIRMA)
        .fetch_optional(&mut *tx)
        .await?;
    let firma = match firma {
        Some(id) => id,
        None => {
            let id: i64 = sqlx::query_scalar("insert into firma (navn) values ($1) returning id")
                .bind(FIRMA)
                .fetch_one(&mut *tx)
                .await?;
            hendelse::skriv(&mut *tx, None, "firma.opprettet", Some(&format!("firma:{id}")), None).await?;
            id
        }
    };
    sqlx::query("update firma set aktiv = true where id = $1")
        .bind(firma)
        .execute(&mut *tx)
        .await?;

    let funnet: Option<(i64, i64)> = sqlx::query_as("select id, firma_id from person where mobil = $1")
        .bind(mobil)
        .fetch_optional(&mut *tx)
        .await?;
    let person = match funnet {
        Some((_, f)) if f != firma => {
            return Ok(Err(format!(
                "Mobilnummeret er alt registrert på en person i et annet firma enn {FIRMA}."
            )));
        }
        Some((id, _)) => {
            sqlx::query("update person set aktiv = true, endret = now() where id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            id
        }
        None => {
            sqlx::query_scalar("insert into person (navn, firma_id, mobil) values ($1, $2, $3) returning id")
                .bind(navn)
                .bind(firma)
                .bind(mobil)
                .fetch_one(&mut *tx)
                .await?
        }
    };
    sqlx::query("insert into person_rolle (person_id, rolle) values ($1, 'admin') on conflict do nothing")
        .bind(person)
        .execute(&mut *tx)
        .await?;
    hendelse::skriv(
        &mut *tx,
        None,
        "admin.opprettet",
        Some(&format!("person:{person}")),
        Some(serde_json::json!({"firma": firma})),
    )
    .await?;
    tx.commit().await?;
    Ok(Ok((person, firma)))
}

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
