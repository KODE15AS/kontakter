//! Liksom-Regnskapssjef: en liten tjeneste for prøvene
//! (`tjeneste liksom-regnskapssjef`). Svarer på kallene Kontakter bruker mot
//! Fiken, med kontaktene i minnet. Når aldri den ekte Regnskapssjefen eller
//! Fiken.

use std::sync::{Arc, Mutex};

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::header::AUTHORIZATION;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::fiken::{Kontakt, Kontaktperson};

#[derive(Clone)]
pub struct Liksom {
    token: Arc<String>,
    kontakter: Arc<Mutex<Vec<Kontakt>>>,
    neste: Arc<Mutex<i64>>,
}

impl Liksom {
    pub fn ny(token: &str, kontakter: Vec<Kontakt>) -> Liksom {
        Liksom {
            token: Arc::new(token.to_string()),
            kontakter: Arc::new(Mutex::new(kontakter)),
            neste: Arc::new(Mutex::new(9_000_000)),
        }
    }

    fn id(&self) -> i64 {
        let mut n = self.neste.lock().unwrap();
        *n += 1;
        *n
    }

    pub fn kontakter(&self) -> Vec<Kontakt> {
        self.kontakter.lock().unwrap().clone()
    }
}

/// Oppdiktede kontakter for prøveutgaven.
pub fn eksempel() -> Vec<Kontakt> {
    vec![
        Kontakt {
            id: 1001,
            navn: "Fjordlys Design AS".into(),
            orgnr: Some("912345678".into()),
            epost: Some("post@fjordlys.example".into()),
            mobil: None,
            kunde: true,
            leverandor: false,
            inaktiv: false,
            kontaktpersoner: vec![Kontaktperson {
                id: 2001,
                navn: "Kari Fjord".into(),
                epost: Some("kari@fjordlys.example".into()),
                mobil: Some("40000101".into()),
            }],
        },
        Kontakt {
            id: 1002,
            navn: "Ola Student".into(),
            orgnr: None,
            epost: None,
            mobil: Some("40000102".into()),
            kunde: false,
            leverandor: true,
            inaktiv: false,
            kontaktpersoner: vec![],
        },
    ]
}

pub fn app(liksom: Liksom) -> Router {
    Router::new()
        .route("/api/kontakter/fiken", get(liste).post(ny_kontakt))
        .route("/api/kontakter/fiken/{id}/kontaktpersoner", post(ny_kontaktperson))
        .route("/liksom/kontakter", get(alle).put(erstatt))
        .with_state(liksom)
}

fn riktig(l: &Liksom, headere: &HeaderMap) -> bool {
    headere
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(|v| v == format!("Bearer {}", l.token))
        .unwrap_or(false)
}

fn nekt() -> Response {
    (StatusCode::UNAUTHORIZED, Json(json!({"feil": "Token mangler eller er feil"}))).into_response()
}

async fn liste(State(l): State<Liksom>, headere: HeaderMap) -> Response {
    if !riktig(&l, &headere) {
        return nekt();
    }
    Json(json!({ "hentet": chrono::Utc::now().to_rfc3339(), "kontakter": l.kontakter() })).into_response()
}

fn tekst(v: &Value, felt: &str) -> Option<String> {
    v.get(felt).and_then(Value::as_str).map(str::to_string).filter(|s| !s.is_empty())
}

async fn ny_kontakt(State(l): State<Liksom>, headere: HeaderMap, kropp: Bytes) -> Response {
    if !riktig(&l, &headere) {
        return nekt();
    }
    let Ok(v) = serde_json::from_slice::<Value>(&kropp) else {
        return (StatusCode::BAD_REQUEST, Json(json!({"feil": "Ugyldig"}))).into_response();
    };
    let Some(navn) = tekst(&v, "navn") else {
        return (StatusCode::BAD_REQUEST, Json(json!({"feil": "Navn mangler"}))).into_response();
    };
    let id = l.id();
    l.kontakter.lock().unwrap().push(Kontakt {
        id,
        navn,
        orgnr: tekst(&v, "orgnr"),
        epost: tekst(&v, "epost"),
        mobil: tekst(&v, "mobil"),
        kunde: v.get("kunde").and_then(Value::as_bool).unwrap_or(false),
        leverandor: v.get("leverandor").and_then(Value::as_bool).unwrap_or(false),
        inaktiv: false,
        kontaktpersoner: vec![],
    });
    (StatusCode::CREATED, Json(json!({ "contactId": id }))).into_response()
}

async fn ny_kontaktperson(
    State(l): State<Liksom>,
    headere: HeaderMap,
    Path(kontakt): Path<i64>,
    kropp: Bytes,
) -> Response {
    if !riktig(&l, &headere) {
        return nekt();
    }
    let Ok(v) = serde_json::from_slice::<Value>(&kropp) else {
        return (StatusCode::BAD_REQUEST, Json(json!({"feil": "Ugyldig"}))).into_response();
    };
    let id = l.id();
    let mut alle = l.kontakter.lock().unwrap();
    let Some(k) = alle.iter_mut().find(|k| k.id == kontakt) else {
        return (StatusCode::NOT_FOUND, Json(json!({"feil": "Ukjent kontakt"}))).into_response();
    };
    k.kontaktpersoner.push(Kontaktperson {
        id,
        navn: tekst(&v, "navn").unwrap_or_default(),
        epost: tekst(&v, "epost"),
        mobil: tekst(&v, "mobil"),
    });
    (StatusCode::CREATED, Json(json!({ "contactPersonId": id }))).into_response()
}

async fn alle(State(l): State<Liksom>) -> Json<Value> {
    Json(json!(l.kontakter()))
}

/// Bytter ut alle kontaktene (prøvene sletter en kontakt slik).
async fn erstatt(State(l): State<Liksom>, kropp: Bytes) -> Response {
    match serde_json::from_slice::<Vec<Kontakt>>(&kropp) {
        Ok(k) => {
            *l.kontakter.lock().unwrap() = k;
            Json(json!({"ok": true})).into_response()
        }
        Err(_) => (StatusCode::BAD_REQUEST, Json(json!({"feil": "Ugyldig"}))).into_response(),
    }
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
    tracing::info!("Liksom-Regnskapssjef lytter på port {port}.");
    let _ = axum::serve(lytter, app(Liksom::ny(token, eksempel()))).await;
    std::process::ExitCode::SUCCESS
}
