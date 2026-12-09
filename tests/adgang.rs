mod felles;

use axum::body::Body;
use axum::http::Request;
use axum::Router;
use chrono::{DateTime, Duration, TimeZone, Utc};
use felles::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tjeneste::adgang::beregn;
use tjeneste::admin_cli::lag_admin;

fn utc(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}

// --- Hurtigvalgene mot en fast «nå» -------------------------------------------

#[test]
fn en_og_fire_timer_regnes_fra_na() {
    let na = utc("2026-12-09T10:00:00Z");
    assert_eq!(beregn("1t", na, None).unwrap(), Some(utc("2026-12-09T11:00:00Z")));
    assert_eq!(beregn("4t", na, None).unwrap(), Some(utc("2026-12-09T14:00:00Z")));
}

#[test]
fn ut_dagen_er_2359_norsk_tid_om_vinteren() {
    // 10:00 UTC = 11:00 i Oslo (CET); 23.59 CET = 22.59 UTC.
    let na = utc("2026-12-09T10:00:00Z");
    assert_eq!(beregn("ut-dagen", na, None).unwrap(), Some(utc("2026-12-09T22:59:00Z")));
}

#[test]
fn ut_dagen_er_2359_norsk_tid_om_sommeren() {
    // 23.59 CEST = 21.59 UTC.
    let na = utc("2027-07-01T10:00:00Z");
    assert_eq!(beregn("ut-dagen", na, None).unwrap(), Some(utc("2027-07-01T21:59:00Z")));
}

#[test]
fn ut_dagen_grensetilfeller_rundt_midnatt() {
    // 22.58 UTC = 23.58 i Oslo: ett minutt igjen.
    assert_eq!(
        beregn("ut-dagen", utc("2026-12-09T22:58:00Z"), None).unwrap(),
        Some(utc("2026-12-09T22:59:00Z"))
    );
    // 23.30 UTC = 00.30 neste dag i Oslo: gjelder den nye dagen.
    assert_eq!(
        beregn("ut-dagen", utc("2026-12-09T23:30:00Z"), None).unwrap(),
        Some(utc("2026-12-10T22:59:00Z"))
    );
}

#[test]
fn ut_dagen_over_overgangen_til_sommertid() {
    // Sommertid starter 2027-03-28 kl. 01.00 UTC. Kl. 00.30 UTC er 01.30 CET.
    let na = utc("2027-03-28T00:30:00Z");
    // 23.59 samme dag er CEST (21.59 UTC), 22 timer og 29 minutter fram.
    assert_eq!(beregn("ut-dagen", na, None).unwrap(), Some(utc("2027-03-28T21:59:00Z")));
    // Dagen før er ut-dagen en vanlig vinterdag (22.59 UTC).
    assert_eq!(
        beregn("ut-dagen", utc("2027-03-27T10:00:00Z"), None).unwrap(),
        Some(utc("2027-03-27T22:59:00Z"))
    );
}

#[test]
fn ut_dagen_over_overgangen_til_vintertid() {
    // Vintertid starter 2027-10-31 kl. 01.00 UTC. 23.59 den dagen er CET (22.59 UTC).
    let na = utc("2027-10-31T05:00:00Z");
    assert_eq!(beregn("ut-dagen", na, None).unwrap(), Some(utc("2027-10-31T22:59:00Z")));
}

#[test]
fn en_uke_er_sju_dogn() {
    let na = utc("2026-12-09T10:00:00Z");
    assert_eq!(beregn("1u", na, None).unwrap(), Some(utc("2026-12-16T10:00:00Z")));
}

#[test]
fn en_maned_er_en_kalendermaned_i_norsk_tid() {
    // Samme dato og klokkeslett (norsk tid), også over overgangen til sommertid.
    assert_eq!(
        beregn("1m", utc("2026-12-09T10:00:00Z"), None).unwrap(),
        Some(utc("2027-01-09T10:00:00Z"))
    );
    // 13.00 CET 15. mars blir 13.00 CEST 15. april = 11.00 UTC.
    assert_eq!(
        beregn("1m", utc("2027-03-15T12:00:00Z"), None).unwrap(),
        Some(utc("2027-04-15T11:00:00Z"))
    );
    // 31. januar gir siste dag i februar.
    assert_eq!(
        beregn("1m", utc("2027-01-31T10:00:00Z"), None).unwrap(),
        Some(utc("2027-02-28T10:00:00Z"))
    );
}

#[test]
fn uten_gir_ingen_sluttid_og_tid_ma_ligge_fram() {
    let na = utc("2026-12-09T10:00:00Z");
    assert_eq!(beregn("uten", na, None).unwrap(), None);
    let fram = na + Duration::minutes(45);
    assert_eq!(beregn("tid", na, Some(fram)).unwrap(), Some(fram));
    assert!(beregn("tid", na, Some(na - Duration::minutes(1))).is_err());
    assert!(beregn("tid", na, Some(na)).is_err());
    assert!(beregn("tid", na, None).is_err());
    assert!(beregn("ukjent", na, None).is_err());
    let _ = Utc.timestamp_opt(0, 0);
}

// --- Mot API-et ----------------------------------------------------------------

struct O {
    pool: PgPool,
    ruter: Router,
    cookie: String,
}

async fn oppsett() -> O {
    let pool = migrert_database().await;
    let (admin_id, _) = lag_admin(&pool, "Prøve Admin", "40000001").await.unwrap().unwrap();
    let token = "prove-sesjon-token";
    sqlx::query("insert into sesjon (hash, person_id, utloper) values ($1, $2, now() + interval '1 hour')")
        .bind(hex::encode(Sha256::digest(token.as_bytes())))
        .bind(admin_id)
        .execute(&pool)
        .await
        .unwrap();
    let o = O {
        ruter: ruter(pool.clone()),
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

fn tid(v: &Value) -> DateTime<Utc> {
    utc(v.as_str().unwrap())
}

fn naer(t: DateTime<Utc>, forventet: Duration) {
    let diff = (t - (Utc::now() + forventet)).num_seconds().abs();
    assert!(diff <= 60, "tiden er {diff} s fra det forventede");
}

#[tokio::test]
async fn gi_adgang_med_hvert_hurtigvalg() {
    let o = oppsett().await;
    let p = person(&o, "40000010", &["ansatt"]).await;
    let sti = format!("/api/personer/{p}/adgang");
    // Hver gruppe gir en egen rad: bruk flere grupper.
    for (i, (valg, forventet)) in [
        ("1t", Duration::hours(1)),
        ("4t", Duration::hours(4)),
        ("uke", Duration::days(7)),
    ]
    .into_iter()
    .enumerate()
    {
        let slug = format!("g{i}");
        post(&o, "/api/adgangsgrupper", json!({"slug": slug, "navn": slug})).await;
        let r = post(&o, &sti, json!({"adgangsgruppe": slug, "valg": valg})).await;
        assert_eq!(r.0, 200, "{:?}", r.1);
        naer(tid(&r.1["gyldig_til"]), forventet);
    }
    post(&o, "/api/adgangsgrupper", json!({"slug": "m", "navn": "M"})).await;
    let r = post(&o, &sti, json!({"adgangsgruppe": "m", "valg": "mnd"})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    let t = tid(&r.1["gyldig_til"]);
    assert!(t > Utc::now() + Duration::days(27) && t < Utc::now() + Duration::days(32));

    post(&o, "/api/adgangsgrupper", json!({"slug": "d", "navn": "D"})).await;
    let r = post(&o, &sti, json!({"adgangsgruppe": "d", "valg": "dag"})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    let t = tid(&r.1["gyldig_til"]).with_timezone(&chrono_tz::Europe::Oslo);
    assert_eq!(t.format("%H:%M").to_string(), "23:59");

    let r = post(&o, &sti, json!({"adgangsgruppe": "port", "valg": "uten"})).await;
    assert_eq!(r.0, 200);
    assert!(r.1["gyldig_til"].is_null());
}

#[tokio::test]
async fn egen_tid_ma_ligge_fram_og_gruppen_kan_vaere_id_eller_slug() {
    let o = oppsett().await;
    let p = person(&o, "40000010", &["ansatt"]).await;
    let sti = format!("/api/personer/{p}/adgang");
    let fram = (Utc::now() + Duration::days(1)).to_rfc3339();
    let r = post(&o, &sti, json!({"adgangsgruppe": "port", "valg": "tid", "gyldig_til": fram})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(tid(&r.1["gyldig_til"]).timestamp(), utc(&fram).timestamp());

    let bak = (Utc::now() - Duration::minutes(5)).to_rfc3339();
    post(&o, "/api/adgangsgrupper", json!({"slug": "annen", "navn": "Annen"})).await;
    let r = post(&o, &sti, json!({"adgangsgruppe": "annen", "valg": "tid", "gyldig_til": bak})).await;
    assert_eq!(r.0, 400);
    assert_eq!(r.1["feil"], "Tidspunktet må ligge fram i tid");
    let r = post(&o, &sti, json!({"adgangsgruppe": "finnes-ikke", "valg": "1t"})).await;
    assert_eq!(r.0, 400);
    let r = post(&o, &sti, json!({"adgangsgruppe": "annen", "valg": "tull"})).await;
    assert_eq!(r.0, 400);
}

#[tokio::test]
async fn ny_adgang_i_gruppe_med_lopende_adgang_forlenger_den() {
    let o = oppsett().await;
    let p = person(&o, "40000010", &["ansatt"]).await;
    let sti = format!("/api/personer/{p}/adgang");
    let a = post(&o, &sti, json!({"adgangsgruppe": "port", "valg": "1t"})).await;
    let b = post(&o, &sti, json!({"adgangsgruppe": "port", "valg": "4t"})).await;
    assert_eq!(a.1["id"], b.1["id"]);
    naer(tid(&b.1["gyldig_til"]), Duration::hours(4));
    let n: i64 = sqlx::query_scalar("select count(*) from person_adgang where person_id = $1")
        .bind(p)
        .fetch_one(&o.pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
}

#[tokio::test]
async fn forleng_regnes_fra_na_og_avslutt_setter_na() {
    let o = oppsett().await;
    let p = person(&o, "40000010", &["ansatt"]).await;
    let a = post(&o, &format!("/api/personer/{p}/adgang"), json!({"adgangsgruppe": "port", "valg": "uke"})).await;
    let id = a.1["id"].as_i64().unwrap();
    // Forleng til 4 timer: kortere enn før, siden det regnes fra nå.
    let r = post(&o, &format!("/api/adgang/{id}/forleng"), json!({"valg": "4t"})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    naer(tid(&r.1["gyldig_til"]), Duration::hours(4));

    let r = post(&o, &format!("/api/adgang/{id}/avslutt"), json!({})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    naer(tid(&r.1["gyldig_til"]), Duration::zero());

    // En utløpt adgang endres ikke.
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let r = post(&o, &format!("/api/adgang/{id}/forleng"), json!({"valg": "1t"})).await;
    assert_eq!(r.0, 400);
    let r = post(&o, &format!("/api/adgang/{id}/avslutt"), json!({})).await;
    assert_eq!(r.0, 400);
    assert_eq!(post(&o, "/api/adgang/999999/avslutt", json!({})).await.0, 404);
}

#[tokio::test]
async fn gjest_og_leverandor_ma_ha_sluttid() {
    let o = oppsett().await;
    for (i, rolle) in ["gjest", "leverandør"].into_iter().enumerate() {
        let p = person(&o, &format!("4000002{i}"), &[rolle]).await;
        let sti = format!("/api/personer/{p}/adgang");
        let r = post(&o, &sti, json!({"adgangsgruppe": "port", "valg": "uten"})).await;
        assert_eq!(r.0, 400);
        assert_eq!(r.1["feil"], "Gjest og leverandør må ha en sluttid");
        let a = post(&o, &sti, json!({"adgangsgruppe": "port", "valg": "1t"})).await;
        assert_eq!(a.0, 200, "{:?}", a.1);
        // Også ved forleng, og når «gi» forlenger en løpende adgang.
        let id = a.1["id"].as_i64().unwrap();
        let r = post(&o, &format!("/api/adgang/{id}/forleng"), json!({"valg": "uten"})).await;
        assert_eq!(r.0, 400);
        assert_eq!(r.1["feil"], "Gjest og leverandør må ha en sluttid");
        let r = post(&o, &sti, json!({"adgangsgruppe": "port", "valg": "uten"})).await;
        assert_eq!(r.0, 400);
    }
}

#[tokio::test]
async fn deaktivert_person_far_ikke_adgang_og_deaktivering_avslutter_adgang() {
    let o = oppsett().await;
    let p = person(&o, "40000010", &["ansatt"]).await;
    let sti = format!("/api/personer/{p}/adgang");
    post(&o, "/api/adgangsgrupper", json!({"slug": "b", "navn": "B"})).await;
    post(&o, &sti, json!({"adgangsgruppe": "port", "valg": "uke"})).await;
    post(&o, &sti, json!({"adgangsgruppe": "b", "valg": "uten"})).await;

    let r = put(&o, &format!("/api/personer/{p}"), json!({"aktiv": false})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    let k = get(&o, &format!("/api/personer/{p}")).await.1;
    let adgang = k["adgang"].as_array().unwrap();
    assert_eq!(adgang.len(), 2);
    for a in adgang {
        assert!(tid(&a["gyldig_til"]) <= Utc::now(), "{a:?}");
        assert_eq!(a["lopende"], false);
    }

    let r = post(&o, &sti, json!({"adgangsgruppe": "port", "valg": "1t"})).await;
    assert_eq!(r.0, 400);
    assert_eq!(r.1["feil"], "Personen er deaktivert");
}

#[tokio::test]
async fn utlopt_adgang_vises_fortsatt_og_lopende_kommer_forst() {
    let o = oppsett().await;
    let p = person(&o, "40000010", &["ansatt"]).await;
    let sti = format!("/api/personer/{p}/adgang");
    post(&o, "/api/adgangsgrupper", json!({"slug": "b", "navn": "B"})).await;
    let gammel = post(&o, &sti, json!({"adgangsgruppe": "b", "valg": "1t"})).await;
    sqlx::query("update person_adgang set gyldig_til = now() - interval '1 minute' where id = $1")
        .bind(gammel.1["id"].as_i64().unwrap())
        .execute(&o.pool)
        .await
        .unwrap();
    post(&o, &sti, json!({"adgangsgruppe": "port", "valg": "1t"})).await;

    let k = get(&o, &format!("/api/personer/{p}")).await.1;
    let adgang = k["adgang"].as_array().unwrap();
    assert_eq!(adgang.len(), 2);
    assert_eq!(adgang[0]["gruppe"], "port");
    assert_eq!(adgang[0]["lopende"], true);
    assert_eq!(adgang[1]["gruppe"], "b");
    assert_eq!(adgang[1]["lopende"], false);

    // En utløpt adgang gis på nytt som en ny rad.
    let ny = post(&o, &sti, json!({"adgangsgruppe": "b", "valg": "1t"})).await;
    assert_ne!(ny.1["id"], gammel.1["id"]);
}

#[tokio::test]
async fn personlista_viser_adgang_som_utloper_i_dag_og_har_filter() {
    let o = oppsett().await;
    let a = person(&o, "40000010", &["ansatt"]).await;
    let b = person(&o, "40000011", &["ansatt"]).await;
    post(&o, &format!("/api/personer/{a}/adgang"), json!({"adgangsgruppe": "port", "valg": "dag"})).await;
    post(&o, &format!("/api/personer/{b}/adgang"), json!({"adgangsgruppe": "port", "valg": "uke"})).await;

    let liste = get(&o, "/api/personer").await.1;
    let finn = |id: i64| liste.as_array().unwrap().iter().find(|p| p["id"] == id).unwrap().clone();
    assert!(!finn(a)["adgang_utloper_i_dag"].is_null());
    assert!(finn(b)["adgang_utloper_i_dag"].is_null());

    let filtrert = get(&o, "/api/personer?utloper_i_dag=1").await.1;
    let ider: Vec<i64> = filtrert.as_array().unwrap().iter().map(|p| p["id"].as_i64().unwrap()).collect();
    assert_eq!(ider, vec![a]);
}

#[tokio::test]
async fn hendelser_har_bare_id_er_og_ruter_krever_innlogging() {
    let o = oppsett().await;
    let p = person(&o, "40000010", &["ansatt"]).await;
    let sti = format!("/api/personer/{p}/adgang");
    let a = post(&o, &sti, json!({"adgangsgruppe": "port", "valg": "1t"})).await;
    let id = a.1["id"].as_i64().unwrap();
    post(&o, &sti, json!({"adgangsgruppe": "port", "valg": "4t"})).await;
    post(&o, &format!("/api/adgang/{id}/avslutt"), json!({})).await;

    let hva: Vec<String> = sqlx::query_scalar("select hva from hendelse where hva like 'adgang.%' order by id")
        .fetch_all(&o.pool)
        .await
        .unwrap();
    assert_eq!(hva, vec!["adgang.gitt", "adgang.forlenget", "adgang.avsluttet"]);
    let detaljer: Vec<String> = sqlx::query_scalar("select detaljer::text from hendelse where hva like 'adgang.%'")
        .fetch_all(&o.pool)
        .await
        .unwrap();
    for d in detaljer {
        assert!(!d.contains("Prøve") && !d.contains("4000001"), "{d}");
    }

    // Uten sesjon og uten header.
    let uten = ruter(o.pool.clone());
    let r = post_json(&uten, &sti, json!({}), &[], true).await;
    assert_eq!(r.svar.status, 401);
    let r = post_json(&uten, &sti, json!({}), &[("cookie", &o.cookie)], false).await;
    assert_eq!(r.svar.status, 403);
}
