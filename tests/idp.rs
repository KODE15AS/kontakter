mod felles;

use std::collections::HashMap;

use axum::body::Body;
use axum::http::Request;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use felles::*;
use http_body_util::BodyExt;
use ring::signature::{UnparsedPublicKey, ECDSA_P256_SHA256_FIXED};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tower::ServiceExt;
use url::Url;

const UTSTEDER: &str = "https://kontakter.kode15.app";
const ADRESSE: &str = "https://nokkel.kode15.app/oidc/tilbake";
const HEMMELIGHET: &str = "prove-hemmelighet-som-er-lang-nok-0123456789";
const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk-prove";

struct Svar {
    status: u16,
    headere: HashMap<String, String>,
    json: Value,
}

async fn send(o: &O, req: Request<Body>) -> Svar {
    let svar = o.ruter.clone().oneshot(req).await.unwrap();
    let status = svar.status().as_u16();
    let headere = svar
        .headers()
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
        .collect();
    let kropp = svar.into_body().collect().await.unwrap().to_bytes();
    Svar { status, headere, json: serde_json::from_slice(&kropp).unwrap_or(Value::Null) }
}

async fn get(o: &O, sti: &str, cookie: Option<&str>) -> Svar {
    let mut b = Request::builder().uri(sti);
    if let Some(c) = cookie {
        b = b.header("cookie", c);
    }
    send(o, b.body(Body::empty()).unwrap()).await
}

async fn idp() -> O {
    let o = oppsett_med(|t| t.utsteder = Some(UTSTEDER.to_string())).await;
    tjeneste::oidc::lagre_klient(&o.pool, "nokkel", "Nøkkel", &[ADRESSE.to_string()], Some(HEMMELIGHET.to_string()), "nokkel")
        .await
        .unwrap()
        .unwrap();
    o
}

fn utfordring() -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(VERIFIER.as_bytes()))
}

fn authorize_sti(ekstra: &[(&str, &str)]) -> String {
    let mut u = Url::parse("http://x/oidc/authorize").unwrap();
    {
        let mut q = u.query_pairs_mut();
        let u = utfordring();
        let mut par: Vec<(&str, &str)> = vec![
            ("response_type", "code"),
            ("client_id", "nokkel"),
            ("redirect_uri", ADRESSE),
            ("scope", "openid"),
            ("state", "tilstand-1"),
            ("nonce", "nonce-1"),
            ("code_challenge", &u),
            ("code_challenge_method", "S256"),
        ];
        for (k, v) in ekstra {
            par.retain(|(pk, _)| pk != k);
            if !v.is_empty() {
                par.push((k, v));
            }
        }
        q.extend_pairs(par);
    }
    format!("/oidc/authorize?{}", u.query().unwrap())
}

fn parametre(location: &str) -> HashMap<String, String> {
    Url::parse(location).unwrap().query_pairs().into_owned().collect()
}

async fn kode(o: &O) -> String {
    let s = get(o, &authorize_sti(&[]), Some(&o.cookie)).await;
    assert_eq!(s.status, 302, "{:?}", s.json);
    let p = parametre(&s.headere["location"]);
    assert_eq!(p["state"], "tilstand-1");
    assert_eq!(p["iss"], UTSTEDER);
    p["code"].clone()
}

async fn token(o: &O, felter: &[(&str, &str)], basic: Option<(&str, &str)>) -> Svar {
    let kropp: String = url::form_urlencoded::Serializer::new(String::new()).extend_pairs(felter).finish();
    let mut b = Request::builder()
        .method("POST")
        .uri("/oidc/token")
        .header("content-type", "application/x-www-form-urlencoded");
    if let Some((id, h)) = basic {
        b = b.header("authorization", format!("Basic {}", STANDARD.encode(format!("{id}:{h}"))));
    }
    send(o, b.body(Body::from(kropp)).unwrap()).await
}

async fn bytt(o: &O, kode: &str) -> Svar {
    token(
        o,
        &[("grant_type", "authorization_code"), ("code", kode), ("redirect_uri", ADRESSE), ("code_verifier", VERIFIER)],
        Some(("nokkel", HEMMELIGHET)),
    )
    .await
}

/// Sjekker signaturen mot JWKS og gir kravene.
async fn sjekk_jwt(o: &O, jwt: &str) -> Value {
    let jwks = get(o, "/oidc/jwks", None).await.json;
    let deler: Vec<&str> = jwt.split('.').collect();
    assert_eq!(deler.len(), 3);
    let hode: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(deler[0]).unwrap()).unwrap();
    assert_eq!(hode["alg"], "ES256");
    let n = jwks["keys"].as_array().unwrap().iter().find(|k| k["kid"] == hode["kid"]).expect("nøkkelen er i JWKS");
    let mut punkt = vec![4u8];
    punkt.extend(URL_SAFE_NO_PAD.decode(n["x"].as_str().unwrap()).unwrap());
    punkt.extend(URL_SAFE_NO_PAD.decode(n["y"].as_str().unwrap()).unwrap());
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, &punkt)
        .verify(format!("{}.{}", deler[0], deler[1]).as_bytes(), &URL_SAFE_NO_PAD.decode(deler[2]).unwrap())
        .expect("signaturen stemmer");
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(deler[1]).unwrap()).unwrap()
}

// --- OIDC ------------------------------------------------------------------------------

#[tokio::test]
async fn oppsettet_peker_på_endepunktene() {
    let o = idp().await;
    let s = get(&o, "/.well-known/openid-configuration", None).await;
    assert_eq!(s.status, 200);
    assert_eq!(s.json["issuer"], UTSTEDER);
    assert_eq!(s.json["token_endpoint"], format!("{UTSTEDER}/oidc/token"));
    assert_eq!(s.json["code_challenge_methods_supported"], json!(["S256"]));
    let jwks = get(&o, "/oidc/jwks", None).await.json;
    assert_eq!(jwks["keys"][0]["crv"], "P-256");

    // Uten BASE_URL er OIDC av.
    let av = oppsett().await;
    assert_eq!(get(&av, "/.well-known/openid-configuration", None).await.status, 404);
    assert_eq!(get(&av, "/oidc/jwks", None).await.status, 404);
}

#[tokio::test]
async fn hele_innloggingen_gir_signert_id_token_og_userinfo_med_tilgang_nå() {
    let o = idp().await;
    let kode = kode(&o).await;
    let s = bytt(&o, &kode).await;
    assert_eq!(s.status, 200, "{:?}", s.json);
    assert_eq!(s.headere["cache-control"], "no-store");
    assert_eq!(s.json["token_type"], "Bearer");

    let krav = sjekk_jwt(&o, s.json["id_token"].as_str().unwrap()).await;
    assert_eq!(krav["iss"], UTSTEDER);
    assert_eq!(krav["aud"], "nokkel");
    assert_eq!(krav["sub"], o.admin_id.to_string());
    assert_eq!(krav["nonce"], "nonce-1");
    assert_eq!(krav["name"], "Prøve Admin");
    assert_eq!(krav["amr"], json!(["sms"]));
    assert!(krav.get("rettigheter").is_none() && krav.get("roller").is_none(), "tilgang står aldri i tokenet");

    // Koden brukes bare én gang.
    assert_eq!(bytt(&o, &kode).await.json["error"], "invalid_grant");

    let tilgang = s.json["access_token"].as_str().unwrap().to_string();
    let info = |t: String| {
        let o = &o;
        async move {
            send(o, Request::builder().uri("/oidc/userinfo").header("authorization", format!("Bearer {t}"))
                .body(Body::empty()).unwrap()).await
        }
    };
    let u = info(tilgang.clone()).await;
    assert_eq!(u.status, 200, "{:?}", u.json);
    assert_eq!(u.json["sub"], o.admin_id.to_string());
    assert_eq!(u.json["rettigheter"][0]["rettighet"], "kontakter:alt");
    assert_eq!(u.json["firmaer"][0]["roller"][0]["slug"], "super-admin");
    assert_eq!(info("feil".into()).await.status, 401);

    // Deaktivert person: tokenet gjelder ikke lenger.
    sqlx::query("update person set aktiv = false where id = $1").bind(o.admin_id).execute(&o.pool).await.unwrap();
    let u = info(tilgang).await;
    assert_eq!(u.status, 401);
    assert!(u.headere["www-authenticate"].contains("invalid_token"));
}

#[tokio::test]
async fn token_avviser_feil_hemmelighet_verifier_adresse_og_utløpt_kode() {
    let o = idp().await;
    let k = kode(&o).await;
    let felter = |kode: &str, verifier: &str, adresse: &str| {
        vec![
            ("grant_type".to_string(), "authorization_code".to_string()),
            ("code".to_string(), kode.to_string()),
            ("redirect_uri".to_string(), adresse.to_string()),
            ("code_verifier".to_string(), verifier.to_string()),
        ]
    };
    let som_ref = |v: &Vec<(String, String)>| v.iter().map(|(a, b)| (a.clone(), b.clone())).collect::<Vec<_>>();
    let f = som_ref(&felter(&k, VERIFIER, ADRESSE));
    let f: Vec<(&str, &str)> = f.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();

    let s = token(&o, &f, Some(("nokkel", "feil-hemmelighet"))).await;
    assert_eq!((s.status, s.json["error"].as_str()), (401, Some("invalid_client")));
    let s = token(&o, &f, None).await;
    assert_eq!(s.status, 401);

    // Med hemmeligheten i skjemaet, men feil verifier: koden er brukt opp.
    let mut f2 = f.clone();
    f2.retain(|(k, _)| *k != "code_verifier");
    f2.push(("code_verifier", "feil-verifier-feil-verifier-feil-verifier-123"));
    f2.push(("client_id", "nokkel"));
    f2.push(("client_secret", HEMMELIGHET));
    assert_eq!(token(&o, &f2, None).await.json["error"], "invalid_grant");
    assert_eq!(bytt(&o, &k).await.json["error"], "invalid_grant");

    let k = kode(&o).await;
    let s = token(
        &o,
        &[("grant_type", "authorization_code"), ("code", &k), ("redirect_uri", "https://annen.example/"), ("code_verifier", VERIFIER)],
        Some(("nokkel", HEMMELIGHET)),
    )
    .await;
    assert_eq!(s.json["error"], "invalid_grant");

    let k = kode(&o).await;
    sqlx::query("update autorisasjonskode set utloper = now() - interval '1 second'").execute(&o.pool).await.unwrap();
    assert_eq!(bytt(&o, &k).await.json["error"], "invalid_grant");

    let s = token(&o, &[("grant_type", "password")], Some(("nokkel", HEMMELIGHET))).await;
    assert_eq!(s.json["error"], "unsupported_grant_type");
}

// --- Offentlig klient (OAuth 2.1, PKCE uten hemmelighet) ---------------------------------

const KART: &str = "https://rutr-gateway.kode15.app/oidc/tilbake";

async fn med_kart() -> O {
    let o = idp().await;
    tjeneste::oidc::lagre_offentlig_klient(&o.pool, "rutr-gateway", "Kart over drengene", &[KART.to_string()], "rutr-gateway")
        .await
        .unwrap()
        .unwrap();
    o
}

async fn kart_kode(o: &O) -> String {
    let s = get(o, &authorize_sti(&[("client_id", "rutr-gateway"), ("redirect_uri", KART)]), Some(&o.cookie)).await;
    assert_eq!(s.status, 302, "{:?}", s.json);
    let til = &s.headere["location"];
    assert!(til.starts_with(KART), "{til}");
    parametre(til)["code"].clone()
}

fn kart_felter<'a>(kode: &'a str, verifier: &'a str) -> Vec<(&'a str, &'a str)> {
    vec![
        ("grant_type", "authorization_code"),
        ("code", kode),
        ("client_id", "rutr-gateway"),
        ("redirect_uri", KART),
        ("code_verifier", verifier),
    ]
}

#[tokio::test]
async fn offentlig_klient_bytter_kode_med_pkce_uten_hemmelighet() {
    let o = med_kart().await;
    let k = kart_kode(&o).await;
    let s = token(&o, &kart_felter(&k, VERIFIER), None).await;
    assert_eq!(s.status, 200, "{:?}", s.json);
    let krav = sjekk_jwt(&o, s.json["id_token"].as_str().unwrap()).await;
    assert_eq!(krav["aud"], "rutr-gateway");
    assert_eq!(krav["sub"], o.admin_id.to_string());

    // Tilgangstokenet virker mot userinfo, som Caddy bruker i forward_auth.
    let t = s.json["access_token"].as_str().unwrap();
    let u = send(&o, Request::builder().uri("/oidc/userinfo").header("authorization", format!("Bearer {t}"))
        .body(Body::empty()).unwrap()).await;
    assert_eq!(u.status, 200, "{:?}", u.json);
    assert_eq!(u.json["sub"], o.admin_id.to_string());

    // Koden brukes bare én gang.
    assert_eq!(token(&o, &kart_felter(&k, VERIFIER), None).await.json["error"], "invalid_grant");
}

#[tokio::test]
async fn offentlig_klient_som_sender_hemmelighet_avvises() {
    let o = med_kart().await;
    let k = kart_kode(&o).await;
    let mut f = kart_felter(&k, VERIFIER);
    f.push(("client_secret", "noe"));
    let s = token(&o, &f, None).await;
    assert_eq!((s.status, s.json["error"].as_str()), (401, Some("invalid_client")));
    let mut f = kart_felter(&k, VERIFIER);
    f.push(("client_secret", ""));
    assert_eq!(token(&o, &f, None).await.json["error"], "invalid_client");
    let s = token(&o, &kart_felter(&k, VERIFIER), Some(("rutr-gateway", "noe"))).await;
    assert_eq!(s.json["error"], "invalid_client");
    // Avvisningen brukte ikke opp koden.
    assert_eq!(token(&o, &kart_felter(&k, VERIFIER), None).await.status, 200);
}

#[tokio::test]
async fn klient_med_hemmelighet_kan_ikke_utelate_den() {
    let o = med_kart().await;
    let k = kode(&o).await;
    let f = [
        ("grant_type", "authorization_code"),
        ("code", k.as_str()),
        ("client_id", "nokkel"),
        ("redirect_uri", ADRESSE),
        ("code_verifier", VERIFIER),
    ];
    let s = token(&o, &f, None).await;
    assert_eq!((s.status, s.json["error"].as_str()), (401, Some("invalid_client")));
    let mut tom = f.to_vec();
    tom.push(("client_secret", ""));
    assert_eq!(token(&o, &tom, None).await.json["error"], "invalid_client");
    assert_eq!(token(&o, &f, Some(("nokkel", ""))).await.json["error"], "invalid_client");
    // Basic og client_secret samtidig, eller ulik client_id: avvist.
    let mut to = f.to_vec();
    to.push(("client_secret", HEMMELIGHET));
    assert_eq!(token(&o, &to, Some(("nokkel", HEMMELIGHET))).await.json["error"], "invalid_client");
    let mut annen = f.to_vec();
    annen.retain(|(k, _)| *k != "client_id");
    annen.push(("client_id", "rutr-gateway"));
    assert_eq!(token(&o, &annen, Some(("nokkel", HEMMELIGHET))).await.json["error"], "invalid_client");
    // Med hemmeligheten virker det som før.
    assert_eq!(bytt(&o, &k).await.status, 200);
}

#[tokio::test]
async fn offentlig_klient_avvises_med_feil_verifier_adresse_eller_annen_klients_kode() {
    let o = med_kart().await;
    let k = kart_kode(&o).await;
    let s = token(&o, &kart_felter(&k, "feil-verifier-feil-verifier-feil-verifier-123"), None).await;
    assert_eq!((s.status, s.json["error"].as_str()), (400, Some("invalid_grant")));

    let k = kart_kode(&o).await;
    let mut f = kart_felter(&k, VERIFIER);
    f.retain(|(k, _)| *k != "redirect_uri");
    f.push(("redirect_uri", ADRESSE));
    assert_eq!(token(&o, &f, None).await.json["error"], "invalid_grant");

    // En kode utstedt til nokkel kan ikke byttes av kartet.
    let k = kode(&o).await;
    let mut f = kart_felter(&k, VERIFIER);
    f.retain(|(k, _)| *k != "redirect_uri");
    f.push(("redirect_uri", ADRESSE));
    assert_eq!(token(&o, &f, None).await.json["error"], "invalid_grant");

    // Ukjent kode: invalid_grant, ikke invalid_client.
    let s = token(&o, &kart_felter("x", "abc"), None).await;
    assert_eq!(s.json["error"], "invalid_grant");
}

#[tokio::test]
async fn offentlig_klient_med_prompt_none_og_logout() {
    let o = med_kart().await;
    let sti = authorize_sti(&[("client_id", "rutr-gateway"), ("redirect_uri", KART), ("prompt", "none")]);
    let s = get(&o, &sti, None).await;
    assert_eq!(s.status, 302);
    assert!(s.headere["location"].starts_with(KART));
    assert_eq!(parametre(&s.headere["location"])["error"], "login_required");

    let s = get(&o, &sti, Some(&o.cookie)).await;
    assert!(parametre(&s.headere["location"]).contains_key("code"), "{}", s.headere["location"]);

    let s = get(&o, &format!("/oidc/logout?client_id=rutr-gateway&post_logout_redirect_uri={KART}"), Some(&o.cookie)).await;
    assert_eq!(s.status, 302);
    assert_eq!(s.headere["location"], KART);
    assert_eq!(o.get("/api/personer").await.0, 401);
}

#[tokio::test]
async fn oppsettet_har_none_og_databasen_blander_ikke_klienttypene() {
    let o = med_kart().await;
    let s = get(&o, "/.well-known/openid-configuration", None).await;
    assert_eq!(s.json["token_endpoint_auth_methods_supported"], json!(["client_secret_basic", "client_secret_post", "none"]));

    let blandet = sqlx::query("update klient set hemmelighet_hash = 'x' where id = 'rutr-gateway'").execute(&o.pool).await;
    assert!(blandet.is_err());
    let blandet = sqlx::query("update klient set offentlig = true where id = 'nokkel'").execute(&o.pool).await;
    assert!(blandet.is_err());

    // Bytte type med `ny` fjerner den gamle hemmeligheten.
    tjeneste::oidc::lagre_offentlig_klient(&o.pool, "nokkel", "Nøkkel", &[ADRESSE.to_string()], "nokkel").await.unwrap().unwrap();
    let hash: Option<String> = sqlx::query_scalar("select hemmelighet_hash from klient where id = 'nokkel'")
        .fetch_one(&o.pool)
        .await
        .unwrap();
    assert!(hash.is_none());
}

#[tokio::test]
async fn authorize_uten_innlogging_sender_til_flaten_og_feil_går_tilbake_til_tjenesten() {
    let o = idp().await;
    let s = get(&o, &authorize_sti(&[]), None).await;
    assert_eq!(s.status, 302);
    let til = &s.headere["location"];
    assert!(til.starts_with("/?tilbake="), "{til}");
    let tilbake = parametre(&format!("http://x{til}"))["tilbake"].clone();
    assert!(tilbake.starts_with("/oidc/authorize?"), "{tilbake}");
    assert!(tilbake.contains("client_id=nokkel"));

    let s = get(&o, &authorize_sti(&[("prompt", "none")]), None).await;
    assert_eq!(parametre(&s.headere["location"])["error"], "login_required");

    let s = get(&o, &authorize_sti(&[("code_challenge_method", "plain")]), Some(&o.cookie)).await;
    let p = parametre(&s.headere["location"]);
    assert_eq!(p["error"], "invalid_request");
    assert_eq!(p["state"], "tilstand-1");
    let s = get(&o, &authorize_sti(&[("scope", "profile")]), Some(&o.cookie)).await;
    assert_eq!(parametre(&s.headere["location"])["error"], "invalid_scope");

    // Ukjent tjeneste eller adresse: feilen vises her, ingen videresending.
    let s = get(&o, &authorize_sti(&[("client_id", "ukjent")]), Some(&o.cookie)).await;
    assert_eq!(s.status, 400);
    assert!(s.headere.get("location").is_none());
    let s = get(&o, &authorize_sti(&[("redirect_uri", "https://ond.example/")]), Some(&o.cookie)).await;
    assert_eq!(s.status, 400);
    assert!(s.headere.get("location").is_none());

    // Avslått tjeneste.
    sqlx::query("update klient set aktiv = false").execute(&o.pool).await.unwrap();
    assert_eq!(get(&o, &authorize_sti(&[]), Some(&o.cookie)).await.status, 400);
}

#[tokio::test]
async fn gjest_kan_logge_inn_i_tjenestene_gjennom_kontakter() {
    let o = idp().await;
    let f = o.firma("Leietager AS", None).await;
    let p = o.person("Gjest", "40000010", f).await;
    o.gi(p, f, "gjest", "1t").await;
    let g = o.som(p).await;
    let k = kode(&g).await;
    let s = bytt(&g, &k).await;
    let krav = sjekk_jwt(&g, s.json["id_token"].as_str().unwrap()).await;
    assert_eq!(krav["sub"], p.to_string());
    // Men flaten til Kontakter er stengt for gjesten.
    assert_eq!(g.get("/api/personer").await.0, 403);
}

#[tokio::test]
async fn logout_sletter_sesjonen_og_sender_bare_til_registrerte_adresser() {
    let o = idp().await;
    let s = get(&o, &format!("/oidc/logout?client_id=nokkel&post_logout_redirect_uri={ADRESSE}&state=s1"), Some(&o.cookie)).await;
    assert_eq!(s.status, 302);
    assert_eq!(s.headere["location"], format!("{ADRESSE}?state=s1"));
    assert!(s.headere["set-cookie"].contains("Max-Age=0"));
    assert_eq!(o.get("/api/personer").await.0, 401);

    let s = get(&o, "/oidc/logout?client_id=nokkel&post_logout_redirect_uri=https://ond.example/", None).await;
    assert_eq!(s.headere["location"], "/");
}

#[tokio::test]
async fn klienten_må_ha_https_og_lang_nok_hemmelighet() {
    let o = oppsett().await;
    let lagre = |id: &'static str, a: &'static str, h: Option<&'static str>| {
        let pool = o.pool.clone();
        async move {
            tjeneste::oidc::lagre_klient(&pool, id, "X", &[a.to_string()], h.map(String::from), "prove").await.unwrap()
        }
    };
    assert!(lagre("x", "http://nokkel.kode15.app/", None).await.is_err());
    assert!(lagre("x", "https://nokkel.kode15.app/#a", None).await.is_err());
    assert!(lagre("X Y", "https://nokkel.kode15.app/", None).await.is_err());
    assert!(lagre("x", "https://nokkel.kode15.app/", Some("kort")).await.is_err());
    assert!(lagre("x", "http://localhost:3000/tilbake", None).await.unwrap().len() >= 32);
}

// --- Bekreftelse -----------------------------------------------------------------------

async fn gammel_sesjon(o: &O) {
    sqlx::query("update sesjon set bekreftet = now() - interval '16 minutes'").execute(&o.pool).await.unwrap();
}

#[tokio::test]
async fn super_admin_velger_hvor_lenge_bekreftelsen_gjelder() {
    let o = oppsett().await;
    let meg = o.get("/api/meg").await.1["id"].as_i64().unwrap();
    assert_eq!(o.get("/api/meg").await.1["bekreft_minutter"], 15);
    let sti = format!("/api/personer/{meg}/bekreftelse");

    feil(&o.put(&sti, json!({"minutter": 30})).await, 400, "Velg 15 minutter, 1 time, 4 timer eller 12 timer");
    feil(&o.put(&sti, json!({})).await, 400, "Velg 15 minutter, 1 time, 4 timer eller 12 timer");
    let r = o.put(&sti, json!({"minutter": 60})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(o.get("/api/meg").await.1["bekreft_minutter"], 60);
    assert_eq!(o.get(&format!("/api/personer/{meg}")).await.1["bekreft_minutter"], 60);
    let logget: i64 = sqlx::query_scalar("select count(*) from hendelse where hva = 'person.bekreftelse_endret'")
        .fetch_one(&o.pool).await.unwrap();
    assert_eq!(logget, 1);

    // 16 minutter etter innloggingen: ingen ny bekreftelse med 1 time.
    gammel_sesjon(&o).await;
    assert_eq!(o.post("/api/roller", json!({"navn": "Etter 16 minutter"})).await.0, 200);

    // Etter en time spørres det igjen. Det gjelder også valget selv, så en
    // gammel økt kan ikke forlenge seg.
    sqlx::query("update sesjon set bekreftet = now() - interval '61 minutes'").execute(&o.pool).await.unwrap();
    let r = o.post("/api/roller", json!({"navn": "Etter 61 minutter"})).await;
    assert_eq!(r.0, 403);
    assert_eq!(r.1["bekreft"], true);
    assert_eq!(o.put(&sti, json!({"minutter": 720})).await.1["bekreft"], true);
    assert_eq!(o.get("/api/meg").await.1["bekreft_minutter"], 60);
}

#[tokio::test]
async fn de_farligste_handlingene_krever_bekreftelse_med_ny_kode() {
    let o = oppsett().await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    gammel_sesjon(&o).await;

    let r = o.post("/api/roller", json!({"navn": "Ny"})).await;
    assert_eq!(r.0, 403);
    assert_eq!(r.1["bekreft"], true);
    assert_eq!(o.post("/api/rettigheter", json!({"drengr": "nokkel", "slug": "x", "navn": "X"})).await.1["bekreft"], true);
    assert_eq!(o.put(&format!("/api/firmaer/{f}"), json!({"aktiv": false})).await.1["bekreft"], true);
    let kode15 = o.kode15().await;
    o.post(&format!("/api/personer/{p}/firmaer"), json!({"firma_id": kode15})).await;
    let super_admin = o.rolle("super-admin").await;
    let r = o.post("/api/tildelinger", json!({"person_id": p, "firma_id": kode15, "rolle_id": super_admin, "valg": "uten"})).await;
    assert_eq!(r.1["bekreft"], true, "{:?}", r.1);
    // Vanlige endringer krever ingen bekreftelse.
    assert_eq!(o.gi(p, f, "gjest", "1t").await["rolle_slug"], "gjest");

    // Feil kode, så riktig kode.
    assert_eq!(o.post("/api/bekreft/kode", json!({})).await.0, 200);
    assert_eq!(o.post("/api/bekreft", json!({"kode": "000000"})).await.0, 401);
    let (mobil, tekst) = o.tilstand.sms.fanget().last().cloned().unwrap();
    assert_eq!(mobil, "+4740000001");
    let kode: String = tekst.chars().filter(|c| c.is_ascii_digit()).take(6).collect();
    let r = o.post("/api/bekreft", json!({"kode": kode})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(o.post("/api/roller", json!({"navn": "Ny"})).await.0, 200);
}

#[tokio::test]
async fn sms_koden_får_linja_for_utfylling_med_https() {
    let o = oppsett_med(|t| {
        t.utsteder = Some(UTSTEDER.to_string());
        t.sms_domene = true;
    })
    .await;
    o.post("/api/bekreft/kode", json!({})).await;
    let (_, tekst) = o.tilstand.sms.fanget().last().cloned().unwrap();
    let kode: String = tekst.chars().filter(|c| c.is_ascii_digit()).take(6).collect();
    assert!(tekst.ends_with(&format!("\n\n@kontakter.kode15.app #{kode}")), "{tekst}");
}

#[tokio::test]
async fn sms_koden_er_uten_linja_når_sms_domene_er_av() {
    let o = oppsett_med(|t| t.utsteder = Some(UTSTEDER.to_string())).await;
    o.post("/api/bekreft/kode", json!({})).await;
    let (_, tekst) = o.tilstand.sms.fanget().last().cloned().unwrap();
    assert!(!tekst.contains('@'), "{tekst}");
    assert!(tekst.ends_with("Den gjelder i 10 minutter."), "{tekst}");
}

// --- Passkey ------------------------------------------------------------------------------

async fn med_passkey() -> O {
    oppsett_med(|t| t.webauthn = Some(tjeneste::passkey::oppsett("localhost", "http://localhost:8001").unwrap())).await
}

#[tokio::test]
async fn uten_oppsett_svarer_passkey_tydelig() {
    let o = oppsett().await;
    let r = o.post("/api/passkey/inn/start", json!({})).await;
    assert_eq!(r.0, 400);
    assert_eq!(r.1["feil"], "Passkey er ikke satt opp her. Logg inn med kode på SMS.");
    assert_eq!(o.get("/api/passkey").await.1["mulig"], false);
}

#[tokio::test]
async fn ny_passkey_krever_bekreftelse_og_ber_om_passkey_som_kan_finnes() {
    let o = med_passkey().await;
    let r = o.post("/api/passkey/ny/start", json!({})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    let valg = &r.1["valg"]["publicKey"];
    assert_eq!(valg["rp"]["id"], "localhost");
    assert_eq!(valg["authenticatorSelection"]["residentKey"], "required");
    assert_eq!(valg["authenticatorSelection"]["userVerification"], "required");

    gammel_sesjon(&o).await;
    assert_eq!(o.post("/api/passkey/ny/start", json!({})).await.1["bekreft"], true);
}

#[tokio::test]
async fn innlogging_med_passkey_avviser_ugyldig_svar_og_utfordringen_brukes_én_gang() {
    let o = med_passkey().await;
    let start = post_json(&o.ruter, "/api/passkey/inn/start", json!({}), &[], true).await;
    assert_eq!(start.svar.status, 200);
    let j: Value = serde_json::from_slice(&start.svar.kropp).unwrap();
    assert!(j["valg"].get("mediation").is_none());
    assert!(j["valg"]["publicKey"]["challenge"].is_string());
    let id = j["id"].as_str().unwrap();
    let falsk = json!({
        "id": "AAAA", "rawId": "AAAA", "type": "public-key",
        "response": {"authenticatorData": "AAAA", "clientDataJSON": "AAAA", "signature": "AAAA", "userHandle": "AAAA"}
    });
    let s = post_json(&o.ruter, "/api/passkey/inn/fullfor", json!({"id": id, "svar": falsk}), &[], true).await;
    assert_eq!(s.svar.status, 401);
    let s = post_json(&o.ruter, "/api/passkey/inn/fullfor", json!({"id": id, "svar": falsk}), &[], true).await;
    assert_eq!(s.svar.status, 401, "utfordringen er brukt opp");
    assert!(s.headere.iter().all(|(k, _)| k != "set-cookie"));
}

#[tokio::test]
async fn passkeyene_listes_og_fjernes_av_eieren_eller_super_admin() {
    let o = med_passkey().await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    let fa = o.rolle("firma-admin").await;
    o.post("/api/tildelinger", json!({"person_id": p, "firma_id": f, "rolle_id": fa, "valg": "uten"})).await;
    let mut ider = Vec::new();
    for (eier, cred) in [(o.admin_id, "a"), (p, "b")] {
        let id: i64 = sqlx::query_scalar(
            "insert into passkey (person_id, navn, credential_id, nokkel) values ($1, 'PC', $2, '{}') returning id",
        )
        .bind(eier)
        .bind(cred)
        .fetch_one(&o.pool)
        .await
        .unwrap();
        ider.push(id);
    }
    assert_eq!(o.get("/api/passkey").await.1["passkeys"].as_array().unwrap().len(), 1);
    assert_eq!(o.get(&format!("/api/passkey?person={p}")).await.1["passkeys"][0]["navn"], "PC");

    let firma_admin = o.som(p).await;
    assert_eq!(firma_admin.get(&format!("/api/passkey?person={}", o.admin_id)).await.0, 403);
    assert_eq!(firma_admin.post(&format!("/api/passkey/{}/fjern", ider[0]), json!({})).await.0, 404);
    assert_eq!(firma_admin.post(&format!("/api/passkey/{}/fjern", ider[1]), json!({})).await.0, 200);
    assert_eq!(o.post(&format!("/api/passkey/{}/fjern", ider[0]), json!({})).await.0, 200);
    let antall: i64 = sqlx::query_scalar("select count(*) from passkey").fetch_one(&o.pool).await.unwrap();
    assert_eq!(antall, 0);
}
