//! Klienten mot Nøkkel: nøkkelinvitasjon og meldingen `endret`.
//! «Koblet» betyr at både `NOKKEL_URL` og `NOKKEL_TOKEN` er satt.

use std::time::Duration;

use axum::extract::{Extension, Path, State};
use axum::Json;
use serde_json::{json, Value};

use crate::feil::{id_fra, Feil};
use crate::innlogging::Innlogget;
use crate::{hendelse, Tilstand};

pub const IKKE_KOBLET: &str = "Nøkkeltjenesten er ikke koblet til";

#[derive(Clone, Debug)]
pub struct Nokkel {
    pub url: String,
    pub token: String,
    /// Fristen for hvert kall. Ti sekunder; prøvene kan korte den ned.
    pub frist: Duration,
}

impl Nokkel {
    pub fn ny(url: &str, token: &str) -> Nokkel {
        Nokkel {
            url: url.trim_end_matches('/').to_string(),
            token: token.to_string(),
            frist: Duration::from_secs(10),
        }
    }

    /// Gjør kallet. Feilen er en klar tekst uten adresse og uten token.
    async fn kall(&self, sti: &str, person_id: i64) -> Result<Value, String> {
        let klient = reqwest::Client::builder()
            .timeout(self.frist)
            .build()
            .map_err(|_| "Kunne ikke lage HTTP-klienten".to_string())?;
        let svar = klient
            .post(format!("{}{}", self.url, sti))
            .bearer_auth(&self.token)
            .json(&json!({ "person_id": person_id }))
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    "Nøkkel svarte ikke innen fristen".to_string()
                } else {
                    "Kunne ikke nå Nøkkel".to_string()
                }
            })?;
        let status = svar.status();
        let data: Value = svar.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            let melding = data
                .get("feil")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("Nøkkel svarte HTTP {}", status.as_u16()));
            return Err(melding);
        }
        Ok(data)
    }

    /// `Ok(())` når Nøkkel svarer `{"sendt": true}`.
    pub async fn invitasjon(&self, person_id: i64) -> Result<(), String> {
        let data = self.kall("/api/kontakter/invitasjon", person_id).await?;
        if data.get("sendt").and_then(Value::as_bool) == Some(true) {
            Ok(())
        } else {
            Err(data
                .get("feil")
                .and_then(Value::as_str)
                .unwrap_or("Nøkkel sendte ikke invitasjonen")
                .to_string())
        }
    }

    pub async fn endret(&self, person_id: i64) -> Result<(), String> {
        let data = self.kall("/api/kontakter/endret", person_id).await?;
        if data.get("sendt").and_then(Value::as_bool) == Some(false) {
            return Err("Nøkkel tok ikke imot meldingen".to_string());
        }
        Ok(())
    }
}

impl Tilstand {
    /// Melder til Nøkkel at personen er endret. Kalles etter commit. Går i
    /// bakgrunnen, én gang, så lagringen ikke venter. Uten Nøkkel sendes
    /// ingenting. Feilen logges med id, aldri med navn eller nummer.
    pub fn meld_endret(&self, person_id: i64) {
        let Some(nokkel) = self.nokkel.clone() else {
            return;
        };
        tokio::spawn(async move {
            if nokkel.endret(person_id).await.is_err() {
                tracing::warn!("Nøkkel svarte ikke på endret for person {person_id}");
            }
        });
    }
}

/// `POST api/personer/{id}/invitasjon`.
pub async fn send_invitasjon(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let Some(nokkel) = t.nokkel.clone() else {
        return Err(Feil::bad(IKKE_KOBLET));
    };

    let rad: Option<(bool, Option<String>, bool, bool)> = sqlx::query_as(
        "select p.aktiv, p.mobil, \
           exists (select 1 from person_rolle r where r.person_id = p.id and r.rolle = 'admin'), \
           exists (select 1 from person_adgang a where a.person_id = p.id \
                   and (a.gyldig_til is null or a.gyldig_til > now())) \
         from person p where p.id = $1",
    )
    .bind(id)
    .fetch_optional(&t.db)
    .await?;
    let (aktiv, mobil, er_admin, har_adgang) = rad.ok_or_else(Feil::ikke_funnet)?;
    if !aktiv {
        return Err(Feil::bad("Personen er deaktivert"));
    }
    if mobil.is_none() {
        return Err(Feil::bad("Personen har ikke mobilnummer"));
    }
    if !er_admin && !har_adgang {
        return Err(Feil::bad(
            "Personen har ingen adgang som gjelder, og er ikke admin",
        ));
    }

    // Ingen database-tilkobling holdes mens vi venter på Nøkkel.
    let resultat = nokkel.invitasjon(id).await;
    let (status, melding) = match resultat {
        Ok(()) => ("sendt", None),
        Err(m) => ("feilet", Some(m)),
    };
    let (rad_id, tid): (i64, chrono::DateTime<chrono::Utc>) = sqlx::query_as(
        "insert into invitasjon (person_id, sendt_av, status, melding) \
         values ($1, $2, $3, $4) returning id, tid",
    )
    .bind(id)
    .bind(inn.person_id)
    .bind(status)
    .bind(&melding)
    .fetch_one(&t.db)
    .await?;
    hendelse::skriv(
        &t.db,
        Some(inn.person_id),
        if status == "sendt" { "invitasjon.sendt" } else { "invitasjon.feilet" },
        Some(&format!("person:{id}")),
        Some(json!({ "invitasjon_id": rad_id })),
    )
    .await?;
    Ok(Json(json!({
        "id": rad_id,
        "tid": tid.to_rfc3339(),
        "status": status,
        "melding": melding,
    })))
}
