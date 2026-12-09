mod felles;

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use axum::Router;
use felles::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tjeneste::admin_cli::lag_admin;
use tjeneste::liksom_nokkel;
use tjeneste::nokkel::Nokkel;

const TJENESTE_TOKEN: &str = "prove-tjeneste-token";
const NOKKEL_TOKEN: &str = "prove-nokkel-token";

struct O {
    pool: PgPool,
    ruter: Router,
    cookie: String,
}

/// Starter en liksom-tjeneste (eller en annen ruter) på en ledig port.
async fn start(ruter: Router) -> String {
    let lytter = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let adresse = format!("http://{}", lytter.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(lytter, ruter).await;
    });
    adresse
}

async fn start_liksom() -> String {
    start(liksom_nokkel::app(liksom_nokkel::Liksom::ny(NOKKEL_TOKEN))).await
}

async fn sett_modus(url: &str, modus: &str) {
    let r = reqwest::Client::new()
        .put(format!("{url}/liksom/modus"))
        .body(modus.to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(r.status().as_u16(), 200);
}

async fn mottatt(url: &str) -> Vec<Value> {
    reqwest::get(format!("{url}/liksom/mottatt"))
        .await
        .unwrap()
        .json::<Vec<Value>>()
        .await
        .unwrap()
}

async fn oppsett_med(tjeneste_token: Option<&str>, nokkel: Option<Nokkel>) -> O {
    let pool = migrert_database().await;
    let (admin_id, _) = lag_admin(&pool, "Prøve Admin", "40000001").await.unwrap().unwrap();
    let token = "prove-sesjon-token";
    sqlx::query("insert into sesjon (hash, person_id, utloper) values ($1, $2, now() + interval '1 hour')")
        .bind(hex::encode(Sha256::digest(token.as_bytes())))
        .bind(admin_id)
        .execute(&pool)
        .await
        .unwrap();
    let mut t = tjeneste::Tilstand::ny(pool.clone(), Arc::new(tjeneste::sms::Sms::fanger()));
    t.tjeneste_token_hash = tjeneste_token.map(tjeneste::tjeneste_api::token_hash);
    t.nokkel = nokkel;
    let o = O {
        ruter: ruter_med(t),
        pool,
        cookie: format!("kontakter_sesjon={token}"),
    };
    assert_eq!(post(&o, "/api/adgangsgrupper", json!({"slug": "port", "navn": "Port"})).await.0, 200);
    o
}

async fn send(o: &O, metode: &str, sti: &str, kropp: Option<Value>) -> (u16, Value) {
    let mut b = Request::builder().method(metode).uri(sti).header("cookie", &o.cookie);
    let body = match kropp {
        Some(k) => {
            b = b.header("content-type", "application/json").header("x-kontakter", "1");
            Body::from(k.to_string())
        }
        None => Body::empty(),
    };
    let s = kall(&o.ruter, b.body(body).unwrap()).await;
    (s.status, serde_json::from_slice(&s.kropp).unwrap_or(Value::Null))
}
async fn get(o: &O, sti: &str) -> (u16, Value) {
    send(o, "GET", sti, None).await
}
async fn post(o: &O, sti: &str, k: Value) -> (u16, Value) {
    send(o, "POST", sti, Some(k)).await
}
async fn put(o: &O, sti: &str, k: Value) -> (u16, Value) {
    send(o, "PUT", sti, Some(k)).await
}

/// Kall mot `api/tjeneste/…` uten sesjon, med den gitte Authorization-headeren.
async fn tjeneste(o: &O, sti: &str, auth: Option<&str>) -> (u16, Value) {
    let mut b = Request::builder().uri(sti);
    if let Some(a) = auth {
        b = b.header("authorization", a);
    }
    let s = kall(&o.ruter, b.body(Body::empty()).unwrap()).await;
    (s.status, serde_json::from_slice(&s.kropp).unwrap_or(Value::Null))
}
async fn ok_kall(o: &O, sti: &str) -> (u16, Value) {
    tjeneste(o, sti, Some(&format!("Bearer {TJENESTE_TOKEN}"))).await
}

async fn person(o: &O, mobil: &str, roller: &[&str]) -> i64 {
    let r = post(
        o,
        "/api/personer",
        json!({"navn": format!("P {mobil}"), "mobil": mobil, "privatperson": true, "roller": roller}),
    )
    .await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    r.1["id"].as_i64().unwrap()
}

async fn gi_adgang(o: &O, p: i64, valg: &str) -> Value {
    let r = post(o, &format!("/api/personer/{p}/adgang"), json!({"adgangsgruppe": "port", "valg": valg})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    r.1
}

// --- Tjeneste-API --------------------------------------------------------------

#[tokio::test]
async fn uten_token_i_konfigurasjonen_er_api_et_stengt() {
    let o = oppsett_med(None, None).await;
    for sti in ["/api/tjeneste/personer", "/api/tjeneste/personer/1", "/api/tjeneste/adgangsgrupper"] {
        let (s, j) = tjeneste(&o, sti, Some(&format!("Bearer {TJENESTE_TOKEN}"))).await;
        assert_eq!(s, 503, "{sti}");
        assert!(j["feil"].is_string());
    }
}

#[tokio::test]
async fn uten_og_med_feil_token_er_401_og_riktig_token_er_200() {
    let o = oppsett_med(Some(TJENESTE_TOKEN), None).await;
    assert_eq!(tjeneste(&o, "/api/tjeneste/personer", None).await.0, 401);
    let (s, j) = tjeneste(&o, "/api/tjeneste/personer", Some("Bearer feil")).await;
    assert_eq!(s, 401);
    assert!(j["feil"].is_string());
    assert_eq!(tjeneste(&o, "/api/tjeneste/personer", Some("Bearer ")).await.0, 401);
    assert_eq!(tjeneste(&o, "/api/tjeneste/personer", Some(TJENESTE_TOKEN)).await.0, 401);
    assert_eq!(ok_kall(&o, "/api/tjeneste/personer").await.0, 200);
    // En sesjon gir ikke tilgang, og tjenesten trenger ikke X-Kontakter.
    let mut b = Request::builder().uri("/api/tjeneste/personer").header("cookie", &o.cookie);
    b = b.header("x-forwarded-for", "1.2.3.4");
    let s = kall(&o.ruter, b.body(Body::empty()).unwrap()).await;
    assert_eq!(s.status, 401);
}

#[tokio::test]
async fn personene_har_formen_fra_spesifikasjonen_med_inaktive() {
    let o = oppsett_med(Some(TJENESTE_TOKEN), None).await;
    let a = person(&o, "40000010", &["gjest", "ansatt"]).await;
    let b = person(&o, "40000011", &["ansatt"]).await;
    let uten = gi_adgang(&o, b, "uten").await;
    assert!(uten["gyldig_til"].is_null());
    let r = post(&o, &format!("/api/personer/{a}/adgang"), json!({"adgangsgruppe": "port", "valg": "1t"})).await;
    assert_eq!(r.0, 200);
    let (s, _) = put(&o, &format!("/api/personer/{b}"), json!({"aktiv": false})).await;
    assert_eq!(s, 200);

    let (s, j) = ok_kall(&o, "/api/tjeneste/personer").await;
    assert_eq!(s, 200);
    assert!(j["hentet"].is_string());
    let liste = j["personer"].as_array().unwrap();
    let pa = liste.iter().find(|p| p["id"] == a).unwrap();
    for felt in ["id", "navn", "mobil", "epost", "aktiv", "roller", "firma", "adgang", "endret"] {
        assert!(pa.get(felt).is_some(), "mangler {felt}");
    }
    assert_eq!(pa["mobil"], "+4740000010");
    assert_eq!(pa["aktiv"], true);
    assert_eq!(pa["roller"], json!(["ansatt", "gjest"]));
    assert!(pa["firma"]["id"].is_i64() && pa["firma"]["navn"].is_string());
    assert_eq!(pa["adgang"][0]["gruppe"], "port");
    assert!(pa["adgang"][0]["gyldig_til"].as_str().unwrap().ends_with('Z'));
    // Den inaktive er med, og adgangen er avsluttet.
    let pb = liste.iter().find(|p| p["id"] == b).unwrap();
    assert_eq!(pb["aktiv"], false);
    assert_eq!(pb["adgang"], json!([]));

    // Uten sluttid gir null.
    let c = person(&o, "40000012", &["ansatt"]).await;
    gi_adgang(&o, c, "uten").await;
    let (s, j) = ok_kall(&o, &format!("/api/tjeneste/personer/{c}")).await;
    assert_eq!(s, 200);
    assert!(j["hentet"].is_string());
    assert!(j["person"]["adgang"][0]["gyldig_til"].is_null());
}

#[tokio::test]
async fn ukjent_id_er_404_og_id_som_ikke_er_et_tall_er_400() {
    let o = oppsett_med(Some(TJENESTE_TOKEN), None).await;
    let (s, j) = ok_kall(&o, "/api/tjeneste/personer/999999").await;
    assert_eq!(s, 404);
    assert!(j["feil"].is_string());
    let (s, j) = ok_kall(&o, "/api/tjeneste/personer/abc").await;
    assert_eq!(s, 400);
    assert!(j["feil"].is_string());
}

#[tokio::test]
async fn utlopt_adgang_er_ikke_med_og_avsluttet_adgang_er_borte_med_en_gang() {
    let o = oppsett_med(Some(TJENESTE_TOKEN), None).await;
    let p = person(&o, "40000010", &["ansatt"]).await;
    // En rad som utløp for et sekund siden, satt rett i databasen.
    sqlx::query(
        "insert into person_adgang (person_id, gruppe, gyldig_til) values ($1, 'port', now() - interval '1 second')",
    )
    .bind(p)
    .execute(&o.pool)
    .await
    .unwrap();
    let (_, j) = ok_kall(&o, &format!("/api/tjeneste/personer/{p}")).await;
    assert_eq!(j["person"]["adgang"], json!([]));
    // Personkortet har den fortsatt.
    let (_, kort) = get(&o, &format!("/api/personer/{p}")).await;
    assert_eq!(kort["adgang"].as_array().unwrap().len(), 1);
    assert_eq!(kort["adgang"][0]["lopende"], false);

    // Ny adgang: med, så avsluttet: borte med en gang.
    let ny = gi_adgang(&o, p, "4t").await;
    let (_, j) = ok_kall(&o, &format!("/api/tjeneste/personer/{p}")).await;
    assert_eq!(j["person"]["adgang"].as_array().unwrap().len(), 1);
    let (s, _) = post(&o, &format!("/api/adgang/{}/avslutt", ny["id"]), json!({})).await;
    assert_eq!(s, 200);
    let (_, j) = ok_kall(&o, &format!("/api/tjeneste/personer/{p}")).await;
    assert_eq!(j["person"]["adgang"], json!([]));
}

#[tokio::test]
async fn adgangsgrupper_i_api_et() {
    let o = oppsett_med(Some(TJENESTE_TOKEN), None).await;
    let (s, j) = ok_kall(&o, "/api/tjeneste/adgangsgrupper").await;
    assert_eq!(s, 200);
    assert_eq!(j["adgangsgrupper"], json!([{"slug": "port", "navn": "Port"}]));
}

// --- Invitasjonen --------------------------------------------------------------

fn nokkel(url: &str) -> Option<Nokkel> {
    Some(Nokkel::ny(url, NOKKEL_TOKEN))
}

async fn invitasjoner_i_tabellen(o: &O, p: i64) -> Vec<(String, Option<String>)> {
    sqlx::query_as("select status, melding from invitasjon where person_id = $1 order by id")
        .bind(p)
        .fetch_all(&o.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn invitasjon_sendt_og_feilet_lagres_og_vises() {
    let url = start_liksom().await;
    let o = oppsett_med(Some(TJENESTE_TOKEN), nokkel(&url)).await;
    assert_eq!(get(&o, "/api/meg").await.1["nokkel_koblet"], true);
    let p = person(&o, "40000010", &["ansatt"]).await;
    gi_adgang(&o, p, "uten").await;
    let sti = format!("/api/personer/{p}/invitasjon");

    let (s, j) = post(&o, &sti, json!({})).await;
    assert_eq!(s, 200, "{j:?}");
    assert_eq!(j["status"], "sendt");
    let m = mottatt(&url).await;
    let inv: Vec<_> = m.iter().filter(|k| k["sti"] == "/api/kontakter/invitasjon").collect();
    assert_eq!(inv.len(), 1);
    assert_eq!(inv[0]["person_id"], p);

    sett_modus(&url, "feil").await;
    let (s, j) = post(&o, &sti, json!({})).await;
    assert_eq!(s, 200, "{j:?}");
    assert_eq!(j["status"], "feilet");
    assert_eq!(j["melding"], "Liksom-feil: nøkkelen ble ikke sendt");

    let rader = invitasjoner_i_tabellen(&o, p).await;
    assert_eq!(rader.len(), 2);
    assert_eq!(rader[0], ("sendt".to_string(), None));
    assert_eq!(
        rader[1],
        ("feilet".to_string(), Some("Liksom-feil: nøkkelen ble ikke sendt".to_string()))
    );
    let (_, kort) = get(&o, &format!("/api/personer/{p}")).await;
    let lista = kort["invitasjoner"].as_array().unwrap();
    assert_eq!(lista.len(), 2);
    assert_eq!(lista[0]["status"], "feilet");

    // Ingen nye forsøk i bakgrunnen.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let inv = mottatt(&url).await.iter().filter(|k| k["sti"] == "/api/kontakter/invitasjon").count();
    assert_eq!(inv, 2);
}

#[tokio::test]
async fn invitasjon_nar_nokkel_er_nede_eller_bruker_feil_token_feiler_og_lagres() {
    let url = start_liksom().await;
    let o = oppsett_med(Some(TJENESTE_TOKEN), nokkel(&url)).await;
    let p = person(&o, "40000010", &["admin"]).await; // admin trenger ingen adgang
    sett_modus(&url, "nede").await;
    let (s, j) = post(&o, &format!("/api/personer/{p}/invitasjon"), json!({})).await;
    assert_eq!(s, 200, "{j:?}");
    assert_eq!(j["status"], "feilet");
    assert!(j["melding"].as_str().unwrap().len() > 3);
    assert_eq!(invitasjoner_i_tabellen(&o, p).await[0].0, "feilet");
}

#[tokio::test]
async fn invitasjon_med_tidsavbrudd_gir_feilet() {
    let treg = Router::new().route(
        "/api/kontakter/invitasjon",
        axum::routing::post(|| async {
            tokio::time::sleep(Duration::from_secs(3)).await;
            axum::Json(json!({"sendt": true}))
        }),
    );
    let url = start(treg).await;
    let mut n = Nokkel::ny(&url, NOKKEL_TOKEN);
    n.frist = Duration::from_millis(300);
    let o = oppsett_med(Some(TJENESTE_TOKEN), Some(n)).await;
    let p = person(&o, "40000010", &["admin"]).await;
    let (s, j) = post(&o, &format!("/api/personer/{p}/invitasjon"), json!({})).await;
    assert_eq!(s, 200, "{j:?}");
    assert_eq!(j["status"], "feilet");
    assert_eq!(invitasjoner_i_tabellen(&o, p).await.len(), 1);
}

#[tokio::test]
async fn invitasjon_uten_kobling_er_400_og_gir_ingen_rad() {
    let o = oppsett_med(Some(TJENESTE_TOKEN), None).await;
    assert_eq!(get(&o, "/api/meg").await.1["nokkel_koblet"], false);
    let p = person(&o, "40000010", &["admin"]).await;
    let (s, j) = post(&o, &format!("/api/personer/{p}/invitasjon"), json!({})).await;
    assert_eq!(s, 400);
    assert_eq!(j["feil"], "Nøkkeltjenesten er ikke koblet til");
    assert!(invitasjoner_i_tabellen(&o, p).await.is_empty());
}

#[tokio::test]
async fn invitasjon_avvises_for_inaktiv_uten_mobil_og_uten_adgang() {
    let url = start_liksom().await;
    let o = oppsett_med(Some(TJENESTE_TOKEN), nokkel(&url)).await;

    let uten_adgang = person(&o, "40000010", &["ansatt"]).await;
    let (s, _) = post(&o, &format!("/api/personer/{uten_adgang}/invitasjon"), json!({})).await;
    assert_eq!(s, 400);

    let uten_mobil = post(
        &o,
        "/api/personer",
        json!({"navn": "Uten Mobil", "epost": "uten@example.com", "privatperson": true, "roller": ["admin"]}),
    )
    .await
    .1["id"]
        .as_i64()
        .unwrap();
    let (s, _) = post(&o, &format!("/api/personer/{uten_mobil}/invitasjon"), json!({})).await;
    assert_eq!(s, 400);

    let inaktiv = person(&o, "40000011", &["admin"]).await;
    assert_eq!(put(&o, &format!("/api/personer/{inaktiv}"), json!({"aktiv": false})).await.0, 200);
    let (s, _) = post(&o, &format!("/api/personer/{inaktiv}/invitasjon"), json!({})).await;
    assert_eq!(s, 400);

    let (s, _) = post(&o, "/api/personer/999999/invitasjon", json!({})).await;
    assert_eq!(s, 404);
    // Ingenting ble sendt, og ingen rad lagret.
    assert!(mottatt(&url).await.iter().all(|k| k["sti"] != "/api/kontakter/invitasjon"));
    let antall: i64 = sqlx::query_scalar("select count(*) from invitasjon")
        .fetch_one(&o.pool)
        .await
        .unwrap();
    assert_eq!(antall, 0);
}

// --- endret --------------------------------------------------------------------

async fn endret_for(url: &str, p: i64) -> usize {
    mottatt(url)
        .await
        .iter()
        .filter(|k| k["sti"] == "/api/kontakter/endret" && k["person_id"] == p)
        .count()
}

async fn vent_pa(url: &str, p: i64, antall: usize) {
    for _ in 0..50 {
        if endret_for(url, p).await >= antall {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("endret kom ikke ({antall} ventet)");
}

#[tokio::test]
async fn endret_sendes_ved_rolle_adgang_mobil_og_aktiv_men_ikke_ved_navn() {
    let url = start_liksom().await;
    let o = oppsett_med(Some(TJENESTE_TOKEN), nokkel(&url)).await;
    let p = person(&o, "40000010", &["ansatt"]).await;
    let sti = format!("/api/personer/{p}");

    // Navn: ingen melding.
    assert_eq!(put(&o, &sti, json!({"navn": "Nytt Navn"})).await.0, 200);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(endret_for(&url, p).await, 0);

    assert_eq!(put(&o, &sti, json!({"roller": ["ansatt", "leietager"]})).await.0, 200);
    vent_pa(&url, p, 1).await;
    assert_eq!(put(&o, &sti, json!({"mobil": "40000019"})).await.0, 200);
    vent_pa(&url, p, 2).await;
    gi_adgang(&o, p, "1t").await;
    vent_pa(&url, p, 3).await;
    assert_eq!(put(&o, &sti, json!({"aktiv": false})).await.0, 200);
    vent_pa(&url, p, 4).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(endret_for(&url, p).await, 4);
}

/// Samler logglinjene i minnet.
#[derive(Clone, Default)]
struct Samler(Arc<Mutex<Vec<u8>>>);
impl Write for Samler {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn endret_nar_nokkel_er_nede_lagrer_likevel_og_loggen_har_bare_id() {
    let samler = Samler::default();
    let w = samler.clone();
    let abonnent = tracing_subscriber::fmt().with_writer(move || w.clone()).with_ansi(false).finish();
    let _vakt = tracing::subscriber::set_default(abonnent);

    let url = start_liksom().await;
    let o = oppsett_med(Some(TJENESTE_TOKEN), nokkel(&url)).await;
    let p = person(&o, "40000010", &["ansatt"]).await;
    sett_modus(&url, "nede").await;
    let (s, j) = put(&o, &format!("/api/personer/{p}"), json!({"mobil": "40000018"})).await;
    assert_eq!(s, 200, "{j:?}");
    assert_eq!(j["mobil"], "+4740000018");
    assert_eq!(get(&o, &format!("/api/personer/{p}")).await.1["mobil"], "+4740000018");

    let mut logg = String::new();
    for _ in 0..50 {
        logg = String::from_utf8_lossy(&samler.0.lock().unwrap()).to_string();
        if logg.contains("Nøkkel svarte ikke") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let linje = logg.lines().find(|l| l.contains("Nøkkel svarte ikke")).expect("logglinje");
    assert!(linje.contains(&format!("person {p}")), "{linje}");
    for forbudt in ["40000018", "40000010", "P 40000010", "Prøve Admin"] {
        assert!(!logg.contains(forbudt), "loggen har {forbudt}");
    }
}

#[tokio::test]
async fn uten_nokkel_sendes_ingenting_og_endringen_lagres() {
    let url = start_liksom().await;
    let o = oppsett_med(Some(TJENESTE_TOKEN), None).await;
    let p = person(&o, "40000010", &["ansatt"]).await;
    assert_eq!(put(&o, &format!("/api/personer/{p}"), json!({"roller": ["gjest"]})).await.0, 200);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(mottatt(&url).await.is_empty());
}
