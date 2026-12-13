mod felles;

use std::sync::Arc;

use felles::*;
use serde_json::json;
use sqlx::PgPool;
use tjeneste::admin_cli::lag_admin;
use tjeneste::normaliser;
use tjeneste::sms::Sms;
use tjeneste::Tilstand;

struct Oppsett {
    pool: PgPool,
    sms: Arc<Sms>,
    ruter: axum::Router,
}

async fn oppsett_med(secure: bool) -> Oppsett {
    let pool = migrert_database().await;
    let sms = Arc::new(Sms::fanger());
    let mut t = Tilstand::ny(pool.clone(), sms.clone());
    t.cookie_secure = secure;
    Oppsett {
        pool,
        sms,
        ruter: ruter_med(t),
    }
}

async fn oppsett() -> Oppsett {
    oppsett_med(true).await
}

async fn be_om_kode(o: &Oppsett, mobil: &str) -> SvarMedHeadere {
    post_json(&o.ruter, "/api/kode", json!({ "mobil": mobil }), &[], true).await
}

/// Siste kode som er sendt (fra liksom-SMS-en): de seks sifrene i teksten.
fn siste_kode(o: &Oppsett) -> String {
    let (_, tekst) = o.sms.fanget().last().cloned().expect("en SMS er sendt");
    tekst
        .split_whitespace()
        .find(|d| d.trim_end_matches('.').len() == 6 && d.trim_end_matches('.').chars().all(|c| c.is_ascii_digit()))
        .unwrap()
        .trim_end_matches('.')
        .to_string()
}

async fn logg_inn(o: &Oppsett, mobil: &str, kode: &str) -> SvarMedHeadere {
    post_json(&o.ruter, "/api/innlogging", json!({ "mobil": mobil, "kode": kode }), &[], true).await
}

fn set_cookie(s: &SvarMedHeadere) -> String {
    s.headere
        .iter()
        .find(|(k, _)| k == "set-cookie")
        .map(|(_, v)| v.clone())
        .expect("Set-Cookie")
}

/// `api/meg` med cookien: alltid 200, og gir `innlogget`.
async fn er_innlogget(o: &Oppsett, cookie: &str) -> bool {
    let svar = hent_med_cookie(&o.ruter, "/api/meg", cookie).await;
    assert_eq!(svar.status, 200, "api/meg skal alltid svare 200");
    let json: serde_json::Value = serde_json::from_slice(&svar.kropp).unwrap();
    json["innlogget"].as_bool().expect("innlogget er sant eller usant")
}

/// En beskyttet rute med cookien: 200 med gyldig sesjon, 401 ellers.
async fn personer_status(o: &Oppsett, cookie: &str) -> u16 {
    hent_med_cookie(&o.ruter, "/api/personer", cookie).await.status
}

/// Lager en admin og logger inn. Gir cookien (`navn=verdi`).
async fn innlogget(o: &Oppsett, mobil: &str) -> String {
    lag_admin(&o.pool, "Prøve Admin", mobil).await.unwrap().unwrap();
    assert_eq!(be_om_kode(o, mobil).await.svar.status, 200);
    let kode = siste_kode(o);
    let svar = logg_inn(o, mobil, &kode).await;
    assert_eq!(svar.svar.status, 200);
    set_cookie(&svar).split(';').next().unwrap().to_string()
}

#[test]
fn mobil_blir_til_47_formen() {
    for inn in ["412 34 567", "41234567", "+47 412 34 567", "0047 41234567", "412-34-567"] {
        assert_eq!(normaliser::mobil(inn).unwrap(), "+4741234567", "{inn}");
    }
    assert_eq!(normaliser::mobil("+46 70 123 45 67").unwrap(), "+46701234567");
    for ugyldig in ["", "1234", "abc", "+47", "123456789", "+4741234567890123456"] {
        let e = normaliser::mobil(ugyldig).unwrap_err();
        assert_eq!(e.status.as_u16(), 400, "{ugyldig}");
        assert_eq!(e.melding, "Mobilnummeret er ikke gyldig");
    }
}

#[tokio::test]
async fn admin_lager_firmaet_første_gang_og_ikke_andre_gang() {
    let o = oppsett().await;
    let (p1, f1) = lag_admin(&o.pool, "A", "40000001").await.unwrap().unwrap();
    let (p2, f2) = lag_admin(&o.pool, "B", "40000002").await.unwrap().unwrap();
    assert_eq!(f1, f2);
    assert_ne!(p1, p2);
    let antall: i64 = sqlx::query_scalar("select count(*) from firma where navn = 'KODE15 AS'")
        .fetch_one(&o.pool)
        .await
        .unwrap();
    assert_eq!(antall, 1);
    // Samme nummer en gang til gir samme person.
    let (p3, _) = lag_admin(&o.pool, "A", "40000001").await.unwrap().unwrap();
    assert_eq!(p1, p3);
    let roller: i64 = sqlx::query_scalar(
        "select count(*) from tildeling t join rolle r on r.id = t.rolle_id where r.slug = 'super-admin'",
    )
    .fetch_one(&o.pool)
    .await
    .unwrap();
    assert_eq!(roller, 2);
}

#[tokio::test]
async fn admin_med_nummer_i_et_annet_firma_hører_til_begge() {
    let o = oppsett().await;
    sqlx::query("insert into firma (navn) values ('Andre AS')").execute(&o.pool).await.unwrap();
    sqlx::query("insert into person (navn, mobil) values ('X', '+4740000005')")
        .execute(&o.pool)
        .await
        .unwrap();
    sqlx::query("insert into tilknytning (person_id, firma_id) select p.id, f.id from person p, firma f")
        .execute(&o.pool)
        .await
        .unwrap();
    let (p, _) = lag_admin(&o.pool, "X", "40000005").await.unwrap().unwrap();
    let firmaer: i64 = sqlx::query_scalar("select count(*) from tilknytning where person_id = $1")
        .bind(p)
        .fetch_one(&o.pool)
        .await
        .unwrap();
    assert_eq!(firmaer, 2);
}

#[tokio::test]
async fn ukjent_nummer_får_likt_svar_og_ingen_kode() {
    let o = oppsett().await;
    lag_admin(&o.pool, "Prøve Admin", "40000001").await.unwrap().unwrap();

    let kjent = be_om_kode(&o, "40000001").await;
    let ukjent = be_om_kode(&o, "40000099").await;
    assert_eq!(kjent.svar.status, 200);
    assert_eq!(kjent.svar.status, ukjent.svar.status);
    assert_eq!(kjent.svar.kropp, ukjent.svar.kropp);
    // Bare den kjente fikk en SMS.
    assert_eq!(o.sms.fanget().len(), 1);
    assert_eq!(o.sms.fanget()[0].0, "+4740000001");
    let tekst = &o.sms.fanget()[0].1;
    assert!(!tekst.contains("http") && !tekst.contains("www"));
}

#[tokio::test]
async fn inaktiv_person_og_utløpt_rolle_får_ingen_kode_men_gjest_og_firma_admin_får() {
    let o = oppsett().await;
    lag_admin(&o.pool, "Inaktiv", "40000003").await.unwrap().unwrap();
    sqlx::query("update person set aktiv = false where mobil = '+4740000003'")
        .execute(&o.pool)
        .await
        .unwrap();
    sqlx::query("insert into firma (navn) values ('Andre AS')").execute(&o.pool).await.unwrap();
    for (mobil, rolle, slutt) in [
        ("+4740000004", "firma-admin", "now() - interval '1 minute'"),
        ("+4740000006", "gjest", "now() + interval '1 hour'"),
        ("+4740000007", "firma-admin", "now() + interval '1 hour'"),
    ] {
        sqlx::query(&format!(
            "with p as (insert into person (navn, mobil) values ('P', $1) returning id), \
                  f as (select id from firma where navn = 'Andre AS'), \
                  k as (insert into tilknytning (person_id, firma_id) select p.id, f.id from p, f) \
             insert into tildeling (person_id, firma_id, rolle_id, gyldig_til) \
             select p.id, f.id, r.id, {slutt} from p, f, rolle r where r.slug = $2"
        ))
        .bind(mobil)
        .bind(rolle)
        .execute(&o.pool)
        .await
        .unwrap();
    }

    assert_eq!(be_om_kode(&o, "40000003").await.svar.status, 200);
    assert_eq!(be_om_kode(&o, "40000004").await.svar.status, 200);
    assert!(o.sms.fanget().is_empty());
    // Kontakter er innloggingen for alle tjenestene, så gjesten får kode.
    assert_eq!(be_om_kode(&o, "40000006").await.svar.status, 200);
    assert_eq!(be_om_kode(&o, "40000007").await.svar.status, 200);
    assert_eq!(o.sms.fanget().len(), 2);
}

#[tokio::test]
async fn gjest_logger_inn_men_når_ikke_flaten_til_kontakter() {
    let o = oppsett().await;
    lag_admin(&o.pool, "Prøve Admin", "40000001").await.unwrap().unwrap();
    sqlx::query(
        "with p as (insert into person (navn, mobil) values ('Gjest', '+4740000006') returning id), \
              f as (select id from firma where navn = 'KODE15 AS'), \
              k as (insert into tilknytning (person_id, firma_id) select p.id, f.id from p, f) \
         insert into tildeling (person_id, firma_id, rolle_id, gyldig_til) \
         select p.id, f.id, r.id, now() + interval '1 hour' from p, f, rolle r where r.slug = 'gjest'",
    )
    .execute(&o.pool)
    .await
    .unwrap();
    be_om_kode(&o, "40000006").await;
    let kode = siste_kode(&o);
    let cookie = set_cookie(&logg_inn(&o, "40000006", &kode).await).split(';').next().unwrap().to_string();

    let meg: serde_json::Value = serde_json::from_slice(&hent_med_cookie(&o.ruter, "/api/meg", &cookie).await.kropp).unwrap();
    assert_eq!(meg["innlogget"], true);
    assert_eq!(meg["admin"], false);
    for sti in ["/api/personer", "/api/firmaer", "/api/oversikt", "/api/logg", "/api/roller"] {
        assert_eq!(hent_med_cookie(&o.ruter, sti, &cookie).await.status, 403, "GET {sti}");
    }
    assert_eq!(hent_med_cookie(&o.ruter, "/api/passkey", &cookie).await.status, 200);
    let s = post_json(&o.ruter, "/api/utlogging", json!({}), &[("cookie", &cookie)], true).await;
    assert_eq!(s.svar.status, 200);
}

#[tokio::test]
async fn fjerde_kall_for_samme_nummer_gir_429() {
    let o = oppsett().await;
    for _ in 0..3 {
        assert_eq!(be_om_kode(&o, "40000098").await.svar.status, 200);
    }
    let fjerde = be_om_kode(&o, "40000098").await;
    assert_eq!(fjerde.svar.status, 429);
    assert!(fjerde.svar.tekst().contains("For mange forsøk"));
}

#[tokio::test]
async fn tjue_kall_per_adresse_i_timen_og_så_429() {
    let o = oppsett().await;
    for i in 0..20 {
        let mobil = format!("4000{:04}", 1000 + i);
        let s = post_json(&o.ruter, "/api/kode", json!({ "mobil": mobil }), &[("x-forwarded-for", "10.1.2.3")], true).await;
        assert_eq!(s.svar.status, 200, "kall {i}");
    }
    let s = post_json(&o.ruter, "/api/kode", json!({ "mobil": "40002000" }), &[("x-forwarded-for", "10.1.2.3")], true).await;
    assert_eq!(s.svar.status, 429);
    // En annen adresse er ikke rammet.
    let s = post_json(&o.ruter, "/api/kode", json!({ "mobil": "40002001" }), &[("x-forwarded-for", "10.9.9.9")], true).await;
    assert_eq!(s.svar.status, 200);
}

#[tokio::test]
async fn fem_feil_forsøk_gjør_også_riktig_kode_ugyldig() {
    let o = oppsett().await;
    lag_admin(&o.pool, "Prøve Admin", "40000001").await.unwrap().unwrap();
    be_om_kode(&o, "40000001").await;
    let riktig = siste_kode(&o);
    let feil = if riktig == "000000" { "000001" } else { "000000" };
    for _ in 0..5 {
        let s = logg_inn(&o, "40000001", feil).await;
        assert_eq!(s.svar.status, 401);
        assert!(s.svar.tekst().contains("Koden er feil eller utløpt"));
    }
    assert_eq!(logg_inn(&o, "40000001", &riktig).await.svar.status, 401);
}

#[tokio::test]
async fn utløpt_kode_avvises() {
    let o = oppsett().await;
    lag_admin(&o.pool, "Prøve Admin", "40000001").await.unwrap().unwrap();
    be_om_kode(&o, "40000001").await;
    let kode = siste_kode(&o);
    sqlx::query("update engangskode set utloper = now() - interval '1 minute'")
        .execute(&o.pool)
        .await
        .unwrap();
    assert_eq!(logg_inn(&o, "40000001", &kode).await.svar.status, 401);
}

#[tokio::test]
async fn riktig_kode_gir_cookie_med_flaggene_og_setter_mobil_bekreftet() {
    let o = oppsett().await;
    lag_admin(&o.pool, "Prøve Admin", "40000001").await.unwrap().unwrap();
    be_om_kode(&o, "40000001").await;
    let kode = siste_kode(&o);
    let svar = logg_inn(&o, "40000001", &kode).await;
    assert_eq!(svar.svar.status, 200);
    let c = set_cookie(&svar);
    assert!(c.starts_with("kontakter_sesjon="), "{c}");
    assert!(c.contains("HttpOnly"));
    assert!(c.contains("SameSite=Strict"));
    assert!(c.contains("Secure"));

    let bekreftet: bool = sqlx::query_scalar("select mobil_bekreftet from person where mobil = '+4740000001'")
        .fetch_one(&o.pool)
        .await
        .unwrap();
    assert!(bekreftet);
    // Koden kan ikke brukes to ganger.
    assert_eq!(logg_inn(&o, "40000001", &kode).await.svar.status, 401);

    let cookie = c.split(';').next().unwrap();
    let meg = hent_med_cookie(&o.ruter, "/api/meg", cookie).await;
    assert_eq!(meg.status, 200);
    let json: serde_json::Value = serde_json::from_slice(&meg.kropp).unwrap();
    assert_eq!(json["innlogget"], true);
    assert_eq!(json["navn"], "Prøve Admin");
    assert_eq!(json["nokkel_koblet"], false);
}

/// Innloggingssiden spør `api/meg` før noen er logget inn. Det skal ikke gi
/// en feil i nettleseren: 200 med `innlogget: false`, uten navn. Alle andre
/// beskyttede ruter gir fortsatt 401.
#[tokio::test]
async fn meg_uten_sesjon_gir_200_med_innlogget_false_og_resten_gir_401() {
    let o = oppsett().await;
    lag_admin(&o.pool, "Prøve Admin", "40000001").await.unwrap().unwrap();

    for cookie in ["", "kontakter_sesjon=", "kontakter_sesjon=finnes-ikke"] {
        let svar = if cookie.is_empty() {
            hent(&o.ruter, "/api/meg").await
        } else {
            hent_med_cookie(&o.ruter, "/api/meg", cookie).await
        };
        assert_eq!(svar.status, 200, "api/meg med «{cookie}»");
        assert!(svar.innholdstype.starts_with("application/json"), "{}", svar.innholdstype);
        let json: serde_json::Value = serde_json::from_slice(&svar.kropp).unwrap();
        assert_eq!(json, json!({ "innlogget": false, "passkey_mulig": false }), "api/meg med «{cookie}»");
    }

    for sti in [
        "/api/personer",
        "/api/personer/1",
        "/api/firmaer",
        "/api/firmaer/1",
        "/api/roller",
        "/api/grupper",
        "/api/rettigheter",
        "/api/varsler",
        "/api/oversikt",
        "/api/logg",
    ] {
        assert_eq!(hent(&o.ruter, sti).await.status, 401, "GET {sti}");
        assert_eq!(
            hent_med_cookie(&o.ruter, sti, "kontakter_sesjon=finnes-ikke").await.status,
            401,
            "GET {sti} med ugyldig sesjon"
        );
    }
    for sti in [
        "/api/firmaer",
        "/api/personer",
        "/api/roller",
        "/api/grupper",
        "/api/utlogging",
        "/api/tildelinger",
        "/api/personer/1/invitasjon",
        "/api/personer/1/firmaer",
        "/api/tildelinger/1/endre",
        "/api/tildelinger/1/avslutt",
        "/api/tildelinger/1/angre",
        "/api/varsler/1/lost",
        "/api/fiken/synk",
    ] {
        let s = post_json(&o.ruter, sti, json!({}), &[], true).await;
        assert_eq!(s.svar.status, 401, "POST {sti}");
    }
    // POST på api/meg finnes ikke, og krever fortsatt headeren.
    let s = post_json(&o.ruter, "/api/meg", json!({}), &[], false).await;
    assert_eq!(s.svar.status, 403);
}

/// Sesjonen gjelder fra roten, så den følger med til `oidc/` også, og den
/// gamle kapselen på `/api` fjernes. Bak Ravnkodr er roten `/web/`.
#[tokio::test]
async fn cookie_gjelder_fra_roten_og_fjerner_den_gamle() {
    let o = oppsett().await;
    lag_admin(&o.pool, "Prøve Admin", "40000001").await.unwrap().unwrap();
    be_om_kode(&o, "40000001").await;
    let svar = logg_inn(&o, "40000001", &siste_kode(&o)).await;
    let alle: Vec<&String> = svar.headere.iter().filter(|(k, _)| k == "set-cookie").map(|(_, v)| v).collect();
    assert!(alle[0].contains("Path=/;") && !alle[0].contains("Max-Age=0"), "{alle:?}");
    assert!(alle.iter().any(|c| c.contains("Path=/api;") && c.contains("Max-Age=0")), "{alle:?}");

    be_om_kode(&o, "40000001").await;
    let kode = siste_kode(&o);
    let svar = post_json(&o.ruter, "/api/innlogging", json!({ "mobil": "40000001", "kode": kode }),
        &[("x-forwarded-prefix", "/web")], true).await;
    assert!(set_cookie(&svar).contains("Path=/web/;"), "{}", set_cookie(&svar));

    let rot = |p: &str| {
        let mut h = axum::http::HeaderMap::new();
        h.insert("x-forwarded-prefix", p.parse().unwrap());
        tjeneste::innlogging::rot(&h)
    };
    assert_eq!(rot("/web/"), "/web");
    assert_eq!(rot("/../x"), "");
    assert_eq!(rot("web"), "");
    assert_eq!(rot("/a;b"), "");
}

#[tokio::test]
async fn cookie_secure_false_gir_cookie_uten_secure() {
    let o = oppsett_med(false).await;
    lag_admin(&o.pool, "Prøve Admin", "40000001").await.unwrap().unwrap();
    be_om_kode(&o, "40000001").await;
    let kode = siste_kode(&o);
    let c = set_cookie(&logg_inn(&o, "40000001", &kode).await);
    assert!(c.contains("HttpOnly") && c.contains("SameSite=Strict"));
    assert!(!c.contains("Secure"), "{c}");
}

#[tokio::test]
async fn middleware_gir_401_uten_sesjon_og_403_uten_header() {
    let o = oppsett().await;
    let cookie = innlogget(&o, "40000001").await;

    // Uten sesjon: 401, også for endrende kall med header.
    assert_eq!(hent(&o.ruter, "/api/personer").await.status, 401);
    let s = post_json(&o.ruter, "/api/utlogging", json!({}), &[], true).await;
    assert_eq!(s.svar.status, 401);

    // Uten X-Kontakter: 403, selv med sesjon.
    let s = post_json(&o.ruter, "/api/utlogging", json!({}), &[("cookie", &cookie)], false).await;
    assert_eq!(s.svar.status, 403);
    // Innloggingen krever også headeren.
    let s = post_json(&o.ruter, "/api/kode", json!({"mobil": "40000001"}), &[], false).await;
    assert_eq!(s.svar.status, 403);
}

#[tokio::test]
async fn utlogging_sletter_sesjonen() {
    let o = oppsett().await;
    let cookie = innlogget(&o, "40000001").await;
    let s = post_json(&o.ruter, "/api/utlogging", json!({}), &[("cookie", &cookie)], true).await;
    assert_eq!(s.svar.status, 200);
    assert!(!er_innlogget(&o, &cookie).await);
    assert_eq!(personer_status(&o, &cookie).await, 401);
}

#[tokio::test]
async fn utløpt_sesjon_og_deaktivert_admin_gir_401() {
    let o = oppsett().await;
    let cookie = innlogget(&o, "40000001").await;
    assert!(er_innlogget(&o, &cookie).await);

    // Utløpt etter 12 timer uten bruk.
    sqlx::query("update sesjon set utloper = now() - interval '1 second'")
        .execute(&o.pool)
        .await
        .unwrap();
    assert!(!er_innlogget(&o, &cookie).await);
    assert_eq!(personer_status(&o, &cookie).await, 401);

    // Høyst 7 dager fra innloggingen, også med bruk.
    let cookie = {
        be_om_kode(&o, "40000001").await;
        let kode = siste_kode(&o);
        let c = set_cookie(&logg_inn(&o, "40000001", &kode).await);
        c.split(';').next().unwrap().to_string()
    };
    assert!(er_innlogget(&o, &cookie).await);
    sqlx::query("update sesjon set opprettet = now() - interval '8 days'")
        .execute(&o.pool)
        .await
        .unwrap();
    assert!(!er_innlogget(&o, &cookie).await);
    assert_eq!(personer_status(&o, &cookie).await, 401);

    // En deaktivert admins sesjon.
    be_om_kode(&o, "40000001").await;
    let kode = siste_kode(&o);
    let cookie = set_cookie(&logg_inn(&o, "40000001", &kode).await)
        .split(';')
        .next()
        .unwrap()
        .to_string();
    assert!(er_innlogget(&o, &cookie).await);
    assert_eq!(personer_status(&o, &cookie).await, 200);
    sqlx::query("update person set aktiv = false").execute(&o.pool).await.unwrap();
    assert!(!er_innlogget(&o, &cookie).await);
    assert_eq!(personer_status(&o, &cookie).await, 401);
}

#[tokio::test]
async fn bruk_forlenger_sesjonen_til_12_timer_fra_nå() {
    let o = oppsett().await;
    let cookie = innlogget(&o, "40000001").await;
    sqlx::query("update sesjon set utloper = now() + interval '1 minute'")
        .execute(&o.pool)
        .await
        .unwrap();
    assert!(er_innlogget(&o, &cookie).await);
    let timer: f64 = sqlx::query_scalar("select extract(epoch from (utloper - now()))::float8 / 3600 from sesjon")
        .fetch_one(&o.pool)
        .await
        .unwrap();
    assert!(timer > 11.9 && timer <= 12.0, "{timer}");
}

#[tokio::test]
async fn gatewayapi_klienten_sender_riktig_header_og_json_uten_lenke() {
    use axum::routing::post;
    use std::sync::Mutex;

    let fanget: Arc<Mutex<Vec<(Option<String>, serde_json::Value)>>> = Arc::new(Mutex::new(Vec::new()));
    let f2 = fanget.clone();
    let liksom = axum::Router::new().route(
        "/rest/mtsms",
        post(move |h: axum::http::HeaderMap, axum::Json(j): axum::Json<serde_json::Value>| {
            let f = f2.clone();
            async move {
                let auth = h.get("authorization").and_then(|v| v.to_str().ok()).map(String::from);
                f.lock().unwrap().push((auth, j));
                axum::Json(json!({"ids": [1]}))
            }
        }),
    );
    let lytter = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = lytter.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(lytter, liksom).await.unwrap() });

    let sms = Sms::gateway(
        format!("http://127.0.0.1:{port}/rest/mtsms"),
        "prove-token".into(),
        "KODE15".into(),
    );
    sms.send_kode(7, "+4740000001", "123456").await;

    let v = fanget.lock().unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].0.as_deref(), Some("Token prove-token"));
    assert_eq!(v[0].1["sender"], "KODE15");
    assert_eq!(v[0].1["recipients"][0]["msisdn"], 4740000001u64);
    let melding = v[0].1["message"].as_str().unwrap();
    assert_eq!(melding, "Koden din til Kontakter er 123456. Den gjelder i 10 minutter.");
    assert!(!melding.contains("http") && !melding.contains("www"));
}
