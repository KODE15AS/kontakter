//! Feiltypen. Alle feil blir JSON `{"feil": "…"}` med riktig status.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Value};

#[derive(Debug)]
pub struct Feil {
    pub status: StatusCode,
    pub melding: String,
    /// Mer i svaret, ved siden av `feil` (for eksempel personen som alt finnes).
    pub data: Option<Value>,
}

impl Feil {
    pub fn ny(status: StatusCode, melding: impl Into<String>) -> Feil {
        Feil {
            status,
            melding: melding.into(),
            data: None,
        }
    }

    pub fn ikke_innlogget() -> Feil {
        Feil::ny(StatusCode::UNAUTHORIZED, "Du må logge inn")
    }

    pub fn ikke_funnet() -> Feil {
        Feil::ny(StatusCode::NOT_FOUND, "Fant ikke siden")
    }

    /// 403: innlogget, men uten rett til dette.
    pub fn forbudt(melding: impl Into<String>) -> Feil {
        Feil::ny(StatusCode::FORBIDDEN, melding)
    }

    /// 400 med en melding som vises i klartekst.
    pub fn bad(melding: impl Into<String>) -> Feil {
        Feil::ny(StatusCode::BAD_REQUEST, melding)
    }

    pub fn ugyldig() -> Feil {
        Feil::bad("Forespørselen er ikke gyldig")
    }

    pub fn med(mut self, data: Value) -> Feil {
        self.data = Some(data);
        self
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
        let mut kropp = json!({ "feil": self.melding });
        if let (Some(Value::Object(ekstra)), Value::Object(k)) = (self.data, &mut kropp) {
            for (n, v) in ekstra {
                k.insert(n, v);
            }
        }
        (self.status, Json(kropp)).into_response()
    }
}
