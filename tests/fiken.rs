//! Synken med Fiken mot liksom-Regnskapssjefen.

mod felles;

use felles::*;
use serde_json::{json, Value};
use tjeneste::fiken::{self, Regnskapssjef};
use tjeneste::liksom_regnskapssjef::{self, Liksom};

const TOKEN: &str = "prove-regnskapssjef-token";

async fn med_fiken(kontakter: Vec<fiken::Kontakt>) -> (O, Liksom) {
    let liksom = Liksom::ny(TOKEN, kontakter);
    let url = start(liksom_regnskapssjef::app(liksom.clone())).await;
    let o = oppsett_med(move |t| t.fiken = Some(Regnskapssjef::ny(&url, TOKEN))).await;
    (o, liksom)
}

async fn varsler(o: &O) -> Vec<Value> {
    o.get("/api/varsler").await.1.as_array().unwrap().clone()
}

#[tokio::test]
async fn kontakter_fra_fiken_blir_firmaer_og_personer_og_andre_runde_endrer_ingenting() {
    let (o, _) = med_fiken(liksom_regnskapssjef::eksempel()).await;
    let r = fiken::synk(&o.tilstand).await.unwrap();
    assert_eq!((r.kontakter, r.firmaer_laget, r.personer_laget), (2, 2, 2));

    let firmaer = o.get("/api/firmaer").await.1;
    let fjordlys = firmaer.as_array().unwrap().iter().find(|f| f["navn"] == "Fjordlys Design AS").unwrap();
    assert_eq!(fjordlys["orgnr"], "912345678");
    assert_eq!(fjordlys["fiken_kontakt_id"], 1001);
    let student = firmaer.as_array().unwrap().iter().find(|f| f["navn"] == "Ola Student").unwrap();
    assert_eq!(student["privat"], true);

    let personer = o.get("/api/personer").await.1;
    let kari = personer.as_array().unwrap().iter().find(|p| p["navn"] == "Kari Fjord").unwrap();
    assert_eq!(kari["mobil"], "+4740000101");
    assert_eq!(kari["firmaer"][0]["fiken_kontaktperson_id"], 2001);

    let r = fiken::synk(&o.tilstand).await.unwrap();
    assert_eq!((r.firmaer_laget, r.personer_laget, r.lagt_i_fiken, r.varsler), (0, 0, 0, 0));
}

#[tokio::test]
async fn eksisterende_personer_og_firmaer_kobles_på_orgnr_og_mobil_aldri_på_navn() {
    let (o, _) = med_fiken(liksom_regnskapssjef::eksempel()).await;
    let f = o.firma("Fjordlys (gammelt navn)", Some("912345678")).await;
    let kari = o.person("K. Fjord", "40000101", f).await;
    // Samme navn som i Fiken, men annet nummer: ikke koblet.
    let annen = o.firma("Ola Student", None).await;
    o.person("Ola Student", "40000999", annen).await;

    fiken::synk(&o.tilstand).await.unwrap();
    let firma = o.get(&format!("/api/firmaer/{f}")).await.1;
    assert_eq!(firma["navn"], "Fjordlys Design AS", "Fiken eier firmanavnet");
    assert_eq!(firma["fiken_kontakt_id"], 1001);
    let p = o.get(&format!("/api/personer/{kari}")).await.1;
    assert_eq!(p["navn"], "K. Fjord", "Kontakter eier personnavnet");
    assert_eq!(p["firmaer"][0]["fiken_kontaktperson_id"], 2001);
    let antall: i64 = sqlx::query_scalar("select count(*) from firma where navn = 'Ola Student'")
        .fetch_one(&o.pool).await.unwrap();
    assert_eq!(antall, 2, "navnelikhet kobler ikke");
}

#[tokio::test]
async fn person_med_regnskapsrolle_legges_i_fiken_men_ikke_gjest_og_ikke_firma_uten_orgnr() {
    let (o, liksom) = med_fiken(vec![]).await;
    let leietager = o.firma("Nytt Leietager AS", Some("923456789")).await;
    let uten = o.firma("Uten Orgnr", None).await;
    let lars = o.person("Lars", "40000201", leietager).await;
    let gjest = o.person("Gjest", "40000202", leietager).await;
    let ulf = o.person("Ulf", "40000203", uten).await;
    o.gi(lars, leietager, "leietager", "uten").await;
    o.gi(gjest, leietager, "gjest", "1t").await;
    o.gi(ulf, uten, "ansatt", "uten").await;
    let r = o.post("/api/personer", json!({"navn": "Siri Student", "mobil": "40000204", "privatperson": true})).await;
    let siri = r.1["id"].as_i64().unwrap();
    let siri_firma = r.1["firmaer"][0]["id"].as_i64().unwrap();
    o.gi(siri, siri_firma, "student", "uten").await;

    let r = fiken::synk(&o.tilstand).await.unwrap();
    assert_eq!(r.lagt_i_fiken, 3, "firmaet, Lars som kontaktperson og Siri som privat kontakt");

    let i_fiken = liksom.kontakter();
    let firma = i_fiken.iter().find(|k| k.orgnr.as_deref() == Some("923456789")).unwrap();
    assert!(firma.kunde);
    assert_eq!(firma.kontaktpersoner.len(), 1);
    assert_eq!(firma.kontaktpersoner[0].navn, "Lars");
    let privat = i_fiken.iter().find(|k| k.navn == "Siri Student").unwrap();
    assert!(privat.leverandor && privat.orgnr.is_none());
    assert!(!i_fiken.iter().any(|k| k.navn == "Gjest" || k.kontaktpersoner.iter().any(|p| p.navn == "Gjest")));

    let v = varsler(&o).await;
    assert_eq!(v.len(), 1);
    assert_eq!(v[0]["type"], "fiken-orgnr");
    assert_eq!(v[0]["firma_navn"], "Uten Orgnr");

    // Andre runde: ingenting nytt i Fiken, og ingen dobbelt varsel.
    let r = fiken::synk(&o.tilstand).await.unwrap();
    assert_eq!((r.lagt_i_fiken, r.firmaer_laget, r.personer_laget, r.varsler), (0, 0, 0, 0));
}

#[tokio::test]
async fn kontakt_som_er_borte_fra_fiken_gir_varsel_og_deaktiverer_ingenting() {
    let (o, _) = med_fiken(liksom_regnskapssjef::eksempel()).await;
    fiken::synk(&o.tilstand).await.unwrap();
    let url = o.tilstand.fiken.as_ref().unwrap().url.clone();
    let r = reqwest::Client::new().put(format!("{url}/liksom/kontakter")).json(&json!([])).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 200);

    let r = fiken::synk(&o.tilstand).await.unwrap();
    assert_eq!(r.varsler, 3, "to firmaer og én kontaktperson");
    let v = varsler(&o).await;
    assert!(v.iter().all(|x| x["type"] == "fiken-borte"));
    let aktive: i64 = sqlx::query_scalar("select count(*) from firma where aktiv").fetch_one(&o.pool).await.unwrap();
    assert_eq!(aktive, 3);
}

#[tokio::test]
async fn synk_nå_er_for_super_admin_og_uten_kobling_er_det_en_klar_feil() {
    let (o, _) = med_fiken(liksom_regnskapssjef::eksempel()).await;
    assert_eq!(o.get("/api/meg").await.1["fiken_koblet"], true);
    let r = o.post("/api/fiken/synk", json!({})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["kontakter"], 2);

    let o = oppsett().await;
    feil(&o.post("/api/fiken/synk", json!({})).await, 400, "Fiken er ikke koblet til");
}
