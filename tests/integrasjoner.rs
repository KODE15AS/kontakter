mod felles;

use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use axum::Router;
use felles::*;
use serde_json::{json, Value};
use tjeneste::liksom_nokkel;
use tjeneste::nokkel::Nokkel;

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

/// Super admin lager rettighetene for Nøkkel og rollen «Gjest med port».
async fn med_port(o: &O) -> i64 {
    for (slug, navn) in [("port", "Porten"), ("kontor-3", "Kontor 3")] {
        let r = o.post("/api/rettigheter", json!({"drengr": "nokkel", "slug": slug, "navn": navn})).await;
        assert_eq!(r.0, 200, "{:?}", r.1);
    }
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
async fn rettighetskatalogen_forvaltes_i_kontakter_og_drengene_kan_ikke_melde_inn() {
    let o = med(Some(TJENESTE_TOKEN), None).await;
    med_port(&o).await;
    let auth = format!("Bearer {TJENESTE_TOKEN}");
    let r = tjeneste(&o, "PUT", "/api/tjeneste/rettigheter/nokkel", Some(&auth),
        Some(json!([{"slug": "port", "navn": "Hovedporten"}]))).await;
    assert_eq!(r.0, 405, "Drengene melder ikke inn rettigheter lenger");

    let r = o.put("/api/rettigheter/nokkel:kontor-3", json!({"aktiv": false, "navn": "Kontor tre"})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["aktiv"], false);
    let r = ok_get(&o, "/api/tjeneste/rettigheter/nokkel").await;
    assert_eq!(r.1, json!({"rettigheter": [
        {"slug": "nokkel:kontor-3", "navn": "Kontor tre", "aktiv": false},
        {"slug": "nokkel:port", "navn": "Porten", "aktiv": true},
    ]}));

    feil(&o.post("/api/rettigheter", json!({"drengr": "nokkel", "slug": "port", "navn": "X"})).await, 400,
        "Rettigheten nokkel:port finnes alt");
    // Typen skrives av super admin. Den utledes ikke av navnet.
    feil(&o.post("/api/rettigheter", json!({"drengr": "nokkel", "navn": "Ny dør"})).await, 400, "Typen mangler");
    feil(&o.post("/api/rettigheter", json!({"drengr": "nokkel", "slug": "Ny dør", "navn": "X"})).await, 400,
        "Typen kan bare ha små bokstaver, tall og bindestrek");
    feil(&o.post("/api/rettigheter", json!({"slug": "x", "navn": "X"})).await, 400, "Drengr mangler");
    feil(&o.post("/api/rettigheter", json!({"drengr": "kontakter", "slug": "x", "navn": "X"})).await, 400,
        "Rettighetene til Kontakter er faste");
    feil(&o.post("/api/rettigheter", json!({"drengr": "Nøkkel", "slug": "x", "navn": "X"})).await, 400,
        "Drengr kan bare ha små bokstaver, tall og bindestrek");
    feil(&o.put("/api/rettigheter/kontakter:alt", json!({"aktiv": false})).await, 400,
        "Rettighetene til Kontakter er faste");
    assert_eq!(o.put("/api/rettigheter/nokkel:finnes-ikke", json!({"aktiv": false})).await.0, 404);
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

    // En rettighet super admin har slått av, gjelder ikke.
    o.post(&format!("/api/tildelinger/{id}/endre"), json!({"valg": "4t"})).await;
    assert_eq!(ok_get(&o, &sti).await.1["tillatt"], true);
    o.put("/api/rettigheter/nokkel:port", json!({"aktiv": false})).await;
    assert_eq!(ok_get(&o, &sti).await.1["tillatt"], false);

    assert_eq!(ok_get(&o, "/api/tjeneste/sjekk?person=999999&rettighet=nokkel:port").await.0, 404);
    assert_eq!(ok_get(&o, "/api/tjeneste/sjekk?person=x&rettighet=nokkel:port").await.0, 400);
}

#[tokio::test]
async fn katalogen_og_personen_har_formen_fra_spesifikasjonen() {
    let o = med(Some(TJENESTE_TOKEN), None).await;
    let port = med_port(&o).await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    let q = o.person("Q", "40000011", f).await;
    o.post("/api/tildelinger", json!({"person_id": p, "firma_id": f, "rolle_id": port, "valg": "1t"})).await;
    o.gi(q, f, "gjest", "1t").await;

    let r = ok_get(&o, "/api/tjeneste/rettigheter/nokkel").await;
    assert_eq!(r.0, 200);
    assert!(r.1.get("personer").is_none(), "katalogen har ingen personer: {:?}", r.1);

    let r = ok_get(&o, &format!("/api/tjeneste/personer/{p}")).await;
    assert_eq!(r.1["person"]["mobil"], "+4740000010");
    assert_eq!(r.1["person"]["rettigheter"][0]["rettighet"], "nokkel:port");
    assert!(r.1["hentet"].as_str().unwrap().ends_with('Z'));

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

// --- Ingenting skyves ut ----------------------------------------------------------

#[tokio::test]
async fn endringer_sendes_ikke_til_nøkkel() {
    let url = start_liksom().await;
    let o = med(Some(TJENESTE_TOKEN), koble(&url)).await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    let t = o.gi(p, f, "gjest", "1t").await;
    o.put(&format!("/api/personer/{p}"), json!({"mobil": "40000019"})).await;
    o.post(&format!("/api/tildelinger/{}/avslutt", t["id"]), json!({})).await;
    o.put(&format!("/api/personer/{p}"), json!({"aktiv": false})).await;
    assert!(mottatt(&url).await.is_empty(), "Kontakter skal ikke sende tilgang til Nøkkel");
}
