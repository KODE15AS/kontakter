mod felles;

use felles::*;
use serde_json::json;

#[tokio::test]
async fn firma_opprettes_endres_og_deaktiveres() {
    let o = oppsett().await;
    let r = o.post("/api/firmaer", json!({"navn": "Test AS", "orgnr": "123 456 789"})).await;
    assert_eq!(r.0, 200);
    assert_eq!(r.1["orgnr"], "123456789");
    let id = r.1["id"].as_i64().unwrap();

    let r = o.put(&format!("/api/firmaer/{id}"), json!({"navn": "Nytt AS"})).await;
    assert_eq!(r.0, 200);
    assert_eq!(o.get(&format!("/api/firmaer/{id}")).await.1["navn"], "Nytt AS");

    let r = o.put(&format!("/api/firmaer/{id}"), json!({"aktiv": false})).await;
    assert_eq!(r.1["aktiv"], false);
    let r = o.put(&format!("/api/firmaer/{id}"), json!({"aktiv": true})).await;
    assert_eq!(r.1["aktiv"], true);
}

#[tokio::test]
async fn firma_krever_navn_og_ni_siffer_orgnr_som_er_unikt_og_valgfritt() {
    let o = oppsett().await;
    feil(&o.post("/api/firmaer", json!({"navn": " "})).await, 400, "Navn må være satt");
    feil(&o.post("/api/firmaer", json!({"navn": "A", "orgnr": "12345"})).await, 400,
        "Organisasjonsnummeret må ha ni siffer");
    o.firma("A", Some("123456789")).await;
    feil(&o.post("/api/firmaer", json!({"navn": "B", "orgnr": "123456789"})).await, 400,
        "Organisasjonsnummeret er alt registrert på et annet firma");
    o.firma("C", None).await;
}

#[tokio::test]
async fn firma_med_aktive_personer_kan_ikke_deaktiveres_og_kode15_er_beskyttet() {
    let o = oppsett().await;
    let f = o.firma("A", None).await;
    o.person("P", "40000010", f).await;
    feil(&o.put(&format!("/api/firmaer/{f}"), json!({"aktiv": false})).await, 400, "Firmaet har aktive personer");
    let k = o.kode15().await;
    feil(&o.put(&format!("/api/firmaer/{k}"), json!({"aktiv": false})).await, 400, "KODE15 AS kan ikke deaktiveres");
    feil(&o.put(&format!("/api/firmaer/{k}"), json!({"navn": "Annet"})).await, 400, "KODE15 AS kan ikke få nytt navn");
    feil(&o.post("/api/firmaer", json!({"navn": "KODE15 AS"})).await, 400, "Firmanavnet KODE15 AS er reservert");
}

#[tokio::test]
async fn firma_får_grupper_fra_super_admin() {
    let o = oppsett().await;
    let f = o.firma("A", None).await;
    let g = o.gruppe("leietagere").await;
    let r = o.put(&format!("/api/firmaer/{f}"), json!({"grupper": [g]})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["grupper"][0]["navn"], "Leietagere");
    let roller: Vec<String> = r.1["roller_kan_gis"].as_array().unwrap().iter()
        .map(|x| x["slug"].as_str().unwrap().to_string()).collect();
    // Super admin kan gi alle roller, uansett gruppe.
    assert!(roller.contains(&"leietager".to_string()));
    feil(&o.put(&format!("/api/firmaer/{f}"), json!({"grupper": [9999]})).await, 400, "Ukjent gruppe");
}

#[tokio::test]
async fn person_uten_firma_og_uten_kontaktinfo_avvises() {
    let o = oppsett().await;
    let f = o.firma("A", None).await;
    feil(&o.post("/api/personer", json!({"navn": "P", "mobil": "40000010"})).await, 400, "Personen må høre til et firma");
    feil(&o.post("/api/personer", json!({"navn": "P", "firma_id": f})).await, 400, "Mobil eller e-post må være satt");
    feil(&o.post("/api/personer", json!({"navn": "P", "mobil": "1", "firma_id": f})).await, 400, "Mobilnummeret er ikke gyldig");
    feil(&o.post("/api/personer", json!({"navn": "P", "mobil": "40000010", "firma_id": f, "privatperson": true})).await,
        400, "Velg bare ett av firma, nytt firma og privatperson");
}

#[tokio::test]
async fn person_opprettes_endres_og_deaktiveres() {
    let o = oppsett().await;
    let f = o.firma("A", None).await;
    let p = o.person("Per", "400 00 010", f).await;
    let r = o.get(&format!("/api/personer/{p}")).await;
    assert_eq!(r.1["mobil"], "+4740000010");
    assert_eq!(r.1["firmaer"][0]["navn"], "A");
    assert_eq!(r.1["kan_endre"], true);

    let r = o.put(&format!("/api/personer/{p}"), json!({"navn": "Pål", "epost": "PAL@Eksempel.no "})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["navn"], "Pål");
    assert_eq!(r.1["epost"], "pal@eksempel.no");

    let r = o.put(&format!("/api/personer/{p}"), json!({"aktiv": false})).await;
    assert_eq!(r.1["aktiv"], false);
    // Listen har også de inaktive; flaten filtrerer.
    let liste = o.get("/api/personer").await.1;
    assert!(liste.as_array().unwrap().iter().any(|x| x["id"] == p && x["aktiv"] == false));
}

#[tokio::test]
async fn privatperson_og_nytt_firma_lages_sammen_med_personen() {
    let o = oppsett().await;
    let r = o.post("/api/personer", json!({"navn": "Kari", "mobil": "40000011", "privatperson": true})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["firmaer"][0]["navn"], "Kari");
    assert_eq!(r.1["firmaer"][0]["privat"], true);

    let r = o.post("/api/personer", json!({"navn": "Ola", "epost": "ola@x.no",
        "nytt_firma": {"navn": "Ola AS", "orgnr": "987654321"}})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["firmaer"][0]["navn"], "Ola AS");
}

#[tokio::test]
async fn mobil_og_epost_er_unike_også_etter_normalisering() {
    let o = oppsett().await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    o.put(&format!("/api/personer/{p}"), json!({"epost": "p@x.no"})).await;
    feil(&o.post("/api/personer", json!({"navn": "Q", "mobil": "+47 400 00 010", "firma_id": f})).await, 400,
        "Mobilnummeret er alt registrert på en annen person");
    feil(&o.post("/api/personer", json!({"navn": "Q", "epost": "P@X.no", "firma_id": f})).await, 400,
        "E-postadressen er alt registrert på en annen person");
    let q = o.person("Q", "40000012", f).await;
    feil(&o.put(&format!("/api/personer/{q}"), json!({"mobil": "0047 40000010"})).await, 400,
        "Mobilnummeret er alt registrert på en annen person");
}

/// Samme mobil i et annet firma: 409 med personen og firmaene, så flaten kan
/// spørre. Med `bekreft` hører personen til begge.
#[tokio::test]
async fn person_i_et_annet_firma_gir_spørsmål_og_kan_høre_til_begge() {
    let o = oppsett().await;
    let a = o.firma("A AS", None).await;
    let b = o.firma("B AS", None).await;
    let p = o.person("Kari", "40000020", a).await;

    let r = o.post("/api/personer", json!({"navn": "Kari N", "mobil": "40000020", "firma_id": b})).await;
    assert_eq!(r.0, 409, "{:?}", r.1);
    assert_eq!(r.1["feil"], "Mobilnummeret er alt registrert i et annet firma");
    assert_eq!(r.1["finnes"]["id"], p);
    assert_eq!(r.1["finnes"]["navn"], "Kari");
    assert_eq!(r.1["finnes"]["firmaer"], json!(["A AS"]));

    let r = o.post("/api/personer", json!({"navn": "Kari N", "mobil": "40000020", "firma_id": b, "bekreft": true})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["id"], p);
    assert_eq!(r.1["navn"], "Kari", "navnet endres ikke");
    let navn: Vec<&str> = r.1["firmaer"].as_array().unwrap().iter().map(|f| f["navn"].as_str().unwrap()).collect();
    assert_eq!(navn, vec!["A AS", "B AS"]);

    // Fjern fra B igjen, men ikke fra det siste firmaet.
    let r = o.post(&format!("/api/personer/{p}/firmaer/{b}/fjern"), json!({})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    feil(&o.post(&format!("/api/personer/{p}/firmaer/{a}/fjern"), json!({})).await, 400,
        "Personen må høre til minst ett firma. Deaktiver personen i stedet.");
    // Og legg til igjen.
    let r = o.post(&format!("/api/personer/{p}/firmaer"), json!({"firma_id": b})).await;
    assert_eq!(r.1["firmaer"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn admin_kan_ikke_stenge_seg_selv_ute_og_siste_super_admin_er_beskyttet() {
    let o = oppsett().await;
    feil(&o.put(&format!("/api/personer/{}", o.admin_id), json!({"aktiv": false})).await, 400,
        "Du kan ikke deaktivere deg selv");
    let tildeling: i64 = sqlx::query_scalar("select id from tildeling where person_id = $1")
        .bind(o.admin_id).fetch_one(&o.pool).await.unwrap();
    feil(&o.post(&format!("/api/tildelinger/{tildeling}/avslutt"), json!({})).await, 400,
        "Du kan ikke avslutte din egen administratorrolle");

    // En annen super admin kan ikke ta rollen fra den siste.
    let k = o.kode15().await;
    let b = o.person("B", "40000030", k).await;
    o.gi(b, k, "super-admin", "uten").await;
    let ob = o.som(b).await;
    // Nå er det to: B kan avslutte rollen til A, og A er ikke lenger admin.
    let r = ob.post(&format!("/api/tildelinger/{tildeling}/avslutt"), json!({})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(o.get("/api/personer").await.0, 401);
    // B er den siste super admin og kan ikke deaktiveres.
    let c = ob.person("C", "40000031", k).await;
    ob.gi(c, k, "firma-admin", "uten").await;
    let oc = o.som(c).await;
    feil(&oc.put(&format!("/api/personer/{b}"), json!({"aktiv": false})).await, 400,
        "Den siste super admin kan ikke deaktiveres");
}

#[tokio::test]
async fn deaktivering_avslutter_løpende_tildelinger() {
    let o = oppsett().await;
    let f = o.firma("A", None).await;
    let p = o.person("P", "40000010", f).await;
    o.gi(p, f, "gjest", "4t").await;
    o.gi(p, f, "ansatt", "uten").await;
    o.put(&format!("/api/personer/{p}"), json!({"aktiv": false})).await;
    let lopende: i64 = sqlx::query_scalar(
        "select count(*) from tildeling where person_id = $1 and (gyldig_til is null or gyldig_til > now())",
    )
    .bind(p).fetch_one(&o.pool).await.unwrap();
    assert_eq!(lopende, 0);
    feil(&o.post("/api/tildelinger", json!({"person_id": p, "firma_id": f, "rolle_id": o.rolle("gjest").await, "valg": "1t"})).await,
        400, "Personen er deaktivert");
}

#[tokio::test]
async fn loggen_har_utfører_med_navn_nyeste_først_og_bare_id_er() {
    let o = oppsett().await;
    let f = o.firma("Hemmelig AS", None).await;
    let p = o.person("Hemmelig Navn", "40000099", f).await;
    o.put(&format!("/api/personer/{p}"), json!({"epost": "hemmelig@x.no"})).await;
    let logg = o.get("/api/logg").await.1;
    let tekst = logg.to_string();
    for forbudt in ["Hemmelig", "40000099", "hemmelig@"] {
        assert!(!tekst.contains(forbudt), "loggen har {forbudt}");
    }
    assert_eq!(logg[0]["hva"], "person.endret");
    assert_eq!(logg[0]["utfort_av_navn"], "Prøve Admin");
    assert_eq!(logg[0]["detaljer"]["felter"], json!(["epost"]));
}

#[tokio::test]
async fn oversikten_viser_det_som_utløper_i_dag() {
    let o = oppsett().await;
    let f = o.firma("A", None).await;
    let p = o.person("Gjest", "40000010", f).await;
    o.gi(p, f, "gjest", "1t").await;
    let r = o.get("/api/oversikt").await;
    assert_eq!(r.0, 200);
    assert_eq!(r.1["utloper_i_dag"][0]["person_navn"], "Gjest");
    assert_eq!(r.1["utloper_i_dag"][0]["rolle_navn"], "Gjest");
    assert_eq!(r.1["firmaer"], 2);
    let liste = o.get("/api/personer").await.1;
    let gjest = liste.as_array().unwrap().iter().find(|x| x["id"] == p).unwrap();
    assert!(gjest["utloper_i_dag"].is_string());
}
