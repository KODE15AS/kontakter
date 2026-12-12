//! Klienten mot Nøkkel: nøkkelinvitasjon og meldingen `endret`.
//! «Koblet» betyr at både `NOKKEL_URL` og `NOKKEL_TOKEN` er satt.
//!
//! `endret` legges i køen `utgaende` og sendes til Nøkkel har svart, med
//! økende pause mellom forsøkene. Har en melding ikke kommet frem etter
//! `varsel_etter` (15 minutter), får den som gjorde endringen ett varsel på
//! SMS og i Varsler.

use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::Json;
use serde_json::{json, Value};

use crate::feil::{id_fra, Feil};
use crate::firma::objekt;
use crate::tilgang::{self, Innlogget};
use crate::{hendelse, varsel, Tilstand};

pub const IKKE_KOBLET: &str = "Nøkkeltjenesten er ikke koblet til";
const KANALER: [&str; 3] = ["sms", "epost", "begge"];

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
    async fn kall(&self, sti: &str, kropp: Value) -> Result<Value, String> {
        let klient = reqwest::Client::builder()
            .timeout(self.frist)
            .build()
            .map_err(|_| "Kunne ikke lage HTTP-klienten".to_string())?;
        let svar = klient
            .post(format!("{}{}", self.url, sti))
            .bearer_auth(&self.token)
            .json(&kropp)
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
    pub async fn invitasjon(&self, person_id: i64, kanal: &str) -> Result<(), String> {
        let data = self
            .kall("/api/kontakter/invitasjon", json!({ "person_id": person_id, "kanal": kanal }))
            .await?;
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
        let data = self.kall("/api/kontakter/endret", json!({ "person_id": person_id })).await?;
        if data.get("sendt").and_then(Value::as_bool) == Some(false) {
            return Err("Nøkkel tok ikke imot meldingen".to_string());
        }
        Ok(())
    }
}

impl Tilstand {
    /// Legger `endret` for personen i køen og vekker arbeideren. Venter det
    /// alt en melding for personen, gjelder den. Uten Nøkkel legges ingenting
    /// i køen. Feil logges med id, aldri med navn eller nummer.
    pub async fn meld_endret(&self, person_id: i64, gitt_av: Option<i64>) {
        if self.nokkel.is_none() {
            return;
        }
        let svar = sqlx::query(
            "insert into utgaende (person_id, gitt_av) select $1, $2 \
             where not exists (select 1 from utgaende where person_id = $1 and levert is null)",
        )
        .bind(person_id)
        .bind(gitt_av)
        .execute(&self.db)
        .await;
        if svar.is_err() {
            tracing::warn!("Kunne ikke legge endret for person {person_id} i køen");
        }
        self.vekker.notify_one();
    }
}

/// Pause før neste forsøk: 10 sekunder, doblet for hvert forsøk, høyst 5 minutter.
fn pause(forsok: i32) -> i64 {
    (10_i64 << forsok.clamp(0, 5)).min(300)
}

/// Én runde: sender meldingene som venter, og varsler om dem som har ventet
/// for lenge. Gir antall levert.
pub async fn runde(t: &Tilstand) -> Result<usize, sqlx::Error> {
    let Some(nokkel) = t.nokkel.clone() else {
        return Ok(0);
    };
    let ventende: Vec<(i64, i64, i32)> = sqlx::query_as(
        "select id, person_id, forsok from utgaende where levert is null and neste <= now() \
         order by id limit 50",
    )
    .fetch_all(&t.db)
    .await?;
    let mut levert = 0;
    for (id, person_id, forsok) in ventende {
        match nokkel.endret(person_id).await {
            Ok(()) => {
                sqlx::query("update utgaende set levert = now(), forsok = forsok + 1 where id = $1")
                    .bind(id)
                    .execute(&t.db)
                    .await?;
                levert += 1;
            }
            Err(feil) => {
                tracing::warn!("Nøkkel svarte ikke på endret for person {person_id} (forsøk {})", forsok + 1);
                sqlx::query(
                    "update utgaende set forsok = forsok + 1, sist_feil = $2, \
                     neste = now() + make_interval(secs => $3) where id = $1",
                )
                .bind(id)
                .bind(&feil)
                .bind(pause(forsok) as f64)
                .execute(&t.db)
                .await?;
            }
        }
    }
    varsle(t).await?;
    Ok(levert)
}

/// Meldinger som har ventet lenger enn `varsel_etter`: ett varsel i Varsler og
/// én SMS til den som gjorde endringen.
async fn varsle(t: &Tilstand) -> Result<(), sqlx::Error> {
    let gamle: Vec<(i64, i64, Option<i64>)> = sqlx::query_as(
        "select id, person_id, gitt_av from utgaende \
         where levert is null and not varslet and opprettet <= now() - make_interval(secs => $1)",
    )
    .bind(t.varsel_etter.as_secs_f64())
    .fetch_all(&t.db)
    .await?;
    for (id, person_id, gitt_av) in gamle {
        let firma: Option<i64> =
            sqlx::query_scalar("select min(firma_id) from tilknytning where person_id = $1")
                .bind(person_id)
                .fetch_one(&t.db)
                .await?;
        varsel::lag(
            &t.db,
            "nokkel-endret",
            firma,
            Some(person_id),
            "Nøkkel har ikke fått beskjed om en endring. Kontakter prøver på nytt til Nøkkel svarer.",
        )
        .await?;
        sqlx::query("update utgaende set varslet = true where id = $1")
            .bind(id)
            .execute(&t.db)
            .await?;
        if let Some(mottaker) = gitt_av {
            let mobil: Option<Option<String>> =
                sqlx::query_scalar("select mobil from person where id = $1 and aktiv")
                    .bind(mottaker)
                    .fetch_optional(&t.db)
                    .await?;
            if let Some(Some(m)) = mobil {
                t.sms
                    .send_tekst(
                        mottaker,
                        &m,
                        "Kontakter: Nøkkel har ikke fått beskjed om en endring du gjorde. \
                         Den sendes på nytt. Se Varsler i Kontakter.",
                    )
                    .await;
            }
        }
    }
    Ok(())
}

/// `POST api/personer/{id}/invitasjon` med `kanal` (`sms`, `epost` eller `begge`).
pub async fn send_invitasjon(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let kanal = if kropp.is_empty() {
        "sms".to_string()
    } else {
        objekt(&kropp)?
            .get("kanal")
            .and_then(Value::as_str)
            .unwrap_or("sms")
            .to_string()
    };
    if !KANALER.contains(&kanal.as_str()) {
        return Err(Feil::bad("Kanalen må være SMS, e-post eller begge"));
    }
    {
        let mut c = t.db.acquire().await?;
        tilgang::krev_se_person(&mut c, &inn, id).await?;
    }
    let Some(nokkel) = t.nokkel.clone() else {
        return Err(Feil::bad(IKKE_KOBLET));
    };

    let rad: Option<(bool, Option<String>, Option<String>, bool)> = sqlx::query_as(
        "select p.aktiv, p.mobil, p.epost, \
           exists (select 1 from tildeling t join firma f on f.id = t.firma_id and f.aktiv \
                   where t.person_id = p.id and (t.gyldig_til is null or t.gyldig_til > now())) \
         from person p where p.id = $1",
    )
    .bind(id)
    .fetch_optional(&t.db)
    .await?;
    let (aktiv, mobil, epost, har_rolle) = rad.ok_or_else(Feil::ikke_funnet)?;
    if !aktiv {
        return Err(Feil::bad("Personen er deaktivert"));
    }
    if kanal != "epost" && mobil.is_none() {
        return Err(Feil::bad("Personen har ikke mobilnummer"));
    }
    if kanal != "sms" && epost.is_none() {
        return Err(Feil::bad("Personen har ikke e-postadresse"));
    }
    if !har_rolle {
        return Err(Feil::bad("Personen har ingen rolle som gir adgang nå"));
    }

    // Ingen database-tilkobling holdes mens vi venter på Nøkkel.
    let resultat = nokkel.invitasjon(id, &kanal).await;
    let (status, melding) = match resultat {
        Ok(()) => ("sendt", None),
        Err(m) => ("feilet", Some(m)),
    };
    let (rad_id, tid): (i64, chrono::DateTime<chrono::Utc>) = sqlx::query_as(
        "insert into invitasjon (person_id, sendt_av, status, melding, kanal) \
         values ($1, $2, $3, $4, $5) returning id, tid",
    )
    .bind(id)
    .bind(inn.person_id)
    .bind(status)
    .bind(&melding)
    .bind(&kanal)
    .fetch_one(&t.db)
    .await?;
    let firma: Option<i64> = sqlx::query_scalar(
        "select min(firma_id) from tilknytning where person_id = $1 \
         and ($2::bigint[] is null or firma_id = any($2))",
    )
    .bind(id)
    .bind(inn.omfang())
    .fetch_one(&t.db)
    .await?;
    hendelse::skriv(
        &t.db,
        Some(inn.person_id),
        if status == "sendt" { "invitasjon.sendt" } else { "invitasjon.feilet" },
        Some(&format!("person:{id}")),
        firma,
        Some(json!({ "invitasjon_id": rad_id, "kanal": kanal })),
    )
    .await?;
    Ok(Json(json!({
        "id": rad_id,
        "tid": tid.to_rfc3339(),
        "status": status,
        "melding": melding,
        "kanal": kanal,
    })))
}
