//! SMS: GatewayAPI, eller logg-utgaven når `SMS_AKTIV=false`.

use std::sync::Mutex;
use std::time::Duration;

use serde_json::json;

pub const GATEWAYAPI_URL: &str = "https://gatewayapi.com/rest/mtsms";

pub enum Sms {
    /// `SMS_AKTIV=false`: koden skrives i loggen, med person-ID og uten nummer.
    Logg,
    /// `SMS_AKTIV=true`, men token eller avsender mangler: ingenting sendes,
    /// og koden logges ikke.
    Av,
    /// Sender gjennom GatewayAPI. Adressen er satt i koden (og i prøvene).
    Gateway {
        url: String,
        token: String,
        sender: String,
    },
    /// Bare for prøvene: samler (mobil, tekst) i minnet.
    Fang(Mutex<Vec<(String, String)>>),
}

impl Sms {
    pub fn gatewayapi(token: String, sender: String) -> Sms {
        Sms::gateway(GATEWAYAPI_URL.to_string(), token, sender)
    }

    pub fn gateway(url: String, token: String, sender: String) -> Sms {
        Sms::Gateway { url, token, sender }
    }

    pub fn fanger() -> Sms {
        Sms::Fang(Mutex::new(Vec::new()))
    }

    /// Det en `Fang` har samlet. Tom for de andre.
    pub fn fanget(&self) -> Vec<(String, String)> {
        match self {
            Sms::Fang(v) => v.lock().unwrap().clone(),
            _ => Vec::new(),
        }
    }

    /// Sender engangskoden. Feil logges med person-ID, aldri med nummeret.
    pub async fn send_kode(&self, person_id: i64, mobil: &str, kode: &str) {
        self.send_kode_for(person_id, mobil, kode, None).await;
    }

    /// Som `send_kode`. Med `vert` (for eksempel `kontakter.kode15.app`) får
    /// SMS-en linja `@vert #kode` til slutt, så nettleseren fyller inn koden
    /// selv, og bare på den siden.
    pub async fn send_kode_for(&self, person_id: i64, mobil: &str, kode: &str, vert: Option<&str>) {
        if let Sms::Logg = self {
            tracing::info!("SMS_AKTIV=false, ingen SMS sendt. Engangskode for person {person_id}: {kode}");
            return;
        }
        let mut tekst = format!("Koden din til Kontakter er {kode}. Den gjelder i 10 minutter.");
        if let Some(v) = vert {
            tekst.push_str(&format!("\n\n@{v} #{kode}"));
        }
        self.send_tekst(person_id, mobil, &tekst).await;
    }

    /// Sender en tekst uten lenke. Med `SMS_AKTIV=false` logges bare at en
    /// SMS ville gått til personen, uten teksten.
    pub async fn send_tekst(&self, person_id: i64, mobil: &str, tekst: &str) {
        let tekst = tekst.to_string();
        match self {
            Sms::Logg => {
                tracing::info!("SMS_AKTIV=false, ingen SMS sendt. Varsel til person {person_id}.");
            }
            Sms::Av => {}
            Sms::Fang(v) => v.lock().unwrap().push((mobil.to_string(), tekst)),
            Sms::Gateway { url, token, sender } => {
                let Ok(mottaker) = mobil.trim_start_matches('+').parse::<u64>() else {
                    tracing::warn!("Ugyldig mobilnummer for person {person_id}. Ingen SMS sendt.");
                    return;
                };
                let klient = match reqwest::Client::builder()
                    .timeout(Duration::from_secs(10))
                    .build()
                {
                    Ok(k) => k,
                    Err(_) => {
                        tracing::warn!("Kunne ikke lage HTTP-klienten for SMS.");
                        return;
                    }
                };
                let svar = klient
                    .post(url)
                    .header("Authorization", format!("Token {token}"))
                    .json(&json!({
                        "sender": sender,
                        "message": tekst,
                        "recipients": [{ "msisdn": mottaker }],
                    }))
                    .send()
                    .await;
                match svar {
                    Ok(s) if s.status().is_success() => {}
                    Ok(s) => tracing::warn!(
                        "GatewayAPI svarte HTTP {} for SMS til person {person_id}.",
                        s.status().as_u16()
                    ),
                    Err(_) => tracing::warn!(
                        "Kunne ikke nå GatewayAPI for SMS til person {person_id}."
                    ),
                }
            }
        }
    }
}
