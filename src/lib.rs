//! Kontakter: register over firmaer og personer.

pub mod adgang;
pub mod adgangsgruppe;
pub mod admin_cli;
pub mod db;
pub mod feil;
pub mod firma;
pub mod hendelse;
pub mod innlogging;
pub mod konfig;
pub mod normaliser;
pub mod person;
pub mod sms;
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

use crate::feil::Feil;
use crate::sms::Sms;

#[derive(Clone)]
pub struct Tilstand {
    pub db: PgPool,
    pub sms: Arc<Sms>,
    /// Sesjonscookien får `Secure` når denne er sann.
    pub cookie_secure: bool,
    pub nokkel_koblet: bool,
    pub grenser: Arc<innlogging::Grenser>,
}

impl Tilstand {
    pub fn ny(db: PgPool, sms: Arc<Sms>) -> Tilstand {
        Tilstand {
            db,
            sms,
            cookie_secure: true,
            nokkel_koblet: false,
            grenser: Arc::new(innlogging::Grenser::default()),
        }
    }
}

pub fn app(tilstand: Tilstand) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/api/kode", post(innlogging::kode))
        .route("/api/innlogging", post(innlogging::logg_inn))
        .route("/api/utlogging", post(innlogging::logg_ut))
        .route("/api/meg", get(innlogging::meg))
        .route("/api/firmaer", get(firma::liste).post(firma::ny))
        .route("/api/firmaer/{id}", get(firma::hent).put(firma::endre))
        .route("/api/personer", get(person::liste).post(person::ny))
        .route("/api/personer/{id}", get(person::hent).put(person::endre))
        .route("/api/personer/{id}/adgang", post(adgang::gi))
        .route("/api/adgang/{id}/forleng", post(adgang::forleng))
        .route("/api/adgang/{id}/avslutt", post(adgang::avslutt))
        .route(
            "/api/adgangsgrupper",
            get(adgangsgruppe::liste).post(adgangsgruppe::ny),
        )
        .route("/api/adgangsgrupper/{slug}", put(adgangsgruppe::endre))
        .route("/api/logg", get(hendelse::liste))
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
/// (`api/tjeneste/…` er plassholder til steg 5). Resten er flaten.
async fn fallback(uri: Uri) -> Response {
    let sti = uri.path();
    if sti.starts_with("/api/tjeneste/") {
        Feil::ikke_innlogget().into_response()
    } else if sti == "/api" || sti.starts_with("/api/") {
        Feil::ikke_funnet().into_response()
    } else {
        web::tjen(uri).await
    }
}
