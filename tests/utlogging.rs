mod felles;

use axum::body::Body;
use axum::http::Request;
use felles::*;
use serde_json::{json, Value};

const TOKEN: &str = "prove-tjenestetoken-0123456789";

async fn med_token(o: &O, sti: &str, token: &str) -> (u16, Value) {
    let s = kall(&o.ruter, Request::builder().uri(sti).header("authorization", format!("Bearer {token}"))
        .body(Body::empty()).unwrap()).await;
    (s.status, serde_json::from_slice(&s.kropp).unwrap_or(Value::Null))
}

#[tokio::test]
async fn logg_ut_alle_enheter_avslutter_alle_øktene_til_personen() {
    let o = oppsett().await;
    let annen_enhet = o.som(o.admin_id).await;
    let f = o.firma("Leietager AS", None).await;
    let p = o.person("Kari", "40000010", f).await;
    o.gi(p, f, "firma-admin", "uten").await;
    let kari = o.som(p).await;

    let r = o.post("/api/utlogging/alle", json!({})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["okter"], 2);
    assert_eq!(o.get("/api/personer").await.0, 401);
    assert_eq!(annen_enhet.get("/api/personer").await.0, 401);
    // Andre personer er fortsatt logget inn.
    assert_eq!(kari.get("/api/meg").await.1["innlogget"], true);

    let logg: i64 = sqlx::query_scalar("select count(*) from hendelse where hva = 'utlogging.overalt'")
        .fetch_one(&o.pool)
        .await
        .unwrap();
    assert_eq!(logg, 1);
}

#[tokio::test]
async fn super_admin_logger_ut_en_annen_overalt_men_ikke_firma_admin() {
    let o = oppsett().await;
    let f = o.firma("Leietager AS", None).await;
    let p = o.person("Kari", "40000010", f).await;
    o.gi(p, f, "firma-admin", "uten").await;
    let kari = o.som(p).await;
    let q = o.person("Ola", "40000011", f).await;
    o.gi(q, f, "gjest", "1t").await;
    let ola = o.som(q).await;

    assert_eq!(kari.post(&format!("/api/personer/{q}/logg-ut"), json!({})).await.0, 403);
    assert_eq!(ola.get("/api/meg").await.1["innlogget"], true);

    let r = o.post(&format!("/api/personer/{q}/logg-ut"), json!({})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(ola.get("/api/meg").await.1["innlogget"], false);
    assert_eq!(o.post("/api/personer/999999/logg-ut", json!({})).await.0, 404);
    // Super admin er fortsatt logget inn.
    assert_eq!(o.get("/api/personer").await.0, 200);
}

#[tokio::test]
async fn innstillingen_for_sjekk_settes_av_super_admin_og_leses_av_drengir() {
    let o = oppsett_med(|t| t.tjeneste_token_hash = Some(tjeneste::tjeneste_api::token_hash(TOKEN))).await;
    assert_eq!(o.get("/api/innstillinger").await.1["sjekk_minutter"], 5);
    assert_eq!(med_token(&o, "/api/tjeneste/innstillinger", TOKEN).await.1["sjekk_sekunder"], 300);
    assert_eq!(med_token(&o, "/api/tjeneste/innstillinger", "feil").await.0, 401);

    assert_eq!(o.put("/api/innstillinger", json!({"sjekk_minutter": 0})).await.0, 400);
    assert_eq!(o.put("/api/innstillinger", json!({"sjekk_minutter": 61})).await.0, 400);
    let r = o.put("/api/innstillinger", json!({"sjekk_minutter": 2})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["sjekk_minutter"], 2);
    assert_eq!(med_token(&o, "/api/tjeneste/innstillinger", TOKEN).await.1["sjekk_sekunder"], 120);

    let f = o.firma("Leietager AS", None).await;
    let p = o.person("Kari", "40000010", f).await;
    o.gi(p, f, "firma-admin", "uten").await;
    let kari = o.som(p).await;
    assert_eq!(kari.get("/api/innstillinger").await.0, 403);
    assert_eq!(kari.put("/api/innstillinger", json!({"sjekk_minutter": 30})).await.0, 403);
}

#[tokio::test]
async fn oidc_oppsettet_viser_hvor_ofte_drengir_skal_spørre() {
    let o = oppsett_med(|t| t.utsteder = Some("https://kontakter.kode15.app".into())).await;
    let s = kall(&o.ruter, Request::builder().uri("/.well-known/openid-configuration").body(Body::empty()).unwrap()).await;
    let v: Value = serde_json::from_slice(&s.kropp).unwrap();
    assert_eq!(v["kode15_sjekk_sekunder"], 300);
}
