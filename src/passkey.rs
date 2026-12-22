//! Passkey (WebAuthn): innlogging uten SMS og bekreftelse før de farligste
//! handlingene. Passkeyene bindes til `PASSKEY_RP_ID` (`kode15.app`), så de
//! gjelder alle tjenestene under domenet.
//!
//! Hver seremoni har to kall: `start` gir valgene til nettleseren og lagrer
//! tilstanden i `passkey_utfordring` (fem minutter, brukes én gang), og
//! `fullfor` sjekker svaret. Databasen har bare offentlige nøkler.

use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{Extension, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::Rng;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use webauthn_rs::prelude::{
    DiscoverableAuthentication, Passkey, PasskeyAuthentication, PasskeyRegistration,
    PublicKeyCredential, RegisterPublicKeyCredential, Url, Uuid,
};
use webauthn_rs::{Webauthn, WebauthnBuilder};

use crate::feil::{id_fra, Feil};
use crate::firma::json_fra;
use crate::innlogging::{self, avsender, les, sha};
use crate::tilgang::{Innlogget, KAN_LOGGE_INN};
use crate::{hendelse, Tilstand};

/// Første halvdel av bruker-id-en i passkeyen. Andre halvdel er person-id-en.
const UUID_HOY: u64 = 0x6b6f_6e74_616b_7465; // «kontakte»

/// Lager oppsettet. `origin` er adressen nettleseren bruker, for eksempel
/// `https://kontakter.kode15.app`. Underdomener av `rp_id` godtas.
pub fn oppsett(rp_id: &str, origin: &str) -> Result<Arc<Webauthn>, String> {
    let url = Url::parse(origin).map_err(|_| format!("Adressen for passkey er ugyldig: {origin}"))?;
    WebauthnBuilder::new(rp_id, &url)
        .and_then(|b| b.rp_name("KODE15").allow_subdomains(true).build())
        .map(Arc::new)
        .map_err(|e| format!("Passkey kan ikke settes opp for {rp_id} og {origin}: {e}"))
}

fn bruker_id(person_id: i64) -> Uuid {
    Uuid::from_u64_pair(UUID_HOY, person_id as u64)
}

fn person_fra(uuid: &Uuid) -> Option<i64> {
    let (hoy, lav) = uuid.as_u64_pair();
    (hoy == UUID_HOY).then_some(lav as i64)
}

fn webauthn(t: &Tilstand) -> Result<Arc<Webauthn>, Feil> {
    t.webauthn
        .clone()
        .ok_or_else(|| Feil::bad("Passkey er ikke satt opp her. Logg inn med kode på SMS."))
}

fn avvist() -> Feil {
    Feil::ny(StatusCode::UNAUTHORIZED, "Passkeyen ble ikke godtatt. Prøv igjen, eller logg inn med kode på SMS.")
}

async fn lagre_utfordring(
    db: &PgPool,
    formal: &str,
    person_id: Option<i64>,
    tilstand: Value,
) -> Result<String, Feil> {
    let id = {
        let mut byte = [0u8; 32];
        rand::thread_rng().fill(&mut byte);
        hex::encode(byte)
    };
    sqlx::query(
        "insert into passkey_utfordring (hash, formal, person_id, tilstand, utloper) \
         values ($1, $2, $3, $4, now() + interval '5 minutes')",
    )
    .bind(sha(&id))
    .bind(formal)
    .bind(person_id)
    .bind(tilstand)
    .execute(db)
    .await?;
    Ok(id)
}

/// Henter og sletter tilstanden. Feil formål, utløpt eller brukt gir `None`.
async fn ta_utfordring(
    db: &PgPool,
    id: &str,
    formal: &str,
) -> Result<Option<(Option<i64>, Value)>, Feil> {
    Ok(sqlx::query_as(
        "delete from passkey_utfordring where hash = $1 and formal = $2 and utloper > now() \
         returning person_id, tilstand",
    )
    .bind(sha(id))
    .bind(formal)
    .fetch_optional(db)
    .await?)
}

async fn passkeys_for(db: &PgPool, person_id: i64) -> Result<Vec<(i64, Passkey)>, Feil> {
    let rader: Vec<(i64, Value)> =
        sqlx::query_as("select id, nokkel from passkey where person_id = $1 order by id")
            .bind(person_id)
            .fetch_all(db)
            .await?;
    Ok(rader
        .into_iter()
        .filter_map(|(id, v)| serde_json::from_value(v).ok().map(|p| (id, p)))
        .collect())
}

fn credential_id(p: &Passkey) -> String {
    URL_SAFE_NO_PAD.encode::<&[u8]>(p.cred_id().as_ref())
}

/// Lagrer ny teller og `sist_brukt` etter en godkjent passkey.
async fn brukt(
    db: &PgPool,
    id: i64,
    mut passkey: Passkey,
    res: &webauthn_rs::prelude::AuthenticationResult,
) -> Result<(), Feil> {
    passkey.update_credential(res);
    sqlx::query("update passkey set nokkel = $2, sist_brukt = now() where id = $1")
        .bind(id)
        .bind(serde_json::to_value(&passkey).map_err(|_| avvist())?)
        .execute(db)
        .await?;
    Ok(())
}

// --- Legge til -------------------------------------------------------------------

/// `POST api/passkey/ny/start`. Krever innlogging som er bekreftet nylig
/// (`krev_bekreftet`).
pub async fn ny_start(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
) -> Result<Json<Value>, Feil> {
    let w = webauthn(&t)?;
    inn.krev_bekreftet()?;
    let (mobil, epost): (Option<String>, Option<String>) =
        sqlx::query_as("select mobil, epost from person where id = $1")
            .bind(inn.person_id)
            .fetch_one(&t.db)
            .await?;
    let brukernavn = mobil.or(epost).unwrap_or_else(|| inn.navn.clone());
    let finnes: Vec<_> = passkeys_for(&t.db, inn.person_id)
        .await?
        .iter()
        .map(|(_, p)| p.cred_id().clone())
        .collect();
    let (valg, tilstand) = w
        .start_passkey_registration(bruker_id(inn.person_id), &brukernavn, &inn.navn, Some(finnes))
        .map_err(|_| Feil::bad("Kunne ikke starte passkey"))?;
    let mut valg = serde_json::to_value(&valg).map_err(|_| Feil::ugyldig())?;
    // Passkeyen må kunne finnes uten mobilnummer (innlogging med ett trykk).
    if let Some(utvalg) = valg.pointer_mut("/publicKey/authenticatorSelection") {
        utvalg["residentKey"] = json!("required");
        utvalg["requireResidentKey"] = json!(true);
    }
    let id = lagre_utfordring(
        &t.db,
        "ny",
        Some(inn.person_id),
        serde_json::to_value(&tilstand).map_err(|_| Feil::ugyldig())?,
    )
    .await?;
    Ok(Json(json!({ "id": id, "valg": valg })))
}

#[derive(Deserialize)]
struct NyFullfor {
    id: String,
    navn: Option<String>,
    svar: RegisterPublicKeyCredential,
}

/// `POST api/passkey/ny/fullfor` med `id`, `navn` (for eksempel «Jørns PC»)
/// og `svar` fra nettleseren.
pub async fn ny_fullfor(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let w = webauthn(&t)?;
    let b: NyFullfor = les(&kropp)?;
    let (eier, tilstand) = ta_utfordring(&t.db, &b.id, "ny").await?.ok_or_else(avvist)?;
    if eier != Some(inn.person_id) {
        return Err(avvist());
    }
    let tilstand: PasskeyRegistration = serde_json::from_value(tilstand).map_err(|_| avvist())?;
    let passkey = w.finish_passkey_registration(&b.svar, &tilstand).map_err(|_| avvist())?;
    let navn = b
        .navn
        .map(|n| n.trim().chars().take(60).collect::<String>())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Passkey".to_string());
    let mut tx = t.db.begin().await?;
    let id: Option<i64> = sqlx::query_scalar(
        "insert into passkey (person_id, navn, credential_id, nokkel) values ($1, $2, $3, $4) \
         on conflict (credential_id) do nothing returning id",
    )
    .bind(inn.person_id)
    .bind(&navn)
    .bind(credential_id(&passkey))
    .bind(serde_json::to_value(&passkey).map_err(|_| avvist())?)
    .fetch_optional(&mut *tx)
    .await?;
    let id = id.ok_or_else(|| Feil::bad("Denne passkeyen er alt lagt til"))?;
    hendelse::skriv(&mut *tx, Some(inn.person_id), "passkey.lagt_til", Some(&format!("person:{}", inn.person_id)),
        None, Some(json!({ "passkey": id, "navn": navn }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "navn": navn })))
}

// --- Logge inn ---------------------------------------------------------------------

fn for_mange() -> Feil {
    Feil::ny(StatusCode::TOO_MANY_REQUESTS, "For mange forsøk. Vent litt og prøv igjen.")
}

/// `POST api/passkey/inn/start`: uten mobilnummer. Nettleseren viser
/// passkeyene den har for domenet.
pub async fn inn_start(State(t): State<Tilstand>, headere: HeaderMap) -> Result<Json<Value>, Feil> {
    let w = webauthn(&t)?;
    if !t.grenser.passkey.tillat(&avsender(&headere), 60, Duration::from_secs(3600)) {
        return Err(for_mange());
    }
    let (valg, tilstand) = w
        .start_discoverable_authentication()
        .map_err(|_| Feil::bad("Kunne ikke starte passkey"))?;
    let mut valg = serde_json::to_value(&valg).map_err(|_| Feil::ugyldig())?;
    // Flaten velger selv om nettleseren skal spørre med en gang eller vente
    // på at brukeren velger passkeyen i feltet.
    if let Value::Object(o) = &mut valg {
        o.remove("mediation");
    }
    let id = lagre_utfordring(&t.db, "inn", None, serde_json::to_value(&tilstand).map_err(|_| Feil::ugyldig())?).await?;
    Ok(Json(json!({ "id": id, "valg": valg })))
}

#[derive(Deserialize)]
struct Fullfor {
    id: String,
    svar: PublicKeyCredential,
}

/// `POST api/passkey/inn/fullfor`: ny sesjon når passkeyen hører til en
/// person som kan logge inn.
pub async fn inn_fullfor(
    State(t): State<Tilstand>,
    headere: HeaderMap,
    kropp: Bytes,
) -> Result<Response, Feil> {
    let w = webauthn(&t)?;
    if !t.grenser.passkey.tillat(&avsender(&headere), 60, Duration::from_secs(3600)) {
        return Err(for_mange());
    }
    let b: Fullfor = les(&kropp)?;
    let (_, tilstand) = ta_utfordring(&t.db, &b.id, "inn").await?.ok_or_else(avvist)?;
    let tilstand: DiscoverableAuthentication = serde_json::from_value(tilstand).map_err(|_| avvist())?;
    let (uuid, cred) = w.identify_discoverable_authentication(&b.svar).map_err(|_| avvist())?;
    let person_id = person_fra(&uuid).ok_or_else(avvist)?;
    let cred = URL_SAFE_NO_PAD.encode(cred);
    let rad: Option<(i64, Value)> = sqlx::query_as(&format!(
        "select k.id, k.nokkel from passkey k join person p on p.id = k.person_id \
         where k.credential_id = $1 and k.person_id = $2 and p.aktiv and {KAN_LOGGE_INN}"
    ))
    .bind(&cred)
    .bind(person_id)
    .fetch_optional(&t.db)
    .await?;
    let (id, nokkel) = rad.ok_or_else(avvist)?;
    let passkey: Passkey = serde_json::from_value(nokkel).map_err(|_| avvist())?;
    let res = w
        .finish_discoverable_authentication_v2(&b.svar, tilstand, &passkey)
        .map_err(|_| avvist())?;
    brukt(&t.db, id, passkey, &res).await?;

    let mut tx = t.db.begin().await?;
    let token = innlogging::ny_sesjon(&mut tx, person_id, "passkey").await?;
    tx.commit().await?;
    let mut svar = Json(json!({"melding": "Du er logget inn"})).into_response();
    innlogging::sett_sesjon(&mut svar, &token, t.cookie_secure, &headere);
    Ok(svar)
}

// --- Bekrefte ------------------------------------------------------------------------

/// `POST api/passkey/bekreft/start`: med passkeyene til den innloggede.
pub async fn bekreft_start(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
) -> Result<Json<Value>, Feil> {
    let w = webauthn(&t)?;
    let passkeys: Vec<Passkey> = passkeys_for(&t.db, inn.person_id).await?.into_iter().map(|(_, p)| p).collect();
    if passkeys.is_empty() {
        return Err(Feil::bad("Du har ingen passkey. Bekreft med kode på SMS."));
    }
    let (valg, tilstand) = w
        .start_passkey_authentication(&passkeys)
        .map_err(|_| Feil::bad("Kunne ikke starte passkey"))?;
    let id = lagre_utfordring(
        &t.db,
        "bekreft",
        Some(inn.person_id),
        serde_json::to_value(&tilstand).map_err(|_| Feil::ugyldig())?,
    )
    .await?;
    Ok(Json(json!({ "id": id, "valg": valg })))
}

/// `POST api/passkey/bekreft/fullfor`: sesjonen er bekreftet fra nå.
pub async fn bekreft_fullfor(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let w = webauthn(&t)?;
    let b: Fullfor = les(&kropp)?;
    let (eier, tilstand) = ta_utfordring(&t.db, &b.id, "bekreft").await?.ok_or_else(avvist)?;
    if eier != Some(inn.person_id) {
        return Err(avvist());
    }
    let tilstand: PasskeyAuthentication = serde_json::from_value(tilstand).map_err(|_| avvist())?;
    let res = w.finish_passkey_authentication(&b.svar, &tilstand).map_err(|_| avvist())?;
    let cred = URL_SAFE_NO_PAD.encode::<&[u8]>(res.cred_id().as_ref());
    let funnet = passkeys_for(&t.db, inn.person_id)
        .await?
        .into_iter()
        .find(|(_, p)| credential_id(p) == cred);
    if let Some((id, p)) = funnet {
        brukt(&t.db, id, p, &res).await?;
    }
    innlogging::merk_bekreftet(&t.db, &inn.sesjon_hash).await?;
    Ok(Json(json!({ "bekreftet": true })))
}

// --- Liste og fjerne -------------------------------------------------------------

#[derive(Deserialize)]
pub struct Hvem {
    person: Option<String>,
}

/// `GET api/passkey`: mine passkeys. Super admin kan se andres med `?person=`.
pub async fn liste(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Query(q): Query<Hvem>,
) -> Result<Json<Value>, Feil> {
    let person_id = match q.person.as_deref() {
        None => inn.person_id,
        Some(p) => {
            let p = id_fra(p)?;
            if p != inn.person_id {
                inn.krev_super()?;
            }
            p
        }
    };
    let tekst: String = sqlx::query_scalar(
        "select coalesce(json_agg(json_build_object('id', id, 'navn', navn, \
           'opprettet', opprettet, 'sist_brukt', sist_brukt) order by id), '[]'::json)::text \
         from passkey where person_id = $1",
    )
    .bind(person_id)
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json!({ "passkeys": json_fra(tekst), "mulig": t.webauthn.is_some() })))
}

/// `POST api/passkey/{id}/fjern`: min egen, eller hvem som helst for super
/// admin (for eksempel når noen mister telefonen).
pub async fn fjern(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let eier: Option<i64> = sqlx::query_scalar("select person_id from passkey where id = $1")
        .bind(id)
        .fetch_optional(&t.db)
        .await?;
    let eier = eier.ok_or_else(Feil::ikke_funnet)?;
    if eier != inn.person_id && !inn.super_admin {
        return Err(Feil::ikke_funnet());
    }
    let mut tx = t.db.begin().await?;
    sqlx::query("delete from passkey where id = $1").bind(id).execute(&mut *tx).await?;
    hendelse::skriv(&mut *tx, Some(inn.person_id), "passkey.fjernet", Some(&format!("person:{eier}")),
        None, Some(json!({ "passkey": id }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "fjernet": true })))
}
