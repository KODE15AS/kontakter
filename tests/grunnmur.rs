mod felles;

use felles::*;

const TABELLER: [&str; 9] = [
    "adgangsgruppe",
    "engangskode",
    "firma",
    "hendelse",
    "invitasjon",
    "person",
    "person_adgang",
    "person_rolle",
    "sesjon",
];

#[tokio::test]
async fn healthz_svarer_ok_for_tjeneste_og_database() {
    let ruter = ruter(migrert_database().await);
    let svar = hent(&ruter, "/healthz").await;
    assert_eq!(svar.status, 200);
    let json: serde_json::Value = serde_json::from_slice(&svar.kropp).unwrap();
    assert_eq!(json, serde_json::json!({"tjeneste": "ok", "database": "ok"}));
}

#[tokio::test]
async fn healthz_melder_feil_når_databasen_er_borte() {
    let pool = migrert_database().await;
    let ruter = ruter(pool.clone());
    pool.close().await;
    let svar = hent(&ruter, "/healthz").await;
    assert_eq!(svar.status, 503);
    let json: serde_json::Value = serde_json::from_slice(&svar.kropp).unwrap();
    assert_eq!(json["database"], "feil");
}

#[tokio::test]
async fn migreringene_lager_de_ni_tabellene_og_andre_gang_er_det_ingen_nye() {
    let pool = ny_database().await;

    let (nye, alle) = tjeneste::db::migrer(&pool).await.unwrap();
    assert_eq!((nye, alle), (1, 1));

    let mut funnet: Vec<String> = sqlx::query_scalar(
        "select table_name::text from information_schema.tables \
         where table_schema = 'public' and table_name <> '_sqlx_migrations' order by 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    funnet.sort();
    assert_eq!(funnet, TABELLER);

    let (nye, alle) = tjeneste::db::migrer(&pool).await.unwrap();
    assert_eq!((nye, alle), (0, 1));
}

#[tokio::test]
async fn skjemaet_har_reglene_fra_spesifikasjonen() {
    let pool = migrert_database().await;

    // Person uten både mobil og e-post avvises.
    sqlx::query("insert into firma (navn) values ('F')").execute(&pool).await.unwrap();
    let uten = sqlx::query("insert into person (navn, firma_id) values ('P', 1)")
        .execute(&pool)
        .await;
    assert!(uten.is_err());

    // Samme mobil to ganger avvises.
    sqlx::query("insert into person (navn, firma_id, mobil) values ('A', 1, '+4740000001')")
        .execute(&pool)
        .await
        .unwrap();
    let dobbel = sqlx::query("insert into person (navn, firma_id, mobil) values ('B', 1, '+4740000001')")
        .execute(&pool)
        .await;
    assert!(dobbel.is_err());

    // Orgnr er unikt når det er satt, og valgfritt ellers.
    sqlx::query("insert into firma (navn, orgnr) values ('G', '123456789')").execute(&pool).await.unwrap();
    assert!(sqlx::query("insert into firma (navn, orgnr) values ('H', '123456789')")
        .execute(&pool)
        .await
        .is_err());
    sqlx::query("insert into firma (navn) values ('I')").execute(&pool).await.unwrap();

    // Ukjent rolle og ugyldig slug avvises.
    assert!(sqlx::query("insert into person_rolle (person_id, rolle) values (1, 'sjef')")
        .execute(&pool)
        .await
        .is_err());
    assert!(sqlx::query("insert into adgangsgruppe (slug, navn) values ('Stor Bokstav', 'X')")
        .execute(&pool)
        .await
        .is_err());
}

#[tokio::test]
async fn flaten_har_bare_relative_adresser_og_riktige_innholdstyper() {
    let ruter = ruter(migrert_database().await);

    let rot = hent(&ruter, "/").await;
    assert_eq!(rot.status, 200);
    assert!(rot.innholdstype.starts_with("text/html"), "{}", rot.innholdstype);
    let html = rot.tekst();
    for forbudt in ["src=\"/", "href=\"/", "src='/", "href='/"] {
        assert!(!html.contains(forbudt), "index.html har adressen {forbudt}");
    }
    assert!(html.contains("kode15.css"));

    let css = hent(&ruter, "/kode15.css").await;
    assert_eq!(css.status, 200);
    assert!(css.innholdstype.starts_with("text/css"), "{}", css.innholdstype);

    let logo = hent(&ruter, "/kode15-app-logo.png").await;
    assert_eq!(logo.status, 200);
    assert_eq!(logo.innholdstype, "image/png");

    let ukjent = hent(&ruter, "/finnes-ikke").await;
    assert_eq!(ukjent.status, 404);
}

#[tokio::test]
async fn api_uten_sesjon_gir_401_som_json() {
    let ruter = ruter(migrert_database().await);
    let svar = hent(&ruter, "/api/personer").await;
    assert_eq!(svar.status, 401);
    assert!(svar.innholdstype.starts_with("application/json"));
    let json: serde_json::Value = serde_json::from_slice(&svar.kropp).unwrap();
    assert!(json["feil"].is_string());
}
