//! Engangskode, sesjon, grenser for kode, kravet om `X-Kontakter: 1` og
//! uttrekket «innlogget admin».

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::{Extension, Request, State};
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use rand::Rng;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::feil::Feil;
use crate::{hendelse, normaliser, Tilstand};

pub const COOKIE_NAVN: &str = "kontakter_sesjon";
pub const FIRMA: &str = "KODE15 AS";
const KODE_FORSOK: i32 = 5;
const SESJON_SIDEN_SIST: &str = "12 hours";
const SESJON_HOEYST: &str = "7 days";

/// Den innloggede admin, lagt på forespørselen av mellomvaren.
#[derive(Clone, Debug)]
pub struct Innlogget {
    pub person_id: i64,
    pub navn: String,
    pub sesjon_hash: String,
}

fn sha(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

pub fn les<T: DeserializeOwned>(kropp: &Bytes) -> Result<T, Feil> {
    serde_json::from_slice(kropp)
        .map_err(|_| Feil::ny(StatusCode::BAD_REQUEST, "Forespørselen er ikke gyldig"))
}

// --- Grenser i minnet --------------------------------------------------------

#[derive(Default)]
pub struct Teller(Mutex<HashMap<String, Vec<Instant>>>);

impl Teller {
    /// Teller kallet og gir sant hvis det er innenfor `maks` kall i `vindu`.
    pub fn tillat(&self, nokkel: &str, maks: usize, vindu: Duration) -> bool {
        let na = Instant::now();
        let mut kart = self.0.lock().unwrap();
        kart.retain(|_, tider| {
            tider.retain(|t| na.duration_since(*t) < vindu);
            !tider.is_empty()
        });
        let tider = kart.entry(nokkel.to_string()).or_default();
        if tider.len() >= maks {
            return false;
        }
        tider.push(na);
        true
    }
}

#[derive(Default)]
pub struct Grenser {
    pub nummer: Teller,
    pub adresse: Teller,
}

/// Avsenderen fra `X-Forwarded-For` (første adresse).
fn avsender(headere: &HeaderMap) -> String {
    headere
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "ukjent".to_string())
}

// --- api/kode ------------------------------------------------------------------

#[derive(Deserialize)]
struct KodeInn {
    mobil: String,
}

/// Aktiv person med rollen `admin` i det aktive firmaet KODE15 AS.
async fn admin_med_mobil(db: &PgPool, mobil: &str) -> Result<Option<i64>, Feil> {
    Ok(sqlx::query_scalar(
        "select p.id from person p join firma f on f.id = p.firma_id \
         where p.mobil = $1 and p.aktiv and f.aktiv and f.navn = $2 \
         and exists (select 1 from person_rolle r where r.person_id = p.id and r.rolle = 'admin')",
    )
    .bind(mobil)
    .bind(FIRMA)
    .fetch_optional(db)
    .await?)
}

fn kodens_hash(person_id: i64, kode: &str) -> String {
    sha(&format!("{person_id}:{kode}"))
}

pub async fn kode(
    State(t): State<Tilstand>,
    headere: HeaderMap,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let inn: KodeInn = les(&kropp)?;
    let mobil = normaliser::mobil(&inn.mobil)?;

    let for_mange = || Feil::ny(StatusCode::TOO_MANY_REQUESTS, "For mange forsøk. Vent litt og prøv igjen.");
    if !t
        .grenser
        .adresse
        .tillat(&avsender(&headere), 20, Duration::from_secs(3600))
        || !t.grenser.nummer.tillat(&mobil, 3, Duration::from_secs(900))
    {
        return Err(for_mange());
    }

    if let Some(person_id) = admin_med_mobil(&t.db, &mobil).await? {
        let kode = format!("{:06}", rand::thread_rng().gen_range(0..1_000_000));
        let mut tx = t.db.begin().await?;
        // En ny kode gjør de forrige ugyldige.
        sqlx::query("delete from engangskode where person_id = $1")
            .bind(person_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "insert into engangskode (hash, person_id, utloper) \
             values ($1, $2, now() + interval '10 minutes')",
        )
        .bind(kodens_hash(person_id, &kode))
        .bind(person_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        t.sms.send_kode(person_id, &mobil, &kode).await;
    }

    Ok(Json(json!({
        "melding": "Er nummeret registrert som admin, kommer en kode på SMS."
    })))
}

// --- api/innlogging ------------------------------------------------------------

#[derive(Deserialize)]
struct InnloggingInn {
    mobil: String,
    kode: String,
}

fn cookie(verdi: &str, utlopt: bool, secure: bool) -> HeaderValue {
    let mut c = format!("{COOKIE_NAVN}={verdi}; HttpOnly; SameSite=Strict");
    if utlopt {
        c.push_str("; Max-Age=0");
    }
    if secure {
        c.push_str("; Secure");
    }
    HeaderValue::from_str(&c).expect("cookie")
}

pub async fn logg_inn(State(t): State<Tilstand>, kropp: Bytes) -> Result<Response, Feil> {
    let inn: InnloggingInn = les(&kropp)?;
    let mobil = normaliser::mobil(&inn.mobil)?;
    let feil_kode = || Feil::ny(StatusCode::UNAUTHORIZED, "Koden er feil eller utløpt");

    let person_id = admin_med_mobil(&t.db, &mobil).await?.ok_or_else(feil_kode)?;

    // Hvert forsøk teller, også det riktige. Etter fem er koden ugyldig.
    let hash: String = sqlx::query_scalar(
        "update engangskode set forsok = forsok + 1 \
         where person_id = $1 and utloper > now() and forsok < $2 returning hash",
    )
    .bind(person_id)
    .bind(KODE_FORSOK)
    .fetch_optional(&t.db)
    .await?
    .ok_or_else(feil_kode)?;

    if hash != kodens_hash(person_id, inn.kode.trim()) {
        return Err(feil_kode());
    }

    let token = {
        let mut byte = [0u8; 32];
        rand::thread_rng().fill(&mut byte);
        hex::encode(byte)
    };
    let mut tx = t.db.begin().await?;
    sqlx::query("delete from engangskode where person_id = $1")
        .bind(person_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "insert into sesjon (hash, person_id, utloper) \
         values ($1, $2, now() + interval '12 hours')",
    )
    .bind(sha(&token))
    .bind(person_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("update person set mobil_bekreftet = true where id = $1")
        .bind(person_id)
        .execute(&mut *tx)
        .await?;
    hendelse::skriv(
        &mut *tx,
        Some(person_id),
        "innlogging",
        Some(&format!("person:{person_id}")),
        None,
    )
    .await?;
    tx.commit().await?;

    let mut svar = Json(json!({"melding": "Du er logget inn"})).into_response();
    svar.headers_mut()
        .append(SET_COOKIE, cookie(&token, false, t.cookie_secure));
    Ok(svar)
}

pub async fn logg_ut(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
) -> Result<Response, Feil> {
    sqlx::query("delete from sesjon where hash = $1")
        .bind(&inn.sesjon_hash)
        .execute(&t.db)
        .await?;
    let mut svar = Json(json!({"melding": "Du er logget ut"})).into_response();
    svar.headers_mut()
        .append(SET_COOKIE, cookie("", true, t.cookie_secure));
    Ok(svar)
}

/// Hvem som er logget inn. Flaten spør før innloggingen, så svaret er 200
/// også uten gyldig sesjon: `{"innlogget": false}`. Det gir ingen feil i
/// nettleseren. Alle andre beskyttede ruter gir fortsatt 401.
pub async fn meg(
    State(t): State<Tilstand>,
    inn: Option<Extension<Innlogget>>,
) -> Json<Value> {
    match inn {
        Some(Extension(inn)) => Json(json!({
            "innlogget": true,
            "id": inn.person_id,
            "navn": inn.navn,
            "nokkel_koblet": t.nokkel.is_some(),
        })),
        None => Json(json!({ "innlogget": false })),
    }
}

// --- Mellomvaren ---------------------------------------------------------------

fn sesjonstoken(headere: &HeaderMap) -> Option<String> {
    let prefiks = format!("{COOKIE_NAVN}=");
    for linje in headere.get_all(COOKIE) {
        for del in linje.to_str().ok()?.split(';') {
            if let Some(v) = del.trim().strip_prefix(&prefiks) {
                if !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

/// Slår opp sesjonen, krever at personen fortsatt er aktiv admin i KODE15 AS,
/// og forlenger den til 12 timer fra nå (høyst 7 dager fra innloggingen).
async fn hent_sesjon(db: &PgPool, token: &str) -> Result<Option<Innlogget>, sqlx::Error> {
    let hash = sha(token);
    let rad: Option<(i64, String)> = sqlx::query_as(&format!(
        "update sesjon s set utloper = least(now() + interval '{SESJON_SIDEN_SIST}', \
                                             s.opprettet + interval '{SESJON_HOEYST}') \
         from person p join firma f on f.id = p.firma_id \
         where s.hash = $1 and p.id = s.person_id \
           and s.utloper > now() and s.opprettet + interval '{SESJON_HOEYST}' > now() \
           and p.aktiv and f.aktiv and f.navn = $2 \
           and exists (select 1 from person_rolle r where r.person_id = p.id and r.rolle = 'admin') \
         returning p.id, p.navn"
    ))
    .bind(&hash)
    .bind(FIRMA)
    .fetch_optional(db)
    .await?;
    Ok(rad.map(|(person_id, navn)| Innlogget {
        person_id,
        navn,
        sesjon_hash: hash,
    }))
}

/// Under `api/`: 403 på endrende kall uten `X-Kontakter: 1`, og 401 uten
/// sesjon (unntatt `api/kode`, `api/innlogging` og `api/tjeneste/…`).
/// `GET api/meg` slår opp sesjonen når den finnes, men slipper kallet
/// gjennom uten: handleren svarer da `{"innlogget": false}`.
pub async fn mellomvare(State(t): State<Tilstand>, mut req: Request, neste: Next) -> Response {
    let sti = req.uri().path().to_string();
    if sti == "/api" || sti.starts_with("/api/") {
        let endrer = !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
        let har_header = req
            .headers()
            .get("x-kontakter")
            .and_then(|v| v.to_str().ok())
            == Some("1");
        if endrer && !har_header {
            return Feil::ny(StatusCode::FORBIDDEN, "Kallet mangler headeren X-Kontakter: 1")
                .into_response();
        }
        let apen = sti == "/api/kode" || sti == "/api/innlogging" || sti.starts_with("/api/tjeneste/");
        let valgfri = sti == "/api/meg" && *req.method() == Method::GET;
        if !apen {
            let inn = match sesjonstoken(req.headers()) {
                None => None,
                Some(token) => match hent_sesjon(&t.db, &token).await {
                    Ok(inn) => inn,
                    Err(e) => return Feil::from(e).into_response(),
                },
            };
            match inn {
                Some(inn) => {
                    req.extensions_mut().insert(inn);
                }
                None if valgfri => {}
                None => return Feil::ikke_innlogget().into_response(),
            }
        }
    }
    neste.run(req).await
}
