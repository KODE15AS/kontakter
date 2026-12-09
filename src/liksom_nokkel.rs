//! Liksom-Nøkkel: en liten tjeneste for prøvene (`tjeneste liksom-nokkel`).
//! Tar imot de samme to kallene som Nøkkel, og kan svare `ok`, `feil` eller
//! `nede`. Bruker aldri ekte SMS og når aldri den ekte Nøkkel.

use std::sync::{Arc, Mutex};

use axum::body::Bytes;
use axum::extract::State;
use axum::http::header::AUTHORIZATION;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

pub const FEILMELDING: &str = "Liksom-feil: nøkkelen ble ikke sendt";

#[derive(Clone)]
pub struct Liksom {
    token: Arc<String>,
    modus: Arc<Mutex<String>>,
    mottatt: Arc<Mutex<Vec<Value>>>,
}

impl Liksom {
    pub fn ny(token: &str) -> Liksom {
        Liksom {
            token: Arc::new(token.to_string()),
            modus: Arc::new(Mutex::new("ok".to_string())),
            mottatt: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

pub fn app(liksom: Liksom) -> Router {
    Router::new()
        .route("/api/kontakter/invitasjon", post(motta))
        .route("/api/kontakter/endret", post(motta))
        .route("/liksom/modus", get(hent_modus).put(sett_modus))
        .route("/liksom/mottatt", get(mottatt))
        .with_state(liksom)
}

async fn motta(
    State(l): State<Liksom>,
    uri: axum::http::Uri,
    headere: HeaderMap,
    kropp: Bytes,
) -> Response {
    let riktig = headere
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(|v| v == format!("Bearer {}", l.token))
        .unwrap_or(false);
    if !riktig {
        return (StatusCode::UNAUTHORIZED, Json(json!({"feil": "Token mangler eller er feil"})))
            .into_response();
    }
    let person_id = serde_json::from_slice::<Value>(&kropp)
        .ok()
        .and_then(|v| v.get("person_id").cloned())
        .unwrap_or(Value::Null);
    l.mottatt.lock().unwrap().push(json!({
        "sti": uri.path(),
        "person_id": person_id,
        "tid": chrono::Utc::now().to_rfc3339(),
    }));
    let modus = l.modus.lock().unwrap().clone();
    match modus.as_str() {
        "feil" => Json(json!({"sendt": false, "feil": FEILMELDING})).into_response(),
        "nede" => (StatusCode::SERVICE_UNAVAILABLE, Json(json!({"feil": "Liksom-Nøkkel er nede"})))
            .into_response(),
        _ => Json(json!({"sendt": true})).into_response(),
    }
}

async fn hent_modus(State(l): State<Liksom>) -> Json<Value> {
    Json(json!({"modus": l.modus.lock().unwrap().clone()}))
}

/// Kroppen er `ok`, `feil` eller `nede`, som ren tekst eller `{"modus": "…"}`.
async fn sett_modus(State(l): State<Liksom>, kropp: Bytes) -> Response {
    let tekst = String::from_utf8_lossy(&kropp).to_string();
    let modus = serde_json::from_str::<Value>(&tekst)
        .ok()
        .and_then(|v| v.get("modus").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| tekst.trim().trim_matches('"').to_string());
    if !["ok", "feil", "nede"].contains(&modus.as_str()) {
        return (StatusCode::BAD_REQUEST, Json(json!({"feil": "Modus må være ok, feil eller nede"})))
            .into_response();
    }
    *l.modus.lock().unwrap() = modus.clone();
    Json(json!({"modus": modus})).into_response()
}

async fn mottatt(State(l): State<Liksom>) -> Json<Value> {
    Json(Value::Array(l.mottatt.lock().unwrap().clone()))
}

/// Starter tjenesten på porten, til prosessen stoppes.
pub async fn kjor(port: u16, token: &str) -> std::process::ExitCode {
    let lytter = match tokio::net::TcpListener::bind(("0.0.0.0", port)).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Kunne ikke lytte på port {port}: {e}");
            return std::process::ExitCode::from(1);
        }
    };
    tracing::info!("Liksom-Nøkkel lytter på port {port}.");
    let _ = axum::serve(lytter, app(Liksom::ny(token))).await;
    std::process::ExitCode::SUCCESS
}
