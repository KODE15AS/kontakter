use std::process::ExitCode;
use std::sync::Arc;

use tjeneste::sms::Sms;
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
        Some("admin") | Some("superadmin") => {
            if args.len() != 4 {
                eprintln!("Bruk: tjeneste superadmin \"<navn>\" <mobil>");
                return ExitCode::from(2);
            }
            admin_cli::admin(&args[2], &args[3]).await
        }
        Some("klient") => admin_cli::klient(&args[2..]).await,
        Some("rettighet") => admin_cli::rettighet(&args[2..]).await,
        Some("rolle") => admin_cli::rolle(&args[2..]).await,
        Some("liksom-regnskapssjef") => {
            // Bare for prøveutgaven.
            let port = std::env::var("LIKSOM_PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(8106);
            let token = std::env::var("REGNSKAPSSJEF_TOKEN").unwrap_or_default();
            tjeneste::liksom_regnskapssjef::kjor(port, &token).await
        }
        Some("liksom-nokkel") => {
            // Bare for prøveutgaven: porten og tokenet kan settes fra miljøet.
            let port = std::env::var("LIKSOM_PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(8100);
            let token = std::env::var("NOKKEL_TOKEN").unwrap_or_default();
            tjeneste::liksom_nokkel::kjor(port, &token).await
        }
        Some(_) => {
            eprintln!("Ukjent kommando. Bruk: tjeneste [skjema | superadmin | klient | rettighet]");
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
    let sms = if !konfig.sms_aktiv {
        Sms::Logg
    } else if let (Some(token), Some(sender)) = (konfig.gatewayapi_token.clone(), konfig.sms_sender.clone()) {
        Sms::gatewayapi(token, sender)
    } else {
        tracing::warn!("SMS_AKTIV=true, men GATEWAYAPI_TOKEN eller SMS_SENDER mangler. Ingen SMS sendes.");
        Sms::Av
    };
    let mut tilstand = Tilstand::ny(pool, Arc::new(sms));
    tilstand.cookie_secure = konfig.cookie_secure;
    if let (Some(url), Some(token)) = (&konfig.nokkel_url, &konfig.nokkel_token) {
        tilstand.nokkel = Some(tjeneste::nokkel::Nokkel::ny(url, token));
    }
    if let (Some(url), Some(token)) = (&konfig.regnskapssjef_url, &konfig.regnskapssjef_token) {
        tilstand.fiken = Some(tjeneste::fiken::Regnskapssjef::ny(url, token));
    }
    tilstand.sms_domene = konfig.sms_domene;
    tilstand.utsteder = konfig.base_url.as_deref().map(|u| u.trim_end_matches('/').to_string());
    if let Some(rp_id) = &konfig.passkey_rp_id {
        match konfig.passkey_origin.as_deref().or(konfig.base_url.as_deref()) {
            Some(origin) => match tjeneste::passkey::oppsett(rp_id, origin) {
                Ok(w) => {
                    tracing::info!("Passkey er på for {rp_id} ({origin}).");
                    tilstand.webauthn = Some(w);
                }
                Err(e) => tracing::warn!("{e}. Passkey er av."),
            },
            None => tracing::warn!("PASSKEY_RP_ID er satt, men BASE_URL mangler. Passkey er av."),
        }
    }
    tilstand.tjeneste_token_hash = konfig
        .tjeneste_token
        .as_deref()
        .map(tjeneste::tjeneste_api::token_hash);
    tjeneste::start_bakgrunn(tilstand.clone());
    let resultat = axum::serve(
        lytter,
        app(tilstand).into_make_service(),
    )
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
