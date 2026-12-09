//! Feiltypen. Alle feil blir JSON `{"feil": "…"}` med riktig status.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

#[derive(Debug)]
pub struct Feil {
    pub status: StatusCode,
    pub melding: String,
}

impl Feil {
    pub fn ny(status: StatusCode, melding: impl Into<String>) -> Feil {
        Feil {
            status,
            melding: melding.into(),
        }
    }

    pub fn ikke_innlogget() -> Feil {
        Feil::ny(StatusCode::UNAUTHORIZED, "Du må logge inn")
    }

    pub fn ikke_funnet() -> Feil {
        Feil::ny(StatusCode::NOT_FOUND, "Fant ikke siden")
    }

    /// 400 med en melding som vises i klartekst.
    pub fn bad(melding: impl Into<String>) -> Feil {
        Feil::ny(StatusCode::BAD_REQUEST, melding)
    }

    pub fn ugyldig() -> Feil {
        Feil::bad("Forespørselen er ikke gyldig")
    }
}

/// Id fra en sti. Noe som ikke er et tall, er 404 (ingen slik ressurs).
pub fn id_fra(s: &str) -> Result<i64, Feil> {
    s.parse::<i64>().map_err(|_| Feil::ikke_funnet())
}

impl From<sqlx::Error> for Feil {
    fn from(_: sqlx::Error) -> Feil {
        // Feilteksten logges ikke: den kan ha med tilkoblingsdetaljer.
        tracing::error!("Databasefeil");
        Feil::ny(StatusCode::INTERNAL_SERVER_ERROR, "Noe gikk galt")
    }
}

impl IntoResponse for Feil {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "feil": self.melding }))).into_response()
    }
}
