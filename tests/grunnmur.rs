mod felles;

use felles::*;
use sqlx::migrate::Migrator;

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
async fn migreringene_lager_tabellene_og_andre_gang_er_det_ingen_nye() {
    let pool = ny_database().await;

    let (nye, alle) = tjeneste::db::migrer(&pool).await.unwrap();
    assert_eq!((nye, alle), (8, 8));

    let mut funnet: Vec<String> = sqlx::query_scalar(
        "select table_name::text from information_schema.tables \
         where table_schema = 'public' and table_type = 'BASE TABLE' \
           and table_name <> '_sqlx_migrations' order by 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    funnet.sort();
    let mut tabeller: Vec<String> = tjeneste::admin_cli::TABELLER.iter().map(|s| s.to_string()).collect();
    tabeller.sort();
    assert_eq!(funnet, tabeller);

    let (nye, alle) = tjeneste::db::migrer(&pool).await.unwrap();
    assert_eq!((nye, alle), (0, 8));
}

#[tokio::test]
async fn skjemaet_har_reglene_fra_spesifikasjonen() {
    let pool = migrert_database().await;

    // Person uten både mobil og e-post avvises.
    assert!(sqlx::query("insert into person (navn) values ('P')").execute(&pool).await.is_err());

    // Samme mobil to ganger avvises.
    sqlx::query("insert into person (navn, mobil) values ('A', '+4740000001')").execute(&pool).await.unwrap();
    assert!(sqlx::query("insert into person (navn, mobil) values ('B', '+4740000001')")
        .execute(&pool)
        .await
        .is_err());

    // Orgnr er unikt når det er satt, og valgfritt ellers.
    sqlx::query("insert into firma (navn, orgnr) values ('G', '123456789')").execute(&pool).await.unwrap();
    assert!(sqlx::query("insert into firma (navn, orgnr) values ('H', '123456789')")
        .execute(&pool)
        .await
        .is_err());
    sqlx::query("insert into firma (navn) values ('I')").execute(&pool).await.unwrap();

    // En person hører til et firma bare én gang.
    sqlx::query("insert into tilknytning (person_id, firma_id) select p.id, f.id from person p, firma f where f.navn = 'I'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(sqlx::query("insert into tilknytning (person_id, firma_id) select p.id, f.id from person p, firma f where f.navn = 'I'")
        .execute(&pool)
        .await
        .is_err());

    // Rettigheter har formen <drengr>:<navn>, og Drengen står først.
    assert!(sqlx::query("insert into rettighet (slug, drengr, navn) values ('port', 'nokkel', 'X')")
        .execute(&pool)
        .await
        .is_err());
    assert!(sqlx::query("insert into rettighet (slug, drengr, navn) values ('nokkel:port', 'annen', 'X')")
        .execute(&pool)
        .await
        .is_err());
    assert!(sqlx::query("insert into rolle (slug, navn) values ('Stor Bokstav', 'X')")
        .execute(&pool)
        .await
        .is_err());
}

/// Etappe 1 til etappe 2: roller og adganger blir tildelinger, adgangsgrupper
/// blir rettigheter hos Nøkkel, og admin i KODE15 AS blir super admin.
#[tokio::test]
async fn data_fra_etappe_1_overføres_uten_tap() {
    let pool = ny_database().await;
    let mut forste = Migrator {
        migrations: tjeneste::db::MIGRATOR.migrations.clone(),
        ..Migrator::DEFAULT
    };
    forste.migrations = forste.migrations.iter().filter(|m| m.version < 3).cloned().collect::<Vec<_>>().into();
    forste.run(&pool).await.unwrap();

    for sql in [
        "insert into firma (navn) values ('KODE15 AS'), ('Leietager AS')",
        "insert into person (navn, firma_id, mobil) values ('Admin', 1, '+4740000001'), \
            ('Gjest', 2, '+4740000002'), ('Firmasjef', 2, '+4740000003')",
        "insert into person_rolle (person_id, rolle) values (1, 'admin'), (2, 'gjest'), (3, 'admin'), (3, 'leverandør')",
        "insert into adgangsgruppe (slug, navn) values ('port', 'Porten')",
        "insert into person_adgang (person_id, gruppe, gyldig_til, gitt_av) values \
            (2, 'port', now() + interval '1 hour', 1), (2, 'port', now() - interval '1 day', 1), (1, 'port', null, 1)",
    ] {
        sqlx::query(sql).execute(&pool).await.unwrap();
    }

    tjeneste::db::migrer(&pool).await.unwrap();

    let tilknytninger: Vec<(i64, i64)> =
        sqlx::query_as("select person_id, firma_id from tilknytning order by person_id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(tilknytninger, vec![(1, 1), (2, 2), (3, 2)]);

    let tildelinger: Vec<(i64, String, bool)> = sqlx::query_as(
        "select t.person_id, r.slug, (t.gyldig_til is null or t.gyldig_til > now()) \
         from tildeling t join rolle r on r.id = t.rolle_id order by t.person_id, r.slug, t.id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        tildelinger,
        vec![
            (1, "adgang-port".to_string(), true),
            (1, "super-admin".to_string(), true),
            (2, "adgang-port".to_string(), true),
            (2, "adgang-port".to_string(), false),
            (2, "gjest".to_string(), true),
            (3, "firma-admin".to_string(), true),
            (3, "leverandor".to_string(), true),
        ]
    );

    let porten: Vec<String> = sqlx::query_scalar(
        "select rettighet from gjeldende_rettighet where rettighet like 'nokkel:%' order by person_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(porten, vec!["nokkel:port", "nokkel:port"]);

    let super_admin: Vec<i64> = sqlx::query_scalar(
        "select person_id from gjeldende_rettighet where rettighet = 'kontakter:alt'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(super_admin, vec![1]);

    // Gruppene fra etappe 2 er borte igjen (0008).
    let grupper: i64 = sqlx::query_scalar(
        "select count(*) from information_schema.tables where table_schema = 'public' and table_name like 'gruppe%'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(grupper, 0);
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

    let logo = hent(&ruter, "/kode15-logo.png").await;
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
