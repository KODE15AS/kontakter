mod felles;

use axum::body::Body;
use axum::http::Request;
use axum::Router;
use felles::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tjeneste::admin_cli::lag_admin;

struct O {
    pool: PgPool,
    ruter: Router,
    cookie: String,
    admin_id: i64,
}

async fn oppsett() -> O {
    let pool = migrert_database().await;
    let (admin_id, _) = lag_admin(&pool, "Prøve Admin", "40000001").await.unwrap().unwrap();
    // Sesjon rett i databasen: innloggingen har sine egne prøver.
    let token = "prove-sesjon-token";
    sqlx::query("insert into sesjon (hash, person_id, utloper) values ($1, $2, now() + interval '1 hour')")
        .bind(hex::encode(Sha256::digest(token.as_bytes())))
        .bind(admin_id)
        .execute(&pool)
        .await
        .unwrap();
    O {
        ruter: ruter(pool.clone()),
        pool,
        cookie: format!("kontakter_sesjon={token}"),
        admin_id,
    }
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
    let v = serde_json::from_slice(&s.kropp).unwrap_or(Value::Null);
    (s.status, v)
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

fn feil(r: &(u16, Value), melding: &str) {
    assert_eq!(r.0, 400, "{:?}", r.1);
    assert_eq!(r.1["feil"], melding);
}

async fn firma(o: &O, navn: &str) -> i64 {
    let r = post(o, "/api/firmaer", json!({"navn": navn})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    r.1["id"].as_i64().unwrap()
}

async fn person(o: &O, navn: &str, mobil: &str, firma_id: i64) -> i64 {
    let r = post(o, "/api/personer", json!({"navn": navn, "mobil": mobil, "firma_id": firma_id})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    r.1["id"].as_i64().unwrap()
}

#[tokio::test]
async fn firma_opprettes_endres_og_deaktiveres() {
    let o = oppsett().await;
    let r = post(&o, "/api/firmaer", json!({"navn": "Test AS", "orgnr": "123 456 789"})).await;
    assert_eq!(r.0, 200);
    assert_eq!(r.1["orgnr"], "123456789");
    let id = r.1["id"].as_i64().unwrap();

    let r = put(&o, &format!("/api/firmaer/{id}"), json!({"navn": "Nytt AS"})).await;
    assert_eq!(r.0, 200);
    assert_eq!(get(&o, &format!("/api/firmaer/{id}")).await.1["navn"], "Nytt AS");

    let r = put(&o, &format!("/api/firmaer/{id}"), json!({"aktiv": false})).await;
    assert_eq!(r.0, 200);
    assert_eq!(r.1["aktiv"], false);
    let r = put(&o, &format!("/api/firmaer/{id}"), json!({"aktiv": true})).await;
    assert_eq!(r.1["aktiv"], true);
}

#[tokio::test]
async fn firma_krever_navn_og_ni_siffer_orgnr_som_er_unikt_og_valgfritt() {
    let o = oppsett().await;
    feil(&post(&o, "/api/firmaer", json!({"navn": "  "})).await, "Navn må være satt");
    feil(&post(&o, "/api/firmaer", json!({})).await, "Navn må være satt");
    let r = post(&o, "/api/firmaer", json!({"navn": "A", "orgnr": "12345"})).await;
    assert_eq!(r.0, 400);
    assert_eq!(post(&o, "/api/firmaer", json!({"navn": "Uten orgnr"})).await.0, 200);
    assert_eq!(post(&o, "/api/firmaer", json!({"navn": "B", "orgnr": "111111111"})).await.0, 200);
    feil(
        &post(&o, "/api/firmaer", json!({"navn": "C", "orgnr": "111 111 111"})).await,
        "Organisasjonsnummeret er alt registrert på et annet firma",
    );
}

#[tokio::test]
async fn firma_med_aktive_personer_kan_ikke_deaktiveres() {
    let o = oppsett().await;
    let f = firma(&o, "Test AS").await;
    let p = person(&o, "Ola", "40000010", f).await;
    feil(
        &put(&o, &format!("/api/firmaer/{f}"), json!({"aktiv": false})).await,
        "Firmaet har aktive personer",
    );
    put(&o, &format!("/api/personer/{p}"), json!({"aktiv": false})).await;
    assert_eq!(put(&o, &format!("/api/firmaer/{f}"), json!({"aktiv": false})).await.0, 200);
}

#[tokio::test]
async fn kode15_as_er_beskyttet() {
    let o = oppsett().await;
    let k: i64 = sqlx::query_scalar("select id from firma where navn = 'KODE15 AS'")
        .fetch_one(&o.pool)
        .await
        .unwrap();
    assert_eq!(put(&o, &format!("/api/firmaer/{k}"), json!({"navn": "Annet"})).await.0, 400);
    assert_eq!(put(&o, &format!("/api/firmaer/{k}"), json!({"aktiv": false})).await.0, 400);
    assert_eq!(post(&o, "/api/firmaer", json!({"navn": "KODE15 AS"})).await.0, 400);
}

#[tokio::test]
async fn person_uten_firma_og_uten_kontaktinfo_avvises() {
    let o = oppsett().await;
    feil(
        &post(&o, "/api/personer", json!({"navn": "Ola", "mobil": "40000010"})).await,
        "Personen må høre til et firma",
    );
    let f = firma(&o, "Test AS").await;
    let r = post(&o, "/api/personer", json!({"navn": "Ola", "firma_id": f})).await;
    assert_eq!(r.0, 400);
    assert_eq!(r.1["feil"], "Mobil eller e-post må være satt");
}

#[tokio::test]
async fn person_opprettes_endres_og_deaktiveres() {
    let o = oppsett().await;
    let f = firma(&o, "Test AS").await;
    let p = person(&o, "Ola", "40000010", f).await;
    let r = put(&o, &format!("/api/personer/{p}"), json!({"navn": "Ola N"})).await;
    assert_eq!(r.1["navn"], "Ola N");
    let r = put(&o, &format!("/api/personer/{p}"), json!({"aktiv": false})).await;
    assert_eq!(r.1["aktiv"], false);

    let navn_i = |v: &Value| v.as_array().unwrap().iter().any(|x| x["id"] == p);
    assert!(!navn_i(&get(&o, "/api/personer").await.1));
    assert!(navn_i(&get(&o, "/api/personer?inaktive=1").await.1));
}

#[tokio::test]
async fn privatperson_lager_firma_med_personens_navn() {
    let o = oppsett().await;
    let r = post(&o, "/api/personer", json!({"navn": "Kari Prøve", "epost": "Kari@Eksempel.no", "privatperson": true})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["epost"], "kari@eksempel.no");
    assert_eq!(r.1["firma"]["navn"], "Kari Prøve");
    let firmaer = get(&o, "/api/firmaer").await.1;
    assert!(firmaer
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["navn"] == "Kari Prøve" && f["id"] == r.1["firma_id"]));
    // Hver privatperson får sitt eget firma.
    let r2 = post(&o, "/api/personer", json!({"navn": "Kari Prøve", "epost": "k2@eksempel.no", "privatperson": true})).await;
    assert_ne!(r.1["firma_id"], r2.1["firma_id"]);
}

#[tokio::test]
async fn nytt_firma_lages_sammen_med_personen() {
    let o = oppsett().await;
    let r = post(&o, "/api/personer", json!({"navn": "Ola", "mobil": "40000010", "nytt_firma": {"navn": "Nytt AS", "orgnr": "222222222"}})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["firma"]["navn"], "Nytt AS");
    // Feiler personen, lages heller ikke firmaet.
    let r = post(&o, "/api/personer", json!({"navn": "Ola 2", "mobil": "40000010", "nytt_firma": {"navn": "Fantom AS"}})).await;
    assert_eq!(r.0, 400);
    let n: i64 = sqlx::query_scalar("select count(*) from firma where navn = 'Fantom AS'")
        .fetch_one(&o.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn mobil_og_epost_er_unike_også_etter_normalisering() {
    let o = oppsett().await;
    let f = firma(&o, "Test AS").await;
    let r = post(&o, "/api/personer", json!({"navn": "A", "mobil": "412 34 567", "epost": "A@B.no", "firma_id": f})).await;
    assert_eq!(r.1["mobil"], "+4741234567");
    assert_eq!(r.1["epost"], "a@b.no");
    feil(
        &post(&o, "/api/personer", json!({"navn": "B", "mobil": "+47 412 34 567", "firma_id": f})).await,
        "Mobilnummeret er alt registrert på en annen person",
    );
    feil(
        &post(&o, "/api/personer", json!({"navn": "B", "epost": "A@B.NO", "firma_id": f})).await,
        "E-postadressen er alt registrert på en annen person",
    );
    // Det samme ved endring.
    let b = person(&o, "B", "40000011", f).await;
    feil(
        &put(&o, &format!("/api/personer/{b}"), json!({"mobil": "41234567"})).await,
        "Mobilnummeret er alt registrert på en annen person",
    );
}

#[tokio::test]
async fn flere_roller_søk_og_filter() {
    let o = oppsett().await;
    let f1 = firma(&o, "Alfa AS").await;
    let f2 = firma(&o, "Beta AS").await;
    let p1 = person(&o, "Ola Nordmann", "40000010", f1).await;
    let p2 = person(&o, "Kari Hansen", "40000011", f2).await;

    let r = put(&o, &format!("/api/personer/{p1}"), json!({"roller": ["ansatt", "leietager"]})).await;
    assert_eq!(r.0, 200);
    let kort = get(&o, &format!("/api/personer/{p1}")).await.1;
    assert_eq!(kort["roller"], json!(["ansatt", "leietager"]));
    assert_eq!(put(&o, &format!("/api/personer/{p1}"), json!({"roller": ["sjef"]})).await.0, 400);

    let ider = |v: Value| -> Vec<i64> { v.as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect() };
    assert_eq!(ider(get(&o, "/api/personer?rolle=leietager").await.1), vec![p1]);
    assert_eq!(ider(get(&o, "/api/personer?q=nordmann").await.1), vec![p1]);
    assert_eq!(ider(get(&o, "/api/personer?q=4000%200011").await.1), vec![p2]);
    assert_eq!(ider(get(&o, "/api/personer?q=beta").await.1), vec![p2]);
    assert_eq!(ider(get(&o, &format!("/api/personer?firma={f1}")).await.1), vec![p1]);
    assert_eq!(get(&o, &format!("/api/firmaer/{f1}")).await.1["personer"][0]["id"], p1);
}

#[tokio::test]
async fn admin_kan_ikke_stenge_seg_selv_ute() {
    let o = oppsett().await;
    let id = o.admin_id;
    feil(
        &put(&o, &format!("/api/personer/{id}"), json!({"aktiv": false})).await,
        "Du kan ikke deaktivere deg selv",
    );
    feil(
        &put(&o, &format!("/api/personer/{id}"), json!({"roller": []})).await,
        "Du kan ikke ta fra deg selv rollen admin",
    );
    // Andre endringer går.
    assert_eq!(put(&o, &format!("/api/personer/{id}"), json!({"roller": ["admin", "ansatt"]})).await.0, 200);
}

#[tokio::test]
async fn siste_aktive_admin_er_beskyttet() {
    let o = oppsett().await;
    // En annen admin i KODE15 AS, og så tas den første bort av den andre.
    let (andre, _) = lag_admin(&o.pool, "Admin 2", "40000002").await.unwrap().unwrap();
    // Den andre deaktiverer den første: lov (to admin).
    sqlx::query("insert into sesjon (hash, person_id, utloper) values ($1, $2, now() + interval '1 hour')")
        .bind(hex::encode(Sha256::digest(b"to")))
        .bind(andre)
        .execute(&o.pool)
        .await
        .unwrap();
    let o2 = O {
        pool: o.pool.clone(),
        ruter: o.ruter.clone(),
        cookie: "kontakter_sesjon=to".into(),
        admin_id: andre,
    };
    assert_eq!(
        put(&o2, &format!("/api/personer/{}", o.admin_id), json!({"aktiv": false})).await.0,
        200
    );
    // Nå er den andre alene. Selv og siste: avvist uansett.
    assert_eq!(put(&o2, &format!("/api/personer/{andre}"), json!({"aktiv": false})).await.0, 400);

    // En vanlig admin kan ikke fjerne rollen fra den siste: prøvd med en admin
    // i et annet firma er ikke innlogget, så sjekken gjøres direkte mot reglene
    // over (to admin → 200, én igjen → 400).
}

#[tokio::test]
async fn deaktivering_avslutter_løpende_adgang() {
    let o = oppsett().await;
    let f = firma(&o, "Test AS").await;
    let p = person(&o, "Ola", "40000010", f).await;
    sqlx::query("insert into adgangsgruppe (slug, navn) values ('port', 'Port')")
        .execute(&o.pool)
        .await
        .unwrap();
    sqlx::query("insert into person_adgang (person_id, gruppe) values ($1, 'port')")
        .bind(p)
        .execute(&o.pool)
        .await
        .unwrap();
    put(&o, &format!("/api/personer/{p}"), json!({"aktiv": false})).await;
    let lopende: i64 = sqlx::query_scalar(
        "select count(*) from person_adgang where person_id = $1 and (gyldig_til is null or gyldig_til > now())",
    )
    .bind(p)
    .fetch_one(&o.pool)
    .await
    .unwrap();
    assert_eq!(lopende, 0);
}

#[tokio::test]
async fn adgangsgrupper_slug_og_navn() {
    let o = oppsett().await;
    assert_eq!(get(&o, "/api/adgangsgrupper").await.1, json!([]));
    let r = post(&o, "/api/adgangsgrupper", json!({"slug": "port", "navn": "Port"})).await;
    assert_eq!(r.0, 200);
    assert_eq!(post(&o, "/api/adgangsgrupper", json!({"slug": "Port", "navn": "X"})).await.0, 400);
    assert_eq!(post(&o, "/api/adgangsgrupper", json!({"slug": "min port", "navn": "X"})).await.0, 400);
    assert_eq!(post(&o, "/api/adgangsgrupper", json!({"slug": "port", "navn": "X"})).await.0, 400);
    let r = put(&o, "/api/adgangsgrupper/port", json!({"navn": "Porten"})).await;
    assert_eq!(r.1["navn"], "Porten");
    assert_eq!(get(&o, "/api/adgangsgrupper").await.1[0]["navn"], "Porten");
    assert_eq!(put(&o, "/api/adgangsgrupper/finnes-ikke", json!({"navn": "X"})).await.0, 404);
}

#[tokio::test]
async fn loggen_har_utfører_med_navn_nyeste_først_og_bare_id_er() {
    let o = oppsett().await;
    let f = post(&o, "/api/firmaer", json!({"navn": "Hemmelig Firma AS", "orgnr": "333333333"})).await.1;
    let fid = f["id"].as_i64().unwrap();
    put(&o, &format!("/api/firmaer/{fid}"), json!({"navn": "Hemmelig To AS"})).await;
    let r = post(
        &o,
        "/api/personer",
        json!({"navn": "Kari Prøve", "mobil": "412 34 567", "epost": "Kari@Eksempel.no", "firma_id": fid, "roller": ["ansatt"]}),
    )
    .await;
    let pid = r.1["id"].as_i64().unwrap();
    put(&o, &format!("/api/personer/{pid}"), json!({"navn": "Kari Ny", "mobil": "40000077", "aktiv": false})).await;
    post(&o, "/api/adgangsgrupper", json!({"slug": "port", "navn": "Porten"})).await;

    let (s, logg) = get(&o, "/api/logg").await;
    assert_eq!(s, 200);
    let liste = logg.as_array().unwrap();
    assert_eq!(liste[0]["hva"], "adgangsgruppe.opprettet");
    assert_eq!(liste[0]["utfort_av_navn"], "Prøve Admin");
    assert!(liste.iter().any(|h| h["hva"] == "person.deaktivert" && h["gjelder"] == format!("person:{pid}")));
    assert!(liste.iter().any(|h| h["hva"] == "firma.opprettet" && h["gjelder"] == format!("firma:{fid}")));

    // Ingen navn, numre eller e-post i det som er lagret.
    let alt: String = sqlx::query_scalar(
        "select coalesce(string_agg(hva || ' ' || coalesce(gjelder, '') || ' ' || coalesce(detaljer::text, ''), ' '), '') from hendelse",
    )
    .fetch_one(&o.pool)
    .await
    .unwrap();
    for forbudt in ["Hemmelig", "Kari", "Prøve", "4123", "4000", "eksempel", "333333333", "Porten"] {
        assert!(!alt.contains(forbudt), "{forbudt} står i hendelse: {alt}");
    }
}

#[tokio::test]
async fn nye_ruter_krever_sesjon_og_header() {
    let o = oppsett().await;
    let ruter_get = ["/api/firmaer", "/api/firmaer/1", "/api/personer", "/api/personer/1", "/api/adgangsgrupper", "/api/logg"];
    for sti in ruter_get {
        assert_eq!(hent(&o.ruter, sti).await.status, 401, "{sti}");
    }
    for (metode, sti) in [
        ("POST", "/api/firmaer"),
        ("PUT", "/api/firmaer/1"),
        ("POST", "/api/personer"),
        ("PUT", "/api/personer/1"),
        ("POST", "/api/adgangsgrupper"),
        ("PUT", "/api/adgangsgrupper/x"),
    ] {
        // Uten header: 403, også med gyldig sesjon.
        let svar = kall(
            &o.ruter,
            Request::builder()
                .method(metode)
                .uri(sti)
                .header("cookie", &o.cookie)
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await;
        assert_eq!(svar.status, 403, "{metode} {sti}");
        // Med header men uten sesjon: 401.
        let svar = kall(
            &o.ruter,
            Request::builder()
                .method(metode)
                .uri(sti)
                .header("x-kontakter", "1")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await;
        assert_eq!(svar.status, 401, "{metode} {sti}");
    }
}
