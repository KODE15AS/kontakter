use std::process::ExitCode;

use tjeneste::konfig::Konfig;
use tjeneste::{admin_cli, app, db, Tilstand};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    // Spørringer logges ikke: filteret holder sqlx på advarsler.
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .init();

    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        None => tjener().await,
        Some("skjema") => admin_cli::skjema().await,
        Some("admin") | Some("liksom-nokkel") => {
            eprintln!("Kommandoen er ikke laget ennå.");
            ExitCode::from(2)
        }
        Some(_) => {
            eprintln!("Ukjent kommando. Bruk: tjeneste [skjema]");
            ExitCode::from(2)
        }
    }
}

async fn tjener() -> ExitCode {
    let konfig = match Konfig::fra_miljo() {
        Ok(k) => k,
        Err(e) => {
            tracing::error!("{e}");
            return ExitCode::from(1);
        }
    };
    tracing::info!(
        "Starter Kontakter. BASE_URL: {}",
        konfig.base_url.as_deref().unwrap_or("ikke satt")
    );

    let pool = match db::koble(&konfig.database_url).await {
        Ok(p) => p,
        Err(_) => {
            tracing::error!("Kunne ikke koble til databasen.");
            return ExitCode::from(1);
        }
    };
    if db::migrer_og_logg(&pool).await.is_err() {
        tracing::error!("Migreringene feilet.");
        return ExitCode::from(1);
    }

    let lytter = match tokio::net::TcpListener::bind("0.0.0.0:8000").await {
        Ok(l) => l,
        Err(e) => {
            tracing::error!("Kunne ikke lytte på port 8000: {e}");
            return ExitCode::from(1);
        }
    };
    tracing::info!("Lytter på port 8000.");
    let resultat = axum::serve(lytter, app(Tilstand { db: pool }))
        .with_graceful_shutdown(stopp())
        .await;
    if resultat.is_err() {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

async fn stopp() {
    use tokio::signal::unix::{signal, SignalKind};
    let mut term = signal(SignalKind::terminate()).expect("SIGTERM");
    tokio::select! {
        _ = term.recv() => {},
        _ = tokio::signal::ctrl_c() => {},
    }
}
