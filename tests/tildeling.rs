mod felles;

use chrono::{DateTime, Duration, TimeZone, Utc};
use chrono_tz::Europe::Oslo;
use felles::*;
use serde_json::json;
use tjeneste::tildeling::beregn;

fn tid(v: &serde_json::Value) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(v.as_str().unwrap()).unwrap().with_timezone(&Utc)
}

#[test]
fn hurtigvalgene_regnes_riktig() {
    let na = Utc.with_ymd_and_hms(2026, 1, 31, 10, 0, 0).unwrap();
    assert_eq!(beregn("1t", na, None).unwrap(), Some(na + Duration::hours(1)));
    assert_eq!(beregn("4t", na, None).unwrap(), Some(na + Duration::hours(4)));
    assert_eq!(beregn("uke", na, None).unwrap(), Some(na + Duration::days(7)));
    assert_eq!(beregn("uten", na, None).unwrap(), None);
    // Ut dagen: 23.59 norsk tid.
    let dag = beregn("dag", na, None).unwrap().unwrap().with_timezone(&Oslo);
    assert_eq!(dag.format("%d %H:%M").to_string(), "31 23:59");
    // 31. januar + 1 måned = 28. februar.
    let mnd = beregn("mnd", na, None).unwrap().unwrap().with_timezone(&Oslo);
    assert_eq!(mnd.format("%m-%d").to_string(), "02-28");
    // Etter 23.59 gjelder neste dag.
    let sent = Oslo.with_ymd_and_hms(2026, 3, 3, 23, 59, 30).unwrap().with_timezone(&Utc);
    let neste = beregn("dag", sent, None).unwrap().unwrap().with_timezone(&Oslo);
    assert_eq!(neste.format("%d %H:%M").to_string(), "04 23:59");
    assert!(beregn("tid", na, Some(na - Duration::minutes(1))).is_err());
    assert!(beregn("noe", na, None).is_err());
}

#[tokio::test]
async fn gi_rolle_med_sluttid_og_samme_rolle_igjen_gir_ny_sluttid() {
    let o = oppsett().await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    let rolle = o.rolle("gjest").await;
    let r = o.post("/api/tildelinger", json!({"person_id": p, "firma_id": f, "rolle_id": rolle, "valg": "1t"})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["ny"], true);
    assert_eq!(r.1["tildeling"]["rolle_navn"], "Gjest");
    let forste = r.1["tildeling"]["id"].clone();

    let r = o.post("/api/tildelinger", json!({"person_id": p, "firma_id": f, "rolle_id": rolle, "valg": "uke"})).await;
    assert_eq!(r.1["ny"], false);
    assert_eq!(r.1["tildeling"]["id"], forste);
    assert!(r.1["forrige_gyldig_til"].is_string());
    assert!(tid(&r.1["tildeling"]["gyldig_til"]) > Utc::now() + Duration::days(6));
}

#[tokio::test]
async fn gjest_og_leverandør_må_ha_sluttid_og_personen_må_høre_til_firmaet() {
    let o = oppsett().await;
    let f = o.firma("A", None).await;
    let g = o.firma("B", None).await;
    let p = o.person("P", "40000010", f).await;
    for rolle in ["gjest", "leverandor"] {
        let id = o.rolle(rolle).await;
        feil(&o.post("/api/tildelinger", json!({"person_id": p, "firma_id": f, "rolle_id": id, "valg": "uten"})).await,
            400, "Denne rollen må ha en sluttid");
    }
    let ansatt = o.rolle("ansatt").await;
    feil(&o.post("/api/tildelinger", json!({"person_id": p, "firma_id": g, "rolle_id": ansatt, "valg": "uten"})).await,
        400, "Personen hører ikke til firmaet");
    feil(&o.post("/api/tildelinger", json!({"person_id": p, "firma_id": f, "rolle_id": 9999, "valg": "uten"})).await,
        400, "Rollen finnes ikke");
}

/// «Endre» kan gi en tidligere eller senere sluttid; den regnes ikke fra
/// sluttiden som var.
#[tokio::test]
async fn endre_setter_tidligere_eller_senere_sluttid_og_kan_vekke_en_utløpt() {
    let o = oppsett().await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    let t = o.gi(p, f, "gjest", "uke").await;
    let id = t["id"].as_i64().unwrap();

    let r = o.post(&format!("/api/tildelinger/{id}/endre"), json!({"valg": "1t"})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert!(tid(&r.1["tildeling"]["gyldig_til"]) < Utc::now() + Duration::hours(2));
    assert!(tid(&r.1["forrige_gyldig_til"]) > Utc::now() + Duration::days(6));

    let r = o.post(&format!("/api/tildelinger/{id}/avslutt"), json!({})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["tildeling"]["lopende"], false);
    feil(&o.post(&format!("/api/tildelinger/{id}/avslutt"), json!({})).await, 400, "Rollen er alt utløpt");

    let r = o.post(&format!("/api/tildelinger/{id}/endre"), json!({"valg": "4t"})).await;
    assert_eq!(r.1["tildeling"]["lopende"], true);
    feil(&o.post(&format!("/api/tildelinger/{id}/endre"), json!({"valg": "uten"})).await, 400,
        "Denne rollen må ha en sluttid");
}

#[tokio::test]
async fn angre_sletter_en_ny_tildeling_de_første_to_minuttene() {
    let o = oppsett().await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    let t = o.gi(p, f, "gjest", "1t").await;
    let id = t["id"].as_i64().unwrap();
    let r = o.post(&format!("/api/tildelinger/{id}/angre"), json!({})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    let igjen: i64 = sqlx::query_scalar("select count(*) from tildeling where id = $1")
        .bind(id).fetch_one(&o.pool).await.unwrap();
    assert_eq!(igjen, 0);

    let t = o.gi(p, f, "gjest", "1t").await;
    let id = t["id"].as_i64().unwrap();
    sqlx::query("update tildeling set gitt = now() - interval '3 minutes' where id = $1")
        .bind(id).execute(&o.pool).await.unwrap();
    feil(&o.post(&format!("/api/tildelinger/{id}/angre"), json!({})).await, 400,
        "Tildelingen kan ikke angres lenger. Avslutt den i stedet.");
}

#[tokio::test]
async fn gi_adgang_til_ny_person_i_ett_kall() {
    let o = oppsett().await;
    let f = o.firma("A", None).await;
    let gjest = o.rolle("gjest").await;
    let r = o.post("/api/personer", json!({"navn": "Gjest", "mobil": "40000040", "firma_id": f,
        "rolle_id": gjest, "valg": "dag"})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["gitt"]["tildeling"]["rolle_navn"], "Gjest");
    assert_eq!(r.1["roller"], json!(["Gjest"]));

    // Feil i tildelingen ruller tilbake personen også.
    let r = o.post("/api/personer", json!({"navn": "Gjest 2", "mobil": "40000041", "firma_id": f,
        "rolle_id": gjest, "valg": "uten"})).await;
    feil(&r, 400, "Denne rollen må ha en sluttid");
    let finnes: bool = sqlx::query_scalar("select exists (select 1 from person where mobil = '+4740000041')")
        .fetch_one(&o.pool).await.unwrap();
    assert!(!finnes);
}

#[tokio::test]
async fn hendelser_har_bare_id_er() {
    let o = oppsett().await;
    let f = o.firma("Hemmelig AS", None).await;
    let p = o.person("Hemmelig", "40000010", f).await;
    o.gi(p, f, "gjest", "1t").await;
    let logg = o.get("/api/logg").await.1;
    assert_eq!(logg[0]["hva"], "tildeling.gitt");
    assert_eq!(logg[0]["firma_id"], f);
    assert!(!logg.to_string().contains("Hemmelig"));
}
