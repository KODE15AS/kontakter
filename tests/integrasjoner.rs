mod felles;

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use axum::Router;
use felles::*;
use serde_json::{json, Value};
use tjeneste::liksom_nokkel;
use tjeneste::nokkel::{self, Nokkel};

const TJENESTE_TOKEN: &str = "prove-tjeneste-token";
const NOKKEL_TOKEN: &str = "prove-nokkel-token";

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
    reqwest::get(format!("{url}/liksom/mottatt")).await.unwrap().json::<Vec<Value>>().await.unwrap()
}

async fn med(tjeneste_token: Option<&str>, nokkel: Option<Nokkel>) -> O {
    let hash = tjeneste_token.map(tjeneste::tjeneste_api::token_hash);
    oppsett_med(move |t| {
        t.tjeneste_token_hash = hash;
        t.nokkel = nokkel;
    })
    .await
}

fn koble(url: &str) -> Option<Nokkel> {
    Some(Nokkel::ny(url, NOKKEL_TOKEN))
}

/// Kall mot `api/tjeneste/…` uten sesjon, med den gitte Authorization-headeren.
async fn tjeneste(o: &O, metode: &str, sti: &str, auth: Option<&str>, kropp: Option<Value>) -> (u16, Value) {
    let mut b = Request::builder().method(metode).uri(sti);
    if let Some(a) = auth {
        b = b.header("authorization", a);
    }
    let body = match kropp {
        Some(k) => {
            b = b.header("content-type", "application/json");
            Body::from(k.to_string())
        }
        None => Body::empty(),
    };
    let s = kall(&o.ruter, b.body(body).unwrap()).await;
    (s.status, serde_json::from_slice(&s.kropp).unwrap_or(Value::Null))
}
async fn ok_get(o: &O, sti: &str) -> (u16, Value) {
    tjeneste(o, "GET", sti, Some(&format!("Bearer {TJENESTE_TOKEN}")), None).await
}

/// Nøkkel melder inn porten, og super admin lager rollen «Gjest med port».
async fn med_port(o: &O) -> i64 {
    let r = tjeneste(o, "PUT", "/api/tjeneste/rettigheter/nokkel", Some(&format!("Bearer {TJENESTE_TOKEN}")),
        Some(json!([{"slug": "port", "navn": "Porten"}, {"slug": "kontor-3", "navn": "Kontor 3"}]))).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    let r = o.post("/api/roller", json!({"navn": "Gjest med port", "krever_sluttid": true, "rettigheter": ["nokkel:port"]})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    r.1["id"].as_i64().unwrap()
}

// --- Tjeneste-API --------------------------------------------------------------

#[tokio::test]
async fn uten_token_i_konfigurasjonen_er_api_et_stengt_og_feil_token_er_401() {
    let o = med(None, None).await;
    let (s, j) = ok_get(&o, "/api/tjeneste/personer/1").await;
    assert_eq!(s, 503);
    assert_eq!(j["feil"], "API-et er stengt");

    let o = med(Some(TJENESTE_TOKEN), None).await;
    for auth in [None, Some("Bearer feil"), Some(TJENESTE_TOKEN)] {
        let (s, _) = tjeneste(&o, "GET", "/api/tjeneste/sjekk?person=1&rettighet=x:y", auth, None).await;
        assert_eq!(s, 401, "{auth:?}");
    }
    assert_eq!(ok_get(&o, "/api/tjeneste/finnes-ikke").await.0, 404);
    assert_eq!(tjeneste(&o, "GET", "/api/tjeneste/finnes-ikke", None, None).await.0, 401);
}

#[tokio::test]
async fn drengr_melder_inn_rettigheter_og_det_som_faller_bort_blir_inaktivt() {
    let o = med(Some(TJENESTE_TOKEN), None).await;
    med_port(&o).await;
    let auth = format!("Bearer {TJENESTE_TOKEN}");
    let r = tjeneste(&o, "PUT", "/api/tjeneste/rettigheter/nokkel", Some(&auth),
        Some(json!({"rettigheter": [{"slug": "port", "navn": "Hovedporten"}]}))).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["rettigheter"], json!([
        {"slug": "nokkel:kontor-3", "navn": "Kontor 3", "aktiv": false},
        {"slug": "nokkel:port", "navn": "Hovedporten", "aktiv": true},
    ]));
    let r = tjeneste(&o, "PUT", "/api/tjeneste/rettigheter/kontakter", Some(&auth), Some(json!([]))).await;
    assert_eq!(r.0, 400);
    let r = tjeneste(&o, "PUT", "/api/tjeneste/rettigheter/nokkel", Some(&auth), Some(json!([{"slug": "Port", "navn": "X"}]))).await;
    assert_eq!(r.0, 400);
}

#[tokio::test]
async fn sjekk_svarer_om_personen_har_rettigheten_nå_og_til_når() {
    let o = med(Some(TJENESTE_TOKEN), None).await;
    let port = med_port(&o).await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    let sti = format!("/api/tjeneste/sjekk?person={p}&rettighet=nokkel:port");

    assert_eq!(ok_get(&o, &sti).await.1, json!({"tillatt": false, "gyldig_til": null}));
    let r = o.post("/api/tildelinger", json!({"person_id": p, "firma_id": f, "rolle_id": port, "valg": "1t"})).await;
    let id = r.1["tildeling"]["id"].as_i64().unwrap();
    let svar = ok_get(&o, &sti).await.1;
    assert_eq!(svar["tillatt"], true);
    assert!(svar["gyldig_til"].as_str().unwrap().ends_with('Z'));

    // Avsluttet er borte med en gang.
    o.post(&format!("/api/tildelinger/{id}/avslutt"), json!({})).await;
    assert_eq!(ok_get(&o, &sti).await.1["tillatt"], false);

    // En rettighet Nøkkel ikke melder lenger, gjelder ikke.
    o.post(&format!("/api/tildelinger/{id}/endre"), json!({"valg": "4t"})).await;
    assert_eq!(ok_get(&o, &sti).await.1["tillatt"], true);
    tjeneste(&o, "PUT", "/api/tjeneste/rettigheter/nokkel", Some(&format!("Bearer {TJENESTE_TOKEN}")), Some(json!([]))).await;
    assert_eq!(ok_get(&o, &sti).await.1["tillatt"], false);

    assert_eq!(ok_get(&o, "/api/tjeneste/sjekk?person=999999&rettighet=nokkel:port").await.0, 404);
    assert_eq!(ok_get(&o, "/api/tjeneste/sjekk?person=x&rettighet=nokkel:port").await.0, 400);
}

#[tokio::test]
async fn rettigheter_per_drengr_og_personen_har_formen_fra_spesifikasjonen() {
    let o = med(Some(TJENESTE_TOKEN), None).await;
    let port = med_port(&o).await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    let q = o.person("Q", "40000011", f).await;
    o.post("/api/tildelinger", json!({"person_id": p, "firma_id": f, "rolle_id": port, "valg": "1t"})).await;
    o.gi(q, f, "gjest", "1t").await;

    let r = ok_get(&o, "/api/tjeneste/rettigheter/nokkel").await;
    assert_eq!(r.0, 200);
    let personer = r.1["personer"].as_array().unwrap();
    assert_eq!(personer.len(), 1, "bare P har en rettighet hos Nøkkel");
    assert_eq!(personer[0]["mobil"], "+4740000010");
    assert_eq!(personer[0]["rettigheter"][0]["rettighet"], "nokkel:port");

    let r = ok_get(&o, &format!("/api/tjeneste/personer/{q}")).await;
    assert_eq!(r.1["person"]["firmaer"][0]["navn"], "A");
    assert_eq!(r.1["person"]["firmaer"][0]["roller"][0]["slug"], "gjest");
    assert_eq!(ok_get(&o, "/api/tjeneste/personer/999999").await.0, 404);
    assert_eq!(ok_get(&o, "/api/tjeneste/personer/x").await.0, 400);
}

// --- Invitasjon ----------------------------------------------------------------

async fn invitasjoner(o: &O, p: i64) -> Vec<(String, String)> {
    sqlx::query_as("select status, kanal from invitasjon where person_id = $1 order by id")
        .bind(p).fetch_all(&o.pool).await.unwrap()
}

#[tokio::test]
async fn invitasjon_med_kanal_sendes_og_lagres() {
    let url = start_liksom().await;
    let o = med(Some(TJENESTE_TOKEN), koble(&url)).await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    o.put(&format!("/api/personer/{p}"), json!({"epost": "p@x.no"})).await;
    o.gi(p, f, "gjest", "1t").await;

    let r = o.post(&format!("/api/personer/{p}/invitasjon"), json!({"kanal": "begge"})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["status"], "sendt");
    let m = mottatt(&url).await;
    let inv = m.iter().find(|k| k["sti"] == "/api/kontakter/invitasjon").unwrap();
    assert_eq!(inv["person_id"], p);

    sett_modus(&url, "feil").await;
    let r = o.post(&format!("/api/personer/{p}/invitasjon"), json!({"kanal": "sms"})).await;
    assert_eq!(r.1["status"], "feilet");
    assert_eq!(r.1["melding"], liksom_nokkel::FEILMELDING);
    assert_eq!(invitasjoner(&o, p).await, vec![("sendt".into(), "begge".into()), ("feilet".into(), "sms".into())]);
    let kort = o.get(&format!("/api/personer/{p}")).await.1;
    assert_eq!(kort["invitasjoner"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn invitasjon_avvises_uten_kobling_uten_rolle_og_uten_kontaktinfo_for_kanalen() {
    let o = med(Some(TJENESTE_TOKEN), None).await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    feil(&o.post(&format!("/api/personer/{p}/invitasjon"), json!({})).await, 400, "Nøkkeltjenesten er ikke koblet til");

    let url = start_liksom().await;
    let o = med(Some(TJENESTE_TOKEN), koble(&url)).await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    feil(&o.post(&format!("/api/personer/{p}/invitasjon"), json!({})).await, 400, "Personen har ingen rolle som gir adgang nå");
    o.gi(p, f, "gjest", "1t").await;
    feil(&o.post(&format!("/api/personer/{p}/invitasjon"), json!({"kanal": "epost"})).await, 400, "Personen har ikke e-postadresse");
    feil(&o.post(&format!("/api/personer/{p}/invitasjon"), json!({"kanal": "brev"})).await, 400, "Kanalen må være SMS, e-post eller begge");
    o.put(&format!("/api/personer/{p}"), json!({"aktiv": false})).await;
    feil(&o.post(&format!("/api/personer/{p}/invitasjon"), json!({})).await, 400, "Personen er deaktivert");
    assert_eq!(o.post("/api/personer/999999/invitasjon", json!({})).await.0, 404);
    assert!(invitasjoner(&o, p).await.is_empty());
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
    let o = med(Some(TJENESTE_TOKEN), Some(n)).await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    o.gi(p, f, "gjest", "1t").await;
    let r = o.post(&format!("/api/personer/{p}/invitasjon"), json!({})).await;
    assert_eq!(r.1["status"], "feilet");
    assert_eq!(r.1["melding"], "Nøkkel svarte ikke innen fristen");
}

// --- endret og køen ------------------------------------------------------------

fn endret_for(m: &[Value], p: i64) -> usize {
    m.iter().filter(|k| k["sti"] == "/api/kontakter/endret" && k["person_id"] == p).count()
}

#[tokio::test]
async fn endret_går_i_kø_ved_rolle_mobil_og_aktiv_men_ikke_ved_navn() {
    let url = start_liksom().await;
    let o = med(Some(TJENESTE_TOKEN), koble(&url)).await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    let sti = format!("/api/personer/{p}");

    o.put(&sti, json!({"navn": "Nytt Navn"})).await;
    nokkel::runde(&o.tilstand).await.unwrap();
    assert_eq!(endret_for(&mottatt(&url).await, p), 0);

    o.gi(p, f, "gjest", "1t").await;
    assert_eq!(nokkel::runde(&o.tilstand).await.unwrap(), 1);
    o.put(&sti, json!({"mobil": "40000019"})).await;
    // To endringer før neste runde gir én melding.
    o.put(&sti, json!({"epost": "p@x.no"})).await;
    assert_eq!(nokkel::runde(&o.tilstand).await.unwrap(), 1);
    o.put(&sti, json!({"aktiv": false})).await;
    nokkel::runde(&o.tilstand).await.unwrap();
    assert_eq!(endret_for(&mottatt(&url).await, p), 3);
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
async fn endret_når_nøkkel_er_nede_prøves_på_nytt_og_varsler_den_som_ga_rollen() {
    let samler = Samler::default();
    let w = samler.clone();
    let abonnent = tracing_subscriber::fmt().with_writer(move || w.clone()).with_ansi(false).finish();
    let _vakt = tracing::subscriber::set_default(abonnent);

    let url = start_liksom().await;
    let n = koble(&url);
    let o = oppsett_med(move |t| {
        t.nokkel = n;
        t.varsel_etter = Duration::from_secs(0);
    })
    .await;
    let f = o.firma("A", None).await;
    let p = o.person("Hemmelig Gjest", "40000010", f).await;
    sett_modus(&url, "nede").await;
    o.gi(p, f, "gjest", "1t").await;

    assert_eq!(nokkel::runde(&o.tilstand).await.unwrap(), 0);
    let (forsok, levert): (i32, bool) =
        sqlx::query_as("select forsok, levert is not null from utgaende where person_id = $1")
            .bind(p).fetch_one(&o.pool).await.unwrap();
    assert_eq!((forsok, levert), (1, false));

    // Varsel i Varsler og én SMS til den som ga rollen.
    let varsler = o.get("/api/varsler").await.1;
    assert_eq!(varsler[0]["type"], "nokkel-endret");
    assert_eq!(varsler[0]["person_id"], p);
    let sms = o.tilstand.sms.fanget();
    assert_eq!(sms.len(), 1);
    assert_eq!(sms[0].0, "+4740000001");
    nokkel::runde(&o.tilstand).await.unwrap();
    assert_eq!(o.tilstand.sms.fanget().len(), 1, "bare én SMS");

    // Nøkkel er oppe igjen: meldingen leveres ved neste forsøk.
    sett_modus(&url, "ok").await;
    sqlx::query("update utgaende set neste = now()").execute(&o.pool).await.unwrap();
    assert_eq!(nokkel::runde(&o.tilstand).await.unwrap(), 1);

    let logg = String::from_utf8_lossy(&samler.0.lock().unwrap()).to_string();
    let linje = logg.lines().find(|l| l.contains("Nøkkel svarte ikke")).expect("logglinje");
    assert!(linje.contains(&format!("person {p}")), "{linje}");
    for forbudt in ["40000010", "Hemmelig", "Prøve Admin"] {
        assert!(!logg.contains(forbudt), "loggen har {forbudt}");
    }
}

#[tokio::test]
async fn uten_nøkkel_legges_ingenting_i_køen() {
    let o = med(Some(TJENESTE_TOKEN), None).await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    o.gi(p, f, "gjest", "1t").await;
    let antall: i64 = sqlx::query_scalar("select count(*) from utgaende").fetch_one(&o.pool).await.unwrap();
    assert_eq!(antall, 0);
}
