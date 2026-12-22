//! Engangskode, sesjon, grenser for kode, kravet om `X-Kontakter: 1`,
//! uttrekket «innlogget» (se `tilgang`) og bekreftelse med ny kode.
//!
//! Alle med en rolle som gjelder nå, kan logge inn: Kontakter er
//! innloggingen for hele KODE15 (se `oidc`). Flaten og API-et for Kontakter
//! krever i tillegg super admin eller firma-admin.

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
use crate::tilgang::{self, Innlogget, KAN_LOGGE_INN};

/// Rutene under `api/` som alle innloggede når, også uten adminrolle.
const FOR_ALLE: [&str; 4] = ["/api/meg", "/api/utlogging", "/api/bekreft", "/api/passkey"];
use crate::{hendelse, normaliser, Tilstand};

pub const COOKIE_NAVN: &str = "kontakter_sesjon";
pub const FIRMA: &str = "KODE15 AS";
const KODE_FORSOK: i32 = 5;
const SESJON_SIDEN_SIST: &str = "12 hours";
const SESJON_HOEYST: &str = "7 days";

pub fn sha(s: &str) -> String {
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
    /// Innlogging med passkey og OIDC-token, per adresse.
    pub passkey: Teller,
}

/// Avsenderen fra `X-Forwarded-For` (første adresse).
pub fn avsender(headere: &HeaderMap) -> String {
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

/// Aktiv person med en rolle som gjelder nå.
async fn person_med_mobil(db: &PgPool, mobil: &str) -> Result<Option<i64>, Feil> {
    Ok(sqlx::query_scalar(&format!(
        "select p.id from person p where p.mobil = $1 and p.aktiv and {KAN_LOGGE_INN}"
    ))
    .bind(mobil)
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

    if let Some(person_id) = person_med_mobil(&t.db, &mobil).await? {
        send_kode(&t, person_id, &mobil).await?;
    }

    Ok(Json(json!({
        "melding": "Er nummeret registrert, kommer en kode på SMS."
    })))
}

/// Lager en ny kode (de forrige blir ugyldige) og sender den på SMS.
async fn send_kode(t: &Tilstand, person_id: i64, mobil: &str) -> Result<(), Feil> {
    let kode = format!("{:06}", rand::thread_rng().gen_range(0..1_000_000));
    let mut tx = t.db.begin().await?;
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
    let vert = t
        .utsteder
        .as_deref()
        .filter(|_| t.sms_domene)
        .and_then(|u| url::Url::parse(u).ok())
        .filter(|u| u.scheme() == "https")
        .and_then(|u| u.host_str().map(str::to_string));
    t.sms.send_kode_for(person_id, mobil, &kode, vert.as_deref()).await;
    Ok(())
}

/// Sjekker koden. Hvert forsøk teller, også det riktige; etter fem er koden
/// ugyldig. Riktig kode slettes.
async fn sjekk_kode(db: &PgPool, person_id: i64, kode: &str) -> Result<bool, Feil> {
    let hash: Option<String> = sqlx::query_scalar(
        "update engangskode set forsok = forsok + 1 \
         where person_id = $1 and utloper > now() and forsok < $2 returning hash",
    )
    .bind(person_id)
    .bind(KODE_FORSOK)
    .fetch_optional(db)
    .await?;
    if hash.as_deref() != Some(kodens_hash(person_id, kode.trim()).as_str()) {
        return Ok(false);
    }
    sqlx::query("delete from engangskode where person_id = $1")
        .bind(person_id)
        .execute(db)
        .await?;
    Ok(true)
}

// --- api/innlogging ------------------------------------------------------------

#[derive(Deserialize)]
struct InnloggingInn {
    mobil: String,
    kode: String,
}

/// Roten flaten ligger under, uten `/` til slutt: tom i drift, `/web` bak
/// Ravnkodr (som sier det med `X-Forwarded-Prefix`).
pub fn rot(headere: &HeaderMap) -> String {
    let p = headere
        .get("x-forwarded-prefix")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .trim_end_matches('/');
    let trygg = p.starts_with('/')
        && !p.contains("..")
        && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"/-_.".contains(&b));
    if trygg { p.to_string() } else { String::new() }
}

pub fn cookie(verdi: &str, utlopt: bool, secure: bool, sti: &str) -> HeaderValue {
    let mut c = format!("{COOKIE_NAVN}={verdi}; HttpOnly; SameSite=Strict; Path={sti}");
    if utlopt {
        c.push_str("; Max-Age=0");
    }
    if secure {
        c.push_str("; Secure");
    }
    HeaderValue::from_str(&c).expect("cookie")
}

/// Kapslene som ble satt uten `Path`, og som nettleseren derfor la på stien
/// til kallet. De ble ikke sendt til `oidc/`.
const GAMLE_STIER: [&str; 2] = ["/api", "/api/passkey/inn"];

/// Setter sesjonen på roten, så den følger med både til `api/` og `oidc/`.
/// Tomt `token` fjerner den. Gamle kapsler fjernes alltid.
pub fn sett_sesjon(svar: &mut Response, token: &str, secure: bool, headere: &HeaderMap) {
    let rot = rot(headere);
    let h = svar.headers_mut();
    h.append(SET_COOKIE, cookie(token, token.is_empty(), secure, &format!("{rot}/")));
    for gammel in GAMLE_STIER {
        h.append(SET_COOKIE, cookie("", true, secure, &format!("{rot}{gammel}")));
    }
}

pub async fn logg_inn(State(t): State<Tilstand>, headere: HeaderMap, kropp: Bytes) -> Result<Response, Feil> {
    let inn: InnloggingInn = les(&kropp)?;
    let mobil = normaliser::mobil(&inn.mobil)?;
    let feil_kode = || Feil::ny(StatusCode::UNAUTHORIZED, "Koden er feil eller utløpt");

    let person_id = person_med_mobil(&t.db, &mobil).await?.ok_or_else(feil_kode)?;
    if !sjekk_kode(&t.db, person_id, &inn.kode).await? {
        return Err(feil_kode());
    }
    let mut tx = t.db.begin().await?;
    sqlx::query("update person set mobil_bekreftet = true where id = $1")
        .bind(person_id)
        .execute(&mut *tx)
        .await?;
    let token = ny_sesjon(&mut tx, person_id, "sms").await?;
    tx.commit().await?;

    let mut svar = Json(json!({"melding": "Du er logget inn"})).into_response();
    sett_sesjon(&mut svar, &token, t.cookie_secure, &headere);
    Ok(svar)
}

/// Ny sesjon for personen, med hendelsen `innlogging`. Gir tokenet til cookien.
pub async fn ny_sesjon(
    tx: &mut sqlx::PgConnection,
    person_id: i64,
    metode: &str,
) -> Result<String, Feil> {
    let token = {
        let mut byte = [0u8; 32];
        rand::thread_rng().fill(&mut byte);
        hex::encode(byte)
    };
    sqlx::query(&format!(
        "insert into sesjon (hash, person_id, utloper, metode) \
         values ($1, $2, now() + interval '{SESJON_SIDEN_SIST}', $3)"
    ))
    .bind(sha(&token))
    .bind(person_id)
    .bind(metode)
    .execute(&mut *tx)
    .await?;
    hendelse::skriv(
        &mut *tx,
        Some(person_id),
        "innlogging",
        Some(&format!("person:{person_id}")),
        None,
        Some(json!({ "metode": metode })),
    )
    .await?;
    Ok(token)
}

pub async fn logg_ut(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    headere: HeaderMap,
) -> Result<Response, Feil> {
    sqlx::query("delete from sesjon where hash = $1")
        .bind(&inn.sesjon_hash)
        .execute(&t.db)
        .await?;
    let mut svar = Json(json!({"melding": "Du er logget ut"})).into_response();
    sett_sesjon(&mut svar, "", t.cookie_secure, &headere);
    Ok(svar)
}

/// Avslutter alle øktene til personen, og tokenene og kodene Drengir har
/// fått for hen. Gir antall økter.
pub async fn logg_ut_overalt(db: &PgPool, person_id: i64, utfort_av: i64) -> Result<u64, Feil> {
    let mut tx = db.begin().await?;
    let okter = sqlx::query("delete from sesjon where person_id = $1")
        .bind(person_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    for tabell in ["tilgangstoken", "autorisasjonskode"] {
        sqlx::query(&format!("delete from {tabell} where person_id = $1"))
            .bind(person_id)
            .execute(&mut *tx)
            .await?;
    }
    hendelse::skriv(&mut *tx, Some(utfort_av), "utlogging.overalt", Some(&format!("person:{person_id}")),
        None, Some(json!({ "okter": okter }))).await?;
    tx.commit().await?;
    Ok(okter)
}

/// `POST api/utlogging/alle`: logger ut på alle enhetene, også denne.
pub async fn logg_ut_alle(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    headere: HeaderMap,
) -> Result<Response, Feil> {
    let okter = logg_ut_overalt(&t.db, inn.person_id, inn.person_id).await?;
    let mut svar = Json(json!({ "melding": "Du er logget ut på alle enheter", "okter": okter })).into_response();
    sett_sesjon(&mut svar, "", t.cookie_secure, &headere);
    Ok(svar)
}

/// `POST api/personer/{id}/logg-ut` (super admin): for en mistet telefon.
pub async fn logg_ut_person(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<Value>, Feil> {
    inn.krev_super()?;
    let id = crate::feil::id_fra(&id)?;
    let finnes: Option<i64> = sqlx::query_scalar("select id from person where id = $1")
        .bind(id)
        .fetch_optional(&t.db)
        .await?;
    finnes.ok_or_else(|| Feil::ny(StatusCode::NOT_FOUND, "Personen finnes ikke"))?;
    let okter = logg_ut_overalt(&t.db, id, inn.person_id).await?;
    Ok(Json(json!({ "melding": "Personen er logget ut overalt", "okter": okter })))
}

/// Hvem som er logget inn. Flaten spør før innloggingen, så svaret er 200
/// også uten gyldig sesjon: `{"innlogget": false}`. Det gir ingen feil i
/// nettleseren. Alle andre beskyttede ruter gir fortsatt 401.
pub async fn meg(
    State(t): State<Tilstand>,
    inn: Option<Extension<Innlogget>>,
) -> Json<Value> {
    match inn {
        Some(Extension(inn)) => {
            let firmaer: Vec<(i64, String)> = sqlx::query_as(
                "select id, navn from firma where id = any($1) order by lower(navn), id",
            )
            .bind(&inn.firmaer)
            .fetch_all(&t.db)
            .await
            .unwrap_or_default();
            Json(json!({
                "innlogget": true,
                "id": inn.person_id,
                "navn": inn.navn,
                "admin": inn.admin(),
                "metode": inn.metode,
                "passkey_mulig": t.webauthn.is_some(),
                "bekreft_minutter": inn.bekreft_minutter,
                "super_admin": inn.super_admin,
                "firmaer": firmaer.into_iter().map(|(id, navn)| json!({"id": id, "navn": navn})).collect::<Vec<_>>(),
                "nokkel_koblet": t.nokkel.is_some(),
                "fiken_koblet": t.fiken.is_some(),
            }))
        }
        None => Json(json!({ "innlogget": false, "passkey_mulig": t.webauthn.is_some() })),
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

/// Slår opp sesjonen, krever at personen fortsatt kan logge inn, og
/// forlenger den til 12 timer fra nå (høyst 7 dager fra innloggingen).
async fn hent_sesjon(db: &PgPool, token: &str) -> Result<Option<Innlogget>, sqlx::Error> {
    let hash = sha(token);
    let rad: Option<(i64, String, String, chrono::DateTime<chrono::Utc>, i32)> = sqlx::query_as(&format!(
        "update sesjon s set utloper = least(now() + interval '{SESJON_SIDEN_SIST}', \
                                             s.opprettet + interval '{SESJON_HOEYST}') \
         from person p \
         where s.hash = $1 and p.id = s.person_id \
           and s.utloper > now() and s.opprettet + interval '{SESJON_HOEYST}' > now() \
           and p.aktiv and {KAN_LOGGE_INN} \
         returning p.id, p.navn, s.metode, s.bekreftet, p.bekreft_minutter"
    ))
    .bind(&hash)
    .fetch_optional(db)
    .await?;
    match rad {
        Some((person_id, navn, metode, bekreftet, bekreft_minutter)) => {
            let mut inn = tilgang::last(db, person_id, navn, hash).await?;
            inn.metode = metode;
            inn.bekreftet = bekreftet;
            inn.bekreft_minutter = bekreft_minutter.into();
            Ok(Some(inn))
        }
        None => Ok(None),
    }
}

/// Under `api/`: 403 på endrende kall uten `X-Kontakter: 1` (unntatt
/// `api/tjeneste/…`, som har Bearer), og 401 uten sesjon (unntatt
/// `api/kode`, `api/innlogging` og `api/tjeneste/…`).
/// `GET api/meg` slår opp sesjonen når den finnes, men slipper kallet
/// gjennom uten: handleren svarer da `{"innlogget": false}`.
pub async fn mellomvare(State(t): State<Tilstand>, mut req: Request, neste: Next) -> Response {
    let sti = req.uri().path().to_string();
    if sti == "/api" || sti.starts_with("/api/") {
        let endrer = !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS)
            && !sti.starts_with("/api/tjeneste/");
        let har_header = req
            .headers()
            .get("x-kontakter")
            .and_then(|v| v.to_str().ok())
            == Some("1");
        if endrer && !har_header {
            return Feil::ny(StatusCode::FORBIDDEN, "Kallet mangler headeren X-Kontakter: 1")
                .into_response();
        }
        let apen = sti == "/api/kode"
            || sti == "/api/innlogging"
            || sti.starts_with("/api/passkey/inn/")
            || sti.starts_with("/api/tjeneste/");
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
                    let for_alle = FOR_ALLE.iter().any(|f| sti == *f || sti.starts_with(&format!("{f}/")));
                    if !inn.admin() && !for_alle {
                        return Feil::forbudt("Du har ikke tilgang til Kontakter. Innloggingen gjelder de andre tjenestene.")
                            .into_response();
                    }
                    req.extensions_mut().insert(inn);
                }
                None if valgfri => {}
                None => return Feil::ikke_innlogget().into_response(),
            }
        }
    }
    neste.run(req).await
}

// --- Bekreftelse ---------------------------------------------------------------

/// `POST api/bekreft/kode`: ny kode på SMS til den innloggede, for å bekrefte
/// før en av de farligste handlingene.
pub async fn bekreft_kode(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
) -> Result<Json<Value>, Feil> {
    let mobil: Option<String> = sqlx::query_scalar("select mobil from person where id = $1")
        .bind(inn.person_id)
        .fetch_one(&t.db)
        .await?;
    let mobil = mobil.ok_or_else(|| Feil::bad("Du har ikke mobilnummer i Kontakter"))?;
    if !t.grenser.nummer.tillat(&mobil, 3, Duration::from_secs(900)) {
        return Err(Feil::ny(StatusCode::TOO_MANY_REQUESTS, "For mange forsøk. Vent litt og prøv igjen."));
    }
    send_kode(&t, inn.person_id, &mobil).await?;
    Ok(Json(json!({ "melding": "Koden er sendt på SMS." })))
}

#[derive(Deserialize)]
struct BekreftInn {
    kode: String,
}

/// `POST api/bekreft` med `kode`: sesjonen er bekreftet fra nå.
pub async fn bekreft(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let b: BekreftInn = les(&kropp)?;
    if !sjekk_kode(&t.db, inn.person_id, &b.kode).await? {
        return Err(Feil::ny(StatusCode::UNAUTHORIZED, "Koden er feil eller utløpt"));
    }
    merk_bekreftet(&t.db, &inn.sesjon_hash).await?;
    Ok(Json(json!({ "bekreftet": true })))
}

pub async fn merk_bekreftet(db: &PgPool, sesjon_hash: &str) -> Result<(), Feil> {
    sqlx::query("update sesjon set bekreftet = now() where hash = $1")
        .bind(sesjon_hash)
        .execute(db)
        .await?;
    Ok(())
}

/// Personen bak en gyldig sesjon-cookie, for `oidc`. Samme regler som
/// mellomvaren, men uten kravet om adminrolle.
pub async fn sesjon_fra(db: &PgPool, headere: &HeaderMap) -> Result<Option<Innlogget>, Feil> {
    match sesjonstoken(headere) {
        None => Ok(None),
        Some(token) => Ok(hent_sesjon(db, &token).await?),
    }
}
