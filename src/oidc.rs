//! Kontakter er identitetstilbyderen (OpenID Connect) for tjenestene i
//! KODE15. Tjenestene sender brukeren hit for å logge inn, og får tilbake
//! hvem personen er.
//!
//! ID-tokenet sier bare hvem personen er. Roller og rettigheter står aldri i
//! et token: tjenesten spør `oidc/userinfo` eller `api/tjeneste/sjekk` når den
//! trenger svaret, og får det slik det er nå.
//!
//! Flyten er «authorization code» med PKCE (S256), og klienten har en
//! hemmelighet. Klientene registreres med `tjeneste klient ny`.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::header::{AUTHORIZATION, CACHE_CONTROL, LOCATION, WWW_AUTHENTICATE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use chrono::Utc;
use rand::Rng;
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use url::Url;

use crate::feil::Feil;
use crate::innlogging::{self, sha};
use crate::tilgang::KAN_LOGGE_INN;
use crate::{hendelse, tjeneste_api, Tilstand};

const KODE_SEKUNDER: i64 = 60;
const ID_TOKEN_SEKUNDER: i64 = 600;
const TILGANG_SEKUNDER: i64 = 3600;

fn utsteder(t: &Tilstand) -> Result<String, Feil> {
    t.utsteder.clone().ok_or_else(Feil::ikke_funnet)
}

fn tilfeldig() -> String {
    let mut byte = [0u8; 32];
    rand::thread_rng().fill(&mut byte);
    URL_SAFE_NO_PAD.encode(byte)
}

/// Sammenligner i konstant tid.
fn lik(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn ingen_lagring(mut svar: Response) -> Response {
    svar.headers_mut().insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    svar
}

// --- Signeringsnøkkelen ----------------------------------------------------------

struct Nokkel {
    kid: String,
    par: EcdsaKeyPair,
}

fn kid_for(par: &EcdsaKeyPair) -> String {
    hex::encode(&Sha256::digest(par.public_key().as_ref())[..8])
}

/// Den nyeste nøkkelen. Lages første gang den trengs.
async fn nokkel(db: &PgPool) -> Result<Nokkel, Feil> {
    let rng = SystemRandom::new();
    let rad: Option<Vec<u8>> =
        sqlx::query_scalar("select pkcs8 from signeringsnokkel order by opprettet desc, kid limit 1")
            .fetch_optional(db)
            .await?;
    let pkcs8 = match rad {
        Some(p) => p,
        None => {
            let ny = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng)
                .map_err(|_| Feil::ny(StatusCode::INTERNAL_SERVER_ERROR, "Kunne ikke lage nøkkel"))?;
            let par = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, ny.as_ref(), &rng)
                .map_err(|_| Feil::ny(StatusCode::INTERNAL_SERVER_ERROR, "Kunne ikke lage nøkkel"))?;
            sqlx::query("insert into signeringsnokkel (kid, pkcs8) values ($1, $2) on conflict do nothing")
                .bind(kid_for(&par))
                .bind(ny.as_ref())
                .execute(db)
                .await?;
            tracing::info!("Ny signeringsnøkkel for OIDC er laget.");
            ny.as_ref().to_vec()
        }
    };
    let par = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &pkcs8, &rng)
        .map_err(|_| Feil::ny(StatusCode::INTERNAL_SERVER_ERROR, "Signeringsnøkkelen er ødelagt"))?;
    Ok(Nokkel { kid: kid_for(&par), par })
}

fn jwt(n: &Nokkel, krav: &Value) -> Result<String, Feil> {
    let hode = json!({ "alg": "ES256", "typ": "JWT", "kid": n.kid });
    let melding = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(hode.to_string()),
        URL_SAFE_NO_PAD.encode(krav.to_string())
    );
    let signatur = n
        .par
        .sign(&SystemRandom::new(), melding.as_bytes())
        .map_err(|_| Feil::ny(StatusCode::INTERNAL_SERVER_ERROR, "Kunne ikke signere"))?;
    Ok(format!("{melding}.{}", URL_SAFE_NO_PAD.encode(signatur.as_ref())))
}

// --- Oppsett og nøkler -------------------------------------------------------------

/// `GET .well-known/openid-configuration`.
pub async fn oppsett(State(t): State<Tilstand>) -> Result<Json<Value>, Feil> {
    let i = utsteder(&t)?;
    Ok(Json(json!({
        "issuer": i,
        "authorization_endpoint": format!("{i}/oidc/authorize"),
        "token_endpoint": format!("{i}/oidc/token"),
        "userinfo_endpoint": format!("{i}/oidc/userinfo"),
        "jwks_uri": format!("{i}/oidc/jwks"),
        "end_session_endpoint": format!("{i}/oidc/logout"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["ES256"],
        "scopes_supported": ["openid", "profile", "email", "phone"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post", "none"],
        "code_challenge_methods_supported": ["S256"],
        "claims_supported": ["sub", "name", "email", "phone_number", "auth_time", "amr", "nonce"],
        "authorization_response_iss_parameter_supported": true,
        // KODE15: hvor lenge en Drengr kan stole på et svar før den spør igjen.
        "kode15_sjekk_sekunder": crate::innstilling::sjekk_minutter(&t.db).await? * 60,
    })))
}

/// `GET oidc/jwks`: de offentlige nøklene (P-256).
pub async fn jwks(State(t): State<Tilstand>) -> Result<Json<Value>, Feil> {
    utsteder(&t)?;
    nokkel(&t.db).await?;
    let rader: Vec<Vec<u8>> = sqlx::query_scalar("select pkcs8 from signeringsnokkel order by opprettet desc")
        .fetch_all(&t.db)
        .await?;
    let rng = SystemRandom::new();
    let nokler: Vec<Value> = rader
        .iter()
        .filter_map(|p| EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, p, &rng).ok())
        .map(|par| {
            let punkt = par.public_key().as_ref();
            json!({
                "kty": "EC", "crv": "P-256", "use": "sig", "alg": "ES256",
                "kid": kid_for(&par),
                "x": URL_SAFE_NO_PAD.encode(&punkt[1..33]),
                "y": URL_SAFE_NO_PAD.encode(&punkt[33..65]),
            })
        })
        .collect();
    Ok(Json(json!({ "keys": nokler })))
}

// --- authorize --------------------------------------------------------------------

/// Feil før vi vet at adressen er klientens: vises her, sendes ikke videre.
fn feilside(melding: &str) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "feil": melding }))).into_response()
}

fn tilbake_til(adresse: &str, par: &[(&str, &str)]) -> Response {
    let mut url = match Url::parse(adresse) {
        Ok(u) => u,
        Err(_) => return feilside("Adressen tilbake er ugyldig"),
    };
    {
        let mut q = url.query_pairs_mut();
        for (k, v) in par {
            q.append_pair(k, v);
        }
    }
    ingen_lagring((StatusCode::FOUND, [(LOCATION, url.to_string())]).into_response())
}

/// Hvordan klienten viser hvem den er ved kodebyttet.
enum Autentisering {
    /// Hashen av hemmeligheten. Den må sendes, med Basic eller i skjemaet.
    Hemmelighet(String),
    /// Offentlig klient (side i nettleseren): ingen hemmelighet, bare PKCE.
    Offentlig,
}

async fn klient(db: &PgPool, id: &str) -> Result<Option<(Vec<String>, Autentisering)>, Feil> {
    let rad: Option<(Vec<String>, bool, Option<String>)> =
        sqlx::query_as("select adresser, offentlig, hemmelighet_hash from klient where id = $1 and aktiv")
            .bind(id)
            .fetch_optional(db)
            .await?;
    Ok(rad.and_then(|(adresser, offentlig, hash)| match (offentlig, hash) {
        (true, None) => Some((adresser, Autentisering::Offentlig)),
        (false, Some(h)) => Some((adresser, Autentisering::Hemmelighet(h))),
        _ => None,
    }))
}

/// `GET oidc/authorize`. Uten innlogging sendes brukeren til innloggingen i
/// flaten, som kommer tilbake hit etterpå.
pub async fn authorize(
    State(t): State<Tilstand>,
    headere: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Feil> {
    let i = utsteder(&t)?;
    let p = |k: &str| q.get(k).map(String::as_str).unwrap_or("");
    let klient_id = p("client_id");
    let adresse = p("redirect_uri");
    let Some((adresser, _)) = klient(&t.db, klient_id).await? else {
        return Ok(feilside("Ukjent tjeneste (client_id)"));
    };
    if !adresser.iter().any(|a| a == adresse) {
        return Ok(feilside("Adressen tilbake (redirect_uri) er ikke registrert for tjenesten"));
    }
    let tilstand = p("state");
    let feil = |kode: &str, tekst: &str| {
        let mut par = vec![("error", kode), ("error_description", tekst), ("iss", i.as_str())];
        if !tilstand.is_empty() {
            par.push(("state", tilstand));
        }
        tilbake_til(adresse, &par)
    };
    if p("response_type") != "code" {
        return Ok(feil("unsupported_response_type", "Bare response_type=code"));
    }
    if !p("scope").split(' ').any(|s| s == "openid") {
        return Ok(feil("invalid_scope", "scope må ha openid"));
    }
    let utfordring = p("code_challenge");
    if p("code_challenge_method") != "S256" || utfordring.len() < 43 || utfordring.len() > 128 {
        return Ok(feil("invalid_request", "PKCE med S256 er påkrevd"));
    }

    let Some(inn) = innlogging::sesjon_fra(&t.db, &headere).await? else {
        if p("prompt") == "none" {
            return Ok(feil("login_required", "Ikke logget inn"));
        }
        let mut her = Url::parse("http://x/oidc/authorize").expect("fast adresse");
        her.query_pairs_mut().extend_pairs(q.iter());
        let sti = format!("/oidc/authorize?{}", her.query().unwrap_or(""));
        let mut til = Url::parse("http://x/").expect("fast adresse");
        til.query_pairs_mut().append_pair("tilbake", &sti);
        let lokal = format!("{}/?{}", innlogging::rot(&headere), til.query().unwrap_or(""));
        return Ok(ingen_lagring((StatusCode::FOUND, [(LOCATION, lokal)]).into_response()));
    };

    let kode = tilfeldig();
    let nonce = q.get("nonce").filter(|n| !n.is_empty() && n.len() <= 256);
    let mut tx = t.db.begin().await?;
    sqlx::query(&format!(
        "insert into autorisasjonskode (hash, klient_id, person_id, adresse, utfordring, nonce, metode, innlogget, utloper) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, now() + interval '{KODE_SEKUNDER} seconds')"
    ))
    .bind(sha(&kode))
    .bind(klient_id)
    .bind(inn.person_id)
    .bind(adresse)
    .bind(utfordring)
    .bind(nonce)
    .bind(&inn.metode)
    .bind(inn.bekreftet)
    .execute(&mut *tx)
    .await?;
    hendelse::skriv(&mut *tx, Some(inn.person_id), "oidc.innlogging", Some(&format!("person:{}", inn.person_id)),
        None, Some(json!({ "klient": klient_id }))).await?;
    tx.commit().await?;
    let mut par = vec![("code", kode.as_str()), ("iss", i.as_str())];
    if !tilstand.is_empty() {
        par.push(("state", tilstand));
    }
    Ok(tilbake_til(adresse, &par))
}

// --- token --------------------------------------------------------------------------

fn oauth_feil(status: StatusCode, kode: &str, tekst: &str) -> Response {
    ingen_lagring((status, Json(json!({ "error": kode, "error_description": tekst }))).into_response())
}

/// Klient-id og hemmelighet fra Basic-headeren eller fra skjemaet.
/// Klient-id-en, og hemmeligheten hvis den er sendt (Basic eller
/// `client_secret`). En tom hemmelighet regnes som sendt. Bare én måte er
/// lov: Basic sammen med `client_secret` eller en annen `client_id` avvises.
fn klient_fra(headere: &HeaderMap, skjema: &HashMap<String, String>) -> Option<(String, Option<String>)> {
    if let Some(basic) = headere
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Basic "))
    {
        let tekst = String::from_utf8(STANDARD.decode(basic.trim()).ok()?).ok()?;
        let (id, hemmelighet) = tekst.split_once(':')?;
        let dekod = |s: &str| url::form_urlencoded::parse(format!("x={s}").as_bytes()).next().map(|(_, v)| v.to_string());
        let id = dekod(id)?;
        if skjema.contains_key("client_secret") || skjema.get("client_id").is_some_and(|s| *s != id) {
            return None;
        }
        return Some((id, Some(dekod(hemmelighet)?)));
    }
    Some((skjema.get("client_id")?.clone(), skjema.get("client_secret").cloned()))
}

/// `POST oidc/token` (skjema): bytter koden i et ID-token og et tilgangstoken.
pub async fn token(State(t): State<Tilstand>, headere: HeaderMap, kropp: Bytes) -> Response {
    match token_i(&t, &headere, &kropp).await {
        Ok(svar) => svar,
        Err(f) => f.into_response(),
    }
}

async fn token_i(t: &Tilstand, headere: &HeaderMap, kropp: &[u8]) -> Result<Response, Feil> {
    let i = utsteder(t)?;
    let skjema: HashMap<String, String> = url::form_urlencoded::parse(kropp).into_owned().collect();
    let ugyldig_klient = || oauth_feil(StatusCode::UNAUTHORIZED, "invalid_client", "Ukjent tjeneste eller feil hemmelighet");
    let Some((klient_id, hemmelighet)) = klient_fra(headere, &skjema) else {
        return Ok(ugyldig_klient());
    };
    let Some((_, autentisering)) = klient(&t.db, &klient_id).await? else {
        return Ok(ugyldig_klient());
    };
    let godkjent = match (&autentisering, &hemmelighet) {
        (Autentisering::Offentlig, None) => true,
        (Autentisering::Hemmelighet(hash), Some(h)) => !h.is_empty() && lik(&sha(h), hash),
        _ => false,
    };
    if !godkjent {
        return Ok(ugyldig_klient());
    }
    if skjema.get("grant_type").map(String::as_str) != Some("authorization_code") {
        return Ok(oauth_feil(StatusCode::BAD_REQUEST, "unsupported_grant_type", "Bare authorization_code"));
    }
    let ugyldig_kode = || oauth_feil(StatusCode::BAD_REQUEST, "invalid_grant", "Koden er feil, brukt eller utløpt");
    let kode = skjema.get("code").cloned().unwrap_or_default();
    let rad: Option<(String, i64, String, String, Option<String>, String, chrono::DateTime<Utc>)> = sqlx::query_as(
        "delete from autorisasjonskode where hash = $1 and utloper > now() \
         returning klient_id, person_id, adresse, utfordring, nonce, metode, innlogget",
    )
    .bind(sha(&kode))
    .fetch_optional(&t.db)
    .await?;
    let Some((k_id, person_id, adresse, utfordring, nonce, metode, innlogget)) = rad else {
        return Ok(ugyldig_kode());
    };
    if k_id != klient_id || skjema.get("redirect_uri") != Some(&adresse) {
        return Ok(ugyldig_kode());
    }
    let verifier = skjema.get("code_verifier").cloned().unwrap_or_default();
    if !lik(&URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())), &utfordring) {
        return Ok(ugyldig_kode());
    }
    let person: Option<(String, Option<String>, Option<String>)> = sqlx::query_as(&format!(
        "select p.navn, p.mobil, p.epost from person p where p.id = $1 and p.aktiv and {KAN_LOGGE_INN}"
    ))
    .bind(person_id)
    .fetch_optional(&t.db)
    .await?;
    let Some((navn, mobil, epost)) = person else {
        return Ok(ugyldig_kode());
    };

    let na = Utc::now().timestamp();
    let mut krav = json!({
        "iss": i,
        "sub": person_id.to_string(),
        "aud": klient_id,
        "iat": na,
        "exp": na + ID_TOKEN_SEKUNDER,
        "auth_time": innlogget.timestamp(),
        "amr": if metode == "passkey" { json!(["hwk", "user"]) } else { json!(["sms"]) },
        "name": navn,
        "phone_number": mobil,
        "email": epost,
    });
    if let Some(n) = nonce {
        krav["nonce"] = json!(n);
    }
    let id_token = jwt(&nokkel(&t.db).await?, &krav)?;
    let tilgang = tilfeldig();
    sqlx::query(&format!(
        "insert into tilgangstoken (hash, klient_id, person_id, utloper) \
         values ($1, $2, $3, now() + interval '{TILGANG_SEKUNDER} seconds')"
    ))
    .bind(sha(&tilgang))
    .bind(&klient_id)
    .bind(person_id)
    .execute(&t.db)
    .await?;
    Ok(ingen_lagring(
        Json(json!({
            "access_token": tilgang,
            "token_type": "Bearer",
            "expires_in": TILGANG_SEKUNDER,
            "id_token": id_token,
            "scope": "openid",
        }))
        .into_response(),
    ))
}

// --- userinfo -----------------------------------------------------------------------

/// `GET oidc/userinfo` med tilgangstokenet: personen, firmaene, rollene og
/// rettighetene slik de er nå.
pub async fn userinfo(State(t): State<Tilstand>, headere: HeaderMap) -> Result<Response, Feil> {
    utsteder(&t)?;
    let token = headere
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .unwrap_or("");
    let person_id: Option<i64> = sqlx::query_scalar(&format!(
        "select p.id from tilgangstoken k join person p on p.id = k.person_id \
         where k.hash = $1 and k.utloper > now() and p.aktiv and {KAN_LOGGE_INN}"
    ))
    .bind(sha(token))
    .fetch_optional(&t.db)
    .await?;
    let Some(person_id) = person_id else {
        let mut svar = (StatusCode::UNAUTHORIZED, Json(json!({ "error": "invalid_token" }))).into_response();
        svar.headers_mut()
            .insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer error=\"invalid_token\""));
        return Ok(svar);
    };
    let p = tjeneste_api::person_med_tilgang(&t.db, person_id).await?.ok_or_else(Feil::ikke_funnet)?;
    Ok(ingen_lagring(
        Json(json!({
            "sub": person_id.to_string(),
            "name": p["navn"],
            "phone_number": p["mobil"],
            "email": p["epost"],
            "firmaer": p["firmaer"],
            "rettigheter": p["rettigheter"],
            "hentet": p["hentet"],
        }))
        .into_response(),
    ))
}

// --- logout ---------------------------------------------------------------------------

/// `GET oidc/logout`: logger ut av Kontakter (og dermed av felles
/// innlogging). Sender tilbake til `post_logout_redirect_uri` når den er en av
/// klientens adresser.
pub async fn logout(
    State(t): State<Tilstand>,
    headere: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Feil> {
    utsteder(&t)?;
    if let Some(inn) = innlogging::sesjon_fra(&t.db, &headere).await? {
        sqlx::query("delete from sesjon where hash = $1")
            .bind(&inn.sesjon_hash)
            .execute(&t.db)
            .await?;
    }
    let mut til = format!("{}/", innlogging::rot(&headere));
    if let (Some(id), Some(adresse)) = (q.get("client_id"), q.get("post_logout_redirect_uri")) {
        if let Some((adresser, _)) = klient(&t.db, id).await? {
            if adresser.iter().any(|a| a == adresse) {
                til = adresse.clone();
                if let Some(s) = q.get("state").filter(|s| !s.is_empty()) {
                    if let Ok(mut u) = Url::parse(adresse) {
                        u.query_pairs_mut().append_pair("state", s);
                        til = u.to_string();
                    }
                }
            }
        }
    }
    let mut svar = (StatusCode::FOUND, [(LOCATION, til)]).into_response();
    innlogging::sett_sesjon(&mut svar, "", t.cookie_secure, &headere);
    Ok(ingen_lagring(svar))
}

// --- Klientene (kommandolinjen) ----------------------------------------------------------

/// Adressen tilbake må være https, eller http til localhost for utvikling.
pub fn adresse_gyldig(a: &str) -> bool {
    match Url::parse(a) {
        Ok(u) => {
            u.fragment().is_none()
                && (u.scheme() == "https"
                    || (u.scheme() == "http" && matches!(u.host_str(), Some("localhost") | Some("127.0.0.1"))))
        }
        Err(_) => false,
    }
}

/// Lager eller bytter klienten. Gir hemmeligheten (vises bare én gang).
pub async fn lagre_klient(
    db: &PgPool,
    id: &str,
    navn: &str,
    adresser: &[String],
    hemmelighet: Option<String>,
    agent: &str,
) -> Result<Result<String, String>, sqlx::Error> {
    if let Some(feil) = klient_feil(id, navn, adresser).or_else(|| crate::tilgangsstyring::agent_feil(agent)) {
        return Ok(Err(feil));
    }
    let hemmelighet = match hemmelighet.map(|h| h.trim().to_string()) {
        Some(h) if h.len() >= 32 => h,
        Some(_) => return Ok(Err("Hemmeligheten må ha minst 32 tegn".into())),
        None => tilfeldig(),
    };
    skriv_klient(db, id, navn, adresser, Some(sha(&hemmelighet)), agent).await?;
    Ok(Ok(hemmelighet))
}

/// Lager eller bytter en offentlig klient: en side i nettleseren uten
/// hemmelighet, som bare har PKCE.
pub async fn lagre_offentlig_klient(
    db: &PgPool,
    id: &str,
    navn: &str,
    adresser: &[String],
    agent: &str,
) -> Result<Result<(), String>, sqlx::Error> {
    if let Some(feil) = klient_feil(id, navn, adresser).or_else(|| crate::tilgangsstyring::agent_feil(agent)) {
        return Ok(Err(feil));
    }
    skriv_klient(db, id, navn, adresser, None, agent).await?;
    Ok(Ok(()))
}

fn klient_feil(id: &str, navn: &str, adresser: &[String]) -> Option<String> {
    if !crate::normaliser::slug_gyldig(id) {
        return Some("Id-en kan bare ha små bokstaver, tall og bindestrek".into());
    }
    if navn.trim().is_empty() {
        return Some("Navnet mangler".into());
    }
    if adresser.is_empty() || !adresser.iter().all(|a| adresse_gyldig(a)) {
        return Some("Hver adresse tilbake må være https (eller http til localhost), uten #".into());
    }
    None
}

/// `hash` er `None` for en offentlig klient. `agent` er Drengr'en agenten
/// som registrerer, arbeider i (`--av`).
async fn skriv_klient(
    db: &PgPool,
    id: &str,
    navn: &str,
    adresser: &[String],
    hash: Option<String>,
    agent: &str,
) -> Result<(), sqlx::Error> {
    let offentlig = hash.is_none();
    let mut tx = db.begin().await?;
    sqlx::query(
        "insert into klient (id, navn, adresser, hemmelighet_hash, offentlig, endret_agent) \
         values ($1, $2, $3, $4, $5, $6) \
         on conflict (id) do update set navn = excluded.navn, adresser = excluded.adresser, \
           hemmelighet_hash = excluded.hemmelighet_hash, offentlig = excluded.offentlig, aktiv = true, \
           endret = now(), endret_agent = excluded.endret_agent",
    )
    .bind(id)
    .bind(navn.trim())
    .bind(adresser)
    .bind(hash)
    .bind(offentlig)
    .bind(agent)
    .execute(&mut *tx)
    .await?;
    hendelse::skriv_agent(&mut *tx, agent, "klient.lagret", Some(&format!("klient:{id}")),
        Some(json!({ "adresser": adresser, "offentlig": offentlig }))).await?;
    tx.commit().await?;
    Ok(())
}

/// `tjeneste klient av`: slår av en tjeneste. Gir `false` når den ikke finnes.
pub async fn sla_av_klient(db: &PgPool, id: &str, agent: &str) -> Result<Result<bool, String>, sqlx::Error> {
    if let Some(feil) = crate::tilgangsstyring::agent_feil(agent) {
        return Ok(Err(feil));
    }
    let mut tx = db.begin().await?;
    let r = sqlx::query("update klient set aktiv = false, endret = now(), endret_agent = $2 where id = $1")
        .bind(id)
        .bind(agent)
        .execute(&mut *tx)
        .await?;
    if r.rows_affected() != 1 {
        return Ok(Ok(false));
    }
    hendelse::skriv_agent(&mut *tx, agent, "klient.av", Some(&format!("klient:{id}")), None).await?;
    tx.commit().await?;
    Ok(Ok(true))
}
