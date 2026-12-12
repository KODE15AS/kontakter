//! Kontakter: register over firmaer og personer, og hvem som har hvilke
//! roller og rettigheter, med sluttid.

pub mod admin_cli;
pub mod db;
pub mod feil;
pub mod fiken;
pub mod firma;
pub mod hendelse;
pub mod innlogging;
pub mod konfig;
pub mod liksom_nokkel;
pub mod liksom_regnskapssjef;
pub mod nokkel;
pub mod normaliser;
pub mod person;
pub mod sms;
pub mod tilgang;
pub mod tilgangsstyring;
pub mod tildeling;
pub mod tjeneste_api;
pub mod varsel;
pub mod web;

use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::{StatusCode, Uri};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde_json::{json, Value};
use sqlx::PgPool;
use tokio::sync::{Mutex, Notify};

use crate::feil::Feil;
use crate::sms::Sms;

#[derive(Clone)]
pub struct Tilstand {
    pub db: PgPool,
    pub sms: Arc<Sms>,
    /// Sesjonscookien får `Secure` når denne er sann.
    pub cookie_secure: bool,
    /// `Some` når både `NOKKEL_URL` og `NOKKEL_TOKEN` er satt.
    pub nokkel: Option<nokkel::Nokkel>,
    /// `Some` når både `REGNSKAPSSJEF_URL` og `REGNSKAPSSJEF_TOKEN` er satt.
    pub fiken: Option<fiken::Regnskapssjef>,
    /// sha256 av `TJENESTE_TOKEN`. `None` gir 503 på `api/tjeneste/…`.
    pub tjeneste_token_hash: Option<String>,
    pub grenser: Arc<innlogging::Grenser>,
    /// Hvor lenge en melding til Nøkkel kan vente før det varsles.
    pub varsel_etter: Duration,
    /// Vekker arbeideren for køen til Nøkkel.
    pub vekker: Arc<Notify>,
    /// Vekker synken med Fiken.
    pub fiken_vekker: Arc<Notify>,
    /// Bare én runde mot Fiken om gangen.
    pub fiken_las: Arc<Mutex<()>>,
}

impl Tilstand {
    pub fn ny(db: PgPool, sms: Arc<Sms>) -> Tilstand {
        Tilstand {
            db,
            sms,
            cookie_secure: true,
            nokkel: None,
            fiken: None,
            tjeneste_token_hash: None,
            grenser: Arc::new(innlogging::Grenser::default()),
            varsel_etter: Duration::from_secs(15 * 60),
            vekker: Arc::new(Notify::new()),
            fiken_vekker: Arc::new(Notify::new()),
            fiken_las: Arc::new(Mutex::new(())),
        }
    }

    /// Ber om en runde mot Fiken snart (en person med regnskapsrolle er lagret).
    pub fn vekk_fiken(&self) {
        if self.fiken.is_some() {
            self.fiken_vekker.notify_one();
        }
    }
}

/// Arbeiderne i bakgrunnen: køen til Nøkkel (hvert 5. sekund, og når den
/// vekkes) og synken med Fiken (hvert 10. minutt, og når den vekkes).
pub fn start_bakgrunn(t: Tilstand) {
    let k = t.clone();
    tokio::spawn(async move {
        loop {
            if nokkel::runde(&k).await.is_err() {
                tracing::warn!("Køen til Nøkkel: databasefeil");
            }
            let _ = tokio::time::timeout(Duration::from_secs(5), k.vekker.notified()).await;
        }
    });
    if t.fiken.is_some() {
        tokio::spawn(async move {
            loop {
                if let Err(m) = fiken::synk(&t).await {
                    tracing::warn!("Synk med Fiken feilet: {m}");
                }
                let _ = tokio::time::timeout(Duration::from_secs(600), t.fiken_vekker.notified()).await;
                // Samler flere lagringer rett etter hverandre i én runde.
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        });
    }
}

pub fn app(tilstand: Tilstand) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/api/kode", post(innlogging::kode))
        .route("/api/innlogging", post(innlogging::logg_inn))
        .route("/api/utlogging", post(innlogging::logg_ut))
        .route("/api/meg", get(innlogging::meg))
        .route("/api/oversikt", get(tildeling::oversikt))
        .route("/api/firmaer", get(firma::liste).post(firma::ny))
        .route("/api/firmaer/{id}", get(firma::hent).put(firma::endre))
        .route("/api/firmaer/{id}/roller", get(firma::roller))
        .route("/api/personer", get(person::liste).post(person::ny))
        .route("/api/personer/{id}", get(person::hent).put(person::endre))
        .route("/api/personer/{id}/firmaer", post(person::legg_til_firma))
        .route("/api/personer/{id}/firmaer/{firma}/fjern", post(person::fjern_firma))
        .route("/api/personer/{id}/invitasjon", post(nokkel::send_invitasjon))
        .route("/api/tildelinger", post(tildeling::gi))
        .route("/api/tildelinger/{id}/endre", post(tildeling::endre))
        .route("/api/tildelinger/{id}/avslutt", post(tildeling::avslutt))
        .route("/api/tildelinger/{id}/angre", post(tildeling::angre))
        .route("/api/rettigheter", get(tilgangsstyring::rettigheter))
        .route("/api/roller", get(tilgangsstyring::roller).post(tilgangsstyring::ny_rolle))
        .route("/api/roller/{id}", put(tilgangsstyring::endre_rolle))
        .route("/api/grupper", get(tilgangsstyring::grupper).post(tilgangsstyring::ny_gruppe))
        .route("/api/grupper/{id}", put(tilgangsstyring::endre_gruppe))
        .route("/api/varsler", get(varsel::liste))
        .route("/api/varsler/{id}/lost", post(varsel::lost))
        .route("/api/fiken/synk", post(fiken::synk_na))
        .route("/api/logg", get(hendelse::liste))
        .route("/api/tjeneste/sjekk", get(tjeneste_api::sjekk))
        .route("/api/tjeneste/rettigheter/{drengr}", get(tjeneste_api::for_drengr).put(tjeneste_api::meld_inn))
        .route("/api/tjeneste/personer/{id}", get(tjeneste_api::person))
        .fallback(fallback)
        .layer(middleware::from_fn_with_state(
            tilstand.clone(),
            innlogging::mellomvare,
        ))
        .with_state(tilstand)
}

async fn healthz(State(tilstand): State<Tilstand>) -> (StatusCode, Json<Value>) {
    let svar = tokio::time::timeout(
        Duration::from_secs(5),
        sqlx::query("select 1").execute(&tilstand.db),
    )
    .await;
    if matches!(svar, Ok(Ok(_))) {
        (StatusCode::OK, Json(json!({"tjeneste": "ok", "database": "ok"})))
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"tjeneste": "ok", "database": "feil"})),
        )
    }
}

/// Mellomvaren har alt sjekket sesjonen for `api/`. Ukjente stier der er 404
/// Resten er flaten. Ukjente stier under `api/tjeneste/` krever også token.
async fn fallback(State(t): State<Tilstand>, headere: axum::http::HeaderMap, uri: Uri) -> Response {
    let sti = uri.path();
    if sti.starts_with("/api/tjeneste/") {
        match tjeneste_api::tillat(&t, &headere) {
            Err(f) => f.into_response(),
            Ok(()) => Feil::ikke_funnet().into_response(),
        }
    } else if sti == "/api" || sti.starts_with("/api/") {
        Feil::ikke_funnet().into_response()
    } else {
        web::tjen(uri).await
    }
}
