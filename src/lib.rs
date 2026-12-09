//! Kontakter: register over firmaer og personer.

pub mod admin_cli;
pub mod db;
pub mod feil;
pub mod konfig;
pub mod web;

use std::time::Duration;

use axum::extract::State;
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::feil::Feil;

#[derive(Clone)]
pub struct Tilstand {
    pub db: PgPool,
}

pub fn app(tilstand: Tilstand) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .fallback(fallback)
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

/// Alt under `api/` krever innlogging (plassholder til steg 2). Resten er flaten.
async fn fallback(uri: Uri) -> Response {
    let sti = uri.path();
    if sti == "/api" || sti.starts_with("/api/") {
        Feil::ikke_innlogget().into_response()
    } else {
        web::tjen(uri).await
    }
}
