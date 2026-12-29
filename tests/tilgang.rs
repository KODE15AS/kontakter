//! Firma-admin, roller og rettigheter: reglene håndheves i serveren.

mod felles;

use felles::*;
use serde_json::json;

/// Leietager AS med firma-admin Lise og gjesten Gunn.
/// Et annet firma, Nabo AS, med Nils.
struct L {
    o: O,
    lise: O,
    firma: i64,
    nabo: i64,
    gunn: i64,
    nils: i64,
}

async fn leietager() -> L {
    let o = oppsett().await;
    let firma = o.firma("Leietager AS", Some("911111111")).await;
    let nabo = o.firma("Nabo AS", None).await;
    let lise_id = o.person("Lise", "40000050", firma).await;
    o.gi(lise_id, firma, "firma-admin", "uten").await;
    let gunn = o.person("Gunn", "40000051", firma).await;
    let nils = o.person("Nils", "40000052", nabo).await;
    let lise = o.som(lise_id).await;
    L { o, lise, firma, nabo, gunn, nils }
}

#[tokio::test]
async fn firma_admin_ser_bare_sitt_firma() {
    let l = leietager().await;
    let meg = l.lise.get("/api/meg").await.1;
    assert_eq!(meg["super_admin"], false);
    assert_eq!(meg["firmaer"][0]["navn"], "Leietager AS");

    let firmaer = l.lise.get("/api/firmaer").await.1;
    assert_eq!(firmaer.as_array().unwrap().len(), 1);
    let personer = l.lise.get("/api/personer").await.1;
    let navn: Vec<&str> = personer.as_array().unwrap().iter().map(|p| p["navn"].as_str().unwrap()).collect();
    assert_eq!(navn, vec!["Gunn", "Lise"]);

    assert_eq!(l.lise.get(&format!("/api/personer/{}", l.nils)).await.0, 404);
    assert_eq!(l.lise.get(&format!("/api/firmaer/{}", l.nabo)).await.0, 404);
    assert_eq!(l.lise.get("/api/roller").await.0, 403);
    assert_eq!(l.lise.get("/api/grupper").await.0, 404, "gruppene er fjernet");
    assert_eq!(l.lise.post("/api/firmaer", json!({"navn": "Nytt"})).await.0, 403);
    assert_eq!(l.lise.put(&format!("/api/firmaer/{}", l.firma), json!({"navn": "X"})).await.0, 403);
}

#[tokio::test]
async fn firma_admin_gir_bare_roller_med_rettigheter_den_har_selv() {
    let l = leietager().await;
    let kan: Vec<String> = l.lise.get(&format!("/api/firmaer/{}/roller", l.firma)).await.1
        .as_array().unwrap().iter().map(|r| r["slug"].as_str().unwrap().to_string()).collect();
    // Rollene uten rettigheter, og firma-admin, som Lise har selv. Ikke super-admin.
    assert_eq!(kan, vec!["ansatt", "firma-admin", "gjest", "leietager", "leverandor", "student"]);

    let r = l.lise.post("/api/tildelinger", json!({"person_id": l.gunn, "firma_id": l.firma,
        "rolle_id": l.o.rolle("gjest").await, "valg": "dag"})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    feil(&l.lise.post("/api/tildelinger", json!({"person_id": l.gunn, "firma_id": l.firma,
        "rolle_id": l.o.rolle("super-admin").await, "valg": "uten"})).await, 403,
        "Du kan ikke gi denne rollen i dette firmaet");
    feil(&l.lise.post("/api/tildelinger", json!({"person_id": l.nils, "firma_id": l.nabo,
        "rolle_id": l.o.rolle("gjest").await, "valg": "1t"})).await, 403, "Du forvalter ikke dette firmaet");

    // Super admin lager rollen «Gjest med port» med nokkel:port.
    sqlx::query("insert into rettighet (slug, drengr, navn) values ('nokkel:port', 'nokkel', 'Porten')")
        .execute(&l.o.pool).await.unwrap();
    let r = l.o.post("/api/roller", json!({"navn": "Gjest med port", "krever_sluttid": true,
        "rettigheter": ["nokkel:port"]})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["slug"], "gjest-med-port");
    let port = r.1["id"].as_i64().unwrap();

    // Lise har ikke nokkel:port selv, så hun kan ikke gi den.
    let gi_port = json!({"person_id": l.gunn, "firma_id": l.firma, "rolle_id": port, "valg": "1t"});
    feil(&l.lise.post("/api/tildelinger", gi_port.clone()).await, 403, "Du kan ikke gi denne rollen i dette firmaet");
    // Når hun får porten selv, kan hun gi den.
    let lise_id = l.lise.admin_id;
    l.o.gi(lise_id, l.firma, "gjest-med-port", "mnd").await;
    let lise = l.o.som(lise_id).await;
    assert_eq!(lise.post("/api/tildelinger", gi_port.clone()).await.0, 200);

    // Når porten hennes er avsluttet, kan hun ikke gi den lenger.
    sqlx::query("update tildeling set gyldig_til = now() - interval '1 minute' \
                 where person_id = $1 and rolle_id = $2")
        .bind(lise_id).bind(port).execute(&l.o.pool).await.unwrap();
    let lise = l.o.som(lise_id).await;
    let kan: Vec<String> = lise.get(&format!("/api/firmaer/{}/roller", l.firma)).await.1
        .as_array().unwrap().iter().map(|r| r["slug"].as_str().unwrap().to_string()).collect();
    assert!(!kan.contains(&"gjest-med-port".to_string()));
    feil(&lise.post("/api/tildelinger", gi_port).await, 403, "Du kan ikke gi denne rollen i dette firmaet");
}

#[tokio::test]
async fn firma_admin_kan_lage_personer_i_eget_firma_men_ikke_nye_firmaer() {
    let l = leietager().await;
    let r = l.lise.post("/api/personer", json!({"navn": "Ny", "mobil": "40000060", "firma_id": l.firma})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(l.lise.post("/api/personer", json!({"navn": "Ny", "mobil": "40000061", "firma_id": l.nabo})).await.0, 403);
    feil(&l.lise.post("/api/personer", json!({"navn": "Ny", "mobil": "40000062", "privatperson": true})).await, 403,
        "Bare super admin kan lage nye firmaer");
}

#[tokio::test]
async fn firma_admin_endrer_ikke_en_person_som_også_hører_til_et_annet_firma() {
    let l = leietager().await;
    // Nils hører også til Leietager AS.
    l.o.post(&format!("/api/personer/{}/firmaer", l.nils), json!({"firma_id": l.firma})).await;
    let r = l.lise.get(&format!("/api/personer/{}", l.nils)).await;
    assert_eq!(r.0, 200);
    assert_eq!(r.1["kan_endre"], false);
    assert_eq!(r.1["firmaer"].as_array().unwrap().len(), 1, "Lise ser bare sitt firma");
    feil(&l.lise.put(&format!("/api/personer/{}", l.nils), json!({"navn": "X"})).await, 403,
        "Personen hører også til et annet firma. Be KODE15 om endringen.");
    assert_eq!(l.lise.put(&format!("/api/personer/{}", l.gunn), json!({"navn": "Gunn H"})).await.0, 200);
}

#[tokio::test]
async fn firma_admin_ser_bare_loggen_og_varslene_for_sitt_firma() {
    let l = leietager().await;
    l.o.gi(l.nils, l.nabo, "gjest", "1t").await;
    l.lise.post("/api/tildelinger", json!({"person_id": l.gunn, "firma_id": l.firma,
        "rolle_id": l.o.rolle("gjest").await, "valg": "1t"})).await;
    let logg = l.lise.get("/api/logg").await.1;
    assert!(logg.as_array().unwrap().iter().all(|h| h["firma_id"] == l.firma), "{logg}");
    assert!(!logg.as_array().unwrap().is_empty());
    let alle = l.o.get("/api/logg").await.1;
    assert!(alle.as_array().unwrap().len() > logg.as_array().unwrap().len());

    sqlx::query("insert into varsel (type, firma_id, tekst) values ('x', $1, 'Nabo'), ('x', $2, 'Eget')")
        .bind(l.nabo).bind(l.firma).execute(&l.o.pool).await.unwrap();
    let varsler = l.lise.get("/api/varsler").await.1;
    assert_eq!(varsler.as_array().unwrap().len(), 1);
    assert_eq!(varsler[0]["tekst"], "Eget");
    let nabo_varsel: i64 = sqlx::query_scalar("select id from varsel where tekst = 'Nabo'")
        .fetch_one(&l.o.pool).await.unwrap();
    assert_eq!(l.lise.post(&format!("/api/varsler/{nabo_varsel}/lost"), json!({})).await.0, 404);
    let eget = varsler[0]["id"].as_i64().unwrap();
    assert_eq!(l.lise.post(&format!("/api/varsler/{eget}/lost"), json!({})).await.0, 200);
    assert_eq!(l.lise.get("/api/varsler").await.1.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn roller_valideres() {
    let o = oppsett().await;
    feil(&o.post("/api/roller", json!({"navn": "X", "rettigheter": ["finnes:ikke"]})).await, 400, "Ukjent rettighet");
    feil(&o.post("/api/roller", json!({"navn": "X", "rettigheter": ["kontakter:alt"]})).await, 400,
        "Bare rollen Super admin kan ha rettigheten kontakter:alt");
    feil(&o.post("/api/roller", json!({"navn": "Gjest"})).await, 400, "Det finnes alt en rolle med dette kortnavnet");
    let r = o.post("/api/roller", json!({"navn": "Studenter på Kontoret"})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["slug"], "studenter-pa-kontoret");
    assert!(r.1.get("grupper").is_none(), "gruppene er fjernet");
    let rettigheter = o.get("/api/rettigheter").await.1;
    assert!(rettigheter.as_array().unwrap().iter().any(|r| r["slug"] == "kontakter:eget-firma"));
}

/// Rollene «Super admin» og «Firma-admin» kan få rettigheter hos andre
/// Drengir (Jørn 29.12.2026). Kontakters egne står fast i begge.
#[tokio::test]
async fn super_admin_og_firma_admin_kan_fa_rettigheter_hos_andre_drengir() {
    let o = oppsett().await;
    assert_eq!(o.post("/api/rettigheter", json!({"drengr": "cad", "slug": "bruk", "navn": "Bruke CAD"})).await.0, 200);
    let roller = o.get("/api/roller").await.1;
    let rolle = |slug: &str| roller.as_array().unwrap().iter().find(|r| r["slug"] == slug).unwrap().clone();
    assert_eq!(rolle("super-admin")["fast"], true);
    assert_eq!(rolle("firma-admin")["fast"], true);
    assert_eq!(rolle("gjest")["fast"], false);
    let super_rolle = rolle("super-admin")["id"].as_i64().unwrap();
    let firma_rolle = rolle("firma-admin")["id"].as_i64().unwrap();
    let adresse = format!("/api/roller/{super_rolle}");

    // Kontakters egne rettigheter kan verken tas ut eller legges til.
    for forsok in [json!([]), json!(["cad:bruk"]), json!(["cad:bruk", "kontakter:alt", "kontakter:eget-firma"])] {
        feil(&o.put(&adresse, json!({"rettigheter": forsok})).await, 400,
            "Rettighetene til Kontakter er faste i denne rollen");
    }
    feil(&o.put(&adresse, json!({"rettigheter": ["finnes:ikke", "kontakter:alt"]})).await, 400, "Ukjent rettighet");

    // Før: personen med rollen har ikke rettigheten.
    let meg: i64 = sqlx::query_scalar(
        "select t.person_id from tildeling t join rolle r on r.id = t.rolle_id where r.slug = 'super-admin' limit 1",
    ).fetch_one(&o.pool).await.unwrap();
    let har = || async {
        sqlx::query_scalar::<_, bool>(
            "select exists (select 1 from gjeldende_rettighet where person_id = $1 and rettighet = 'cad:bruk')",
        ).bind(meg).fetch_one(&o.pool).await.unwrap()
    };
    assert!(!har().await);

    // Legges til: alle med rollen har den med det samme, og er fortsatt super admin.
    let r = o.put(&adresse, json!({"rettigheter": ["cad:bruk", "kontakter:alt"]})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["rettigheter"], json!(["cad:bruk", "kontakter:alt"]));
    assert!(har().await);
    assert_eq!(o.get("/api/roller").await.0, 200);
    let logg = o.get("/api/logg").await.1;
    assert!(logg.as_array().unwrap().iter().any(|h| h["hva"] == "rolle.endret"
        && h["gjelder"] == format!("rolle:{super_rolle}")));

    // Tas ut igjen.
    let r = o.put(&adresse, json!({"rettigheter": ["kontakter:alt"]})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["rettigheter"], json!(["kontakter:alt"]));
    assert!(!har().await);

    // Firma-admin på samme måte: kontakter:eget-firma står, og kontakter:alt kommer ikke inn.
    let adresse = format!("/api/roller/{firma_rolle}");
    for forsok in [json!([]), json!(["cad:bruk"]), json!(["cad:bruk", "kontakter:alt", "kontakter:eget-firma"])] {
        feil(&o.put(&adresse, json!({"rettigheter": forsok})).await, 400,
            "Rettighetene til Kontakter er faste i denne rollen");
    }
    let r = o.put(&adresse, json!({"rettigheter": ["cad:bruk", "kontakter:eget-firma"]})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["rettigheter"], json!(["cad:bruk", "kontakter:eget-firma"]));
    let r = o.put(&adresse, json!({"rettigheter": ["kontakter:eget-firma"]})).await;
    assert_eq!(r.1["rettigheter"], json!(["kontakter:eget-firma"]));

    // Kommandolinjen rører ingen av de to.
    for rolle in ["super-admin", "firma-admin"] {
        assert_eq!(
            tjeneste::tilgangsstyring::legg_rettighet_i_rolle(&o.pool, rolle, "cad:bruk", "cad").await.unwrap(),
            Err("Denne rollen endres bare av super admin, under Tilgangsstyring → Roller".to_string()));
    }
}

// --- Hvem som registrerte (Jørn 15.12.2026) -----------------------------------

#[tokio::test]
async fn agenten_registrerer_rettigheten_og_det_står_når_og_av_hvem() {
    let l = leietager().await;
    let o = &l.o;
    let registrer = |drengr: &'static str, kortnavn: &'static str, navn: &'static str, av: &'static str| {
        let pool = o.pool.clone();
        async move { tjeneste::tilgangsstyring::registrer_rettighet(&pool, drengr, kortnavn, navn, av).await.unwrap() }
    };

    // Agenten i rutr-gateway kobler deploi-dns til innloggingen.
    let r = registrer("deploi-dns", "godkjenn", " Godkjenne bestillinger ", "rutr-gateway").await;
    assert_eq!(r, Ok("deploi-dns:godkjenn".to_string()));
    let finn = |alle: serde_json::Value, slug: &str| {
        alle.as_array().unwrap().iter().find(|r| r["slug"] == slug).cloned().unwrap()
    };
    let ny = finn(o.get("/api/rettigheter").await.1, "deploi-dns:godkjenn");
    assert_eq!(ny["navn"], "Godkjenne bestillinger");
    assert_eq!(ny["drengr"], "deploi-dns");
    assert_eq!(ny["aktiv"], true);
    assert!(ny["endret"].is_string());
    assert_eq!(ny["endret_agent"], "rutr-gateway");
    assert!(ny["endret_av_navn"].is_null());
    // Registreringen gir ingen tilgang: rettigheten ligger ikke i noen rolle.
    assert_eq!(ny["antall_roller"], 0);
    let harden: i64 = sqlx::query_scalar("select count(*) from gjeldende_rettighet where rettighet = 'deploi-dns:godkjenn'")
        .fetch_one(&o.pool).await.unwrap();
    assert_eq!(harden, 0);

    // Loggen har agenten der personen ellers står.
    let logg = o.get("/api/logg").await.1;
    let h = logg.as_array().unwrap().iter().find(|h| h["gjelder"] == "rettighet:deploi-dns:godkjenn").cloned().unwrap();
    assert_eq!(h["hva"], "rettighet.opprettet");
    assert_eq!(h["agent"], "rutr-gateway");
    assert!(h["utfort_av"].is_null());
    // Firma-admin ser ikke agentens hendelser.
    let lises = l.lise.get("/api/logg").await.1;
    assert!(lises.as_array().unwrap().iter().all(|h| h["agent"].is_null()));

    // Samme regler som i flaten, og --av må være en Drengr.
    assert_eq!(registrer("deploi-dns", "godkjenn", "En gang til", "rutr-gateway").await,
        Err("Rettigheten deploi-dns:godkjenn finnes alt".to_string()));
    assert_eq!(registrer("kontakter", "alt-mulig", "X", "rutr-gateway").await,
        Err("Rettighetene til Kontakter er faste".to_string()));
    assert!(registrer("Deploi DNS", "godkjenn", "X", "rutr-gateway").await.is_err());
    assert!(registrer("deploi-dns", "God Kjenn", "X", "rutr-gateway").await.is_err());
    assert!(registrer("deploi-dns", "synk", "  ", "rutr-gateway").await.is_err());
    assert!(registrer("deploi-dns", "synk", "Starte synk", "").await.is_err());
    assert!(registrer("deploi-dns", "synk", "Starte synk", "Jørn Watvedt").await.is_err());
    let antall: i64 = sqlx::query_scalar("select count(*) from rettighet where drengr = 'deploi-dns'")
        .fetch_one(&o.pool).await.unwrap();
    assert_eq!(antall, 1);

    // En rettighet laget i flaten viser personen.
    let r = o.post("/api/rettigheter", json!({"drengr": "nokkel", "slug": "port", "navn": "Porten"})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["endret_av_navn"], "Prøve Admin");
    assert!(r.1["endret_agent"].is_null());

    // Endrer super admin agentens rettighet, er det super admin som står der.
    let r = o.put("/api/rettigheter/deploi-dns:godkjenn", json!({"navn": "Godkjenne innkjøp"})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    assert_eq!(r.1["endret_av_navn"], "Prøve Admin");
    assert!(r.1["endret_agent"].is_null());
    // De faste rettighetene har ingen utfører.
    let fast = finn(o.get("/api/rettigheter").await.1, "kontakter:alt");
    assert!(fast["endret_agent"].is_null() && fast["endret_av_navn"].is_null());
}

#[tokio::test]
async fn agenten_legger_rettigheten_i_rollen_super_admin_har_pekt_på() {
    let l = leietager().await;
    let o = &l.o;
    tjeneste::tilgangsstyring::registrer_rettighet(&o.pool, "deploi-dns", "godkjenn", "Godkjenne", "rutr-gateway")
        .await.unwrap().unwrap();
    let r = o.post("/api/roller", json!({"navn": "Jørn impersonated", "slug": "jorn-impersonated"})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);
    let rolle_id = r.1["id"].as_i64().unwrap();
    o.gi(l.gunn, l.firma, "jorn-impersonated", "uten").await;
    let legg = |rolle: &'static str, rettighet: &'static str, av: &'static str| {
        let pool = o.pool.clone();
        async move { tjeneste::tilgangsstyring::legg_rettighet_i_rolle(&pool, rolle, rettighet, av).await.unwrap() }
    };
    let har = || async {
        sqlx::query_scalar::<_, i64>(
            "select count(*) from gjeldende_rettighet where rettighet = 'deploi-dns:godkjenn' and person_id = $1",
        )
        .bind(l.gunn)
        .fetch_one(&o.pool)
        .await
        .unwrap()
    };
    assert_eq!(har().await, 0);

    // Den som har rollen, får rettigheten med det samme.
    assert_eq!(legg("jorn-impersonated", "deploi-dns:godkjenn", "rutr-gateway").await, Ok(true));
    assert_eq!(har().await, 1);
    let roller = o.get("/api/roller").await.1;
    let rolle = roller.as_array().unwrap().iter().find(|r| r["slug"] == "jorn-impersonated").cloned().unwrap();
    assert_eq!(rolle["rettigheter"], json!(["deploi-dns:godkjenn"]));

    // En gang til endrer ingenting, og loggen har én linje med agenten.
    assert_eq!(legg("jorn-impersonated", "deploi-dns:godkjenn", "rutr-gateway").await, Ok(false));
    let logg = o.get("/api/logg").await.1;
    let linjer: Vec<&serde_json::Value> = logg.as_array().unwrap().iter()
        .filter(|h| h["hva"] == "rolle.endret" && h["gjelder"] == format!("rolle:{rolle_id}"))
        .collect();
    assert_eq!(linjer.len(), 1);
    assert_eq!(linjer[0]["agent"], "rutr-gateway");
    assert!(linjer[0]["utfort_av"].is_null());

    // Agenten kan bare legge til, og ikke i de faste rollene eller av
    // Kontakters egne rettigheter.
    assert!(legg("finnes-ikke", "deploi-dns:godkjenn", "rutr-gateway").await.is_err());
    assert!(legg("jorn-impersonated", "deploi-dns:finnes-ikke", "rutr-gateway").await.is_err());
    assert!(legg("jorn-impersonated", "kontakter:eget-firma", "rutr-gateway").await.is_err());
    assert!(legg("jorn-impersonated", "kontakter:alt", "rutr-gateway").await.is_err());
    assert!(legg("super-admin", "deploi-dns:godkjenn", "rutr-gateway").await.is_err());
    assert!(legg("firma-admin", "deploi-dns:godkjenn", "rutr-gateway").await.is_err());
    assert!(legg("jorn-impersonated", "deploi-dns:godkjenn", "").await.is_err());

    // En inaktiv rettighet legges ikke i en rolle.
    tjeneste::tilgangsstyring::registrer_rettighet(&o.pool, "deploi-dns", "synk", "Synk", "rutr-gateway")
        .await.unwrap().unwrap();
    assert_eq!(o.put("/api/rettigheter/deploi-dns:synk", json!({"aktiv": false})).await.0, 200);
    assert!(legg("jorn-impersonated", "deploi-dns:synk", "rutr-gateway").await.is_err());
    assert_eq!(o.get("/api/roller").await.1.as_array().unwrap().iter()
        .find(|r| r["slug"] == "jorn-impersonated").unwrap()["rettigheter"], json!(["deploi-dns:godkjenn"]));
}

#[tokio::test]
async fn tjenestene_vises_for_super_admin_med_når_og_av_hvilken_agent() {
    let l = leietager().await;
    let o = &l.o;
    let adresse = vec!["https://deploi-dns.kode15.app/oidc/tilbake".to_string()];
    assert_eq!(o.get("/api/klienter").await.1, json!([]));

    tjeneste::oidc::lagre_offentlig_klient(&o.pool, "deploi-dns", "DNS", &adresse, "rutr-gateway")
        .await.unwrap().unwrap();
    let (status, liste) = o.get("/api/klienter").await;
    assert_eq!(status, 200);
    let t = &liste[0];
    assert_eq!(t["id"], "deploi-dns");
    assert_eq!(t["navn"], "DNS");
    assert_eq!(t["aktiv"], true);
    assert_eq!(t["offentlig"], true);
    assert_eq!(t["endret_agent"], "rutr-gateway");
    assert!(t["endret"].is_string() && t["opprettet"].is_string());
    assert!(t.get("hemmelighet_hash").is_none(), "hemmeligheten vises aldri");

    // Uten en Drengr i --av lagres ingenting.
    assert!(tjeneste::oidc::lagre_offentlig_klient(&o.pool, "nokkel", "Nøkkel", &adresse, "").await.unwrap().is_err());
    assert!(tjeneste::oidc::lagre_klient(&o.pool, "nokkel", "Nøkkel", &adresse, None, "En Agent").await.unwrap().is_err());
    assert_eq!(o.get("/api/klienter").await.1.as_array().unwrap().len(), 1);

    // Slås tjenesten av, står det hvem som gjorde det.
    assert_eq!(tjeneste::oidc::sla_av_klient(&o.pool, "deploi-dns", "deploi-dns").await.unwrap(), Ok(true));
    assert_eq!(tjeneste::oidc::sla_av_klient(&o.pool, "finnes-ikke", "deploi-dns").await.unwrap(), Ok(false));
    assert!(tjeneste::oidc::sla_av_klient(&o.pool, "deploi-dns", "").await.unwrap().is_err());
    let t = &o.get("/api/klienter").await.1[0];
    assert_eq!(t["aktiv"], false);
    assert_eq!(t["endret_agent"], "deploi-dns");
    let logg = o.get("/api/logg").await.1;
    let hva: Vec<(String, String)> = logg.as_array().unwrap().iter()
        .filter(|h| h["gjelder"] == "klient:deploi-dns")
        .map(|h| (h["hva"].as_str().unwrap().to_string(), h["agent"].as_str().unwrap().to_string()))
        .collect();
    assert!(hva.contains(&("klient.lagret".to_string(), "rutr-gateway".to_string())));
    assert!(hva.contains(&("klient.av".to_string(), "deploi-dns".to_string())));

    // Bare super admin ser tjenestene.
    assert_eq!(l.lise.get("/api/klienter").await.0, 403);
}

// --- Sletting av en rettighet som ikke er i bruk (Jørn 21.12.2026) -------------

#[tokio::test]
async fn agenten_sletter_bare_en_rettighet_som_ikke_ligger_i_en_rolle() {
    let o = oppsett().await;
    let slett = |rettighet: &'static str, av: &'static str| {
        let pool = o.pool.clone();
        async move { tjeneste::tilgangsstyring::slett_rettighet(&pool, rettighet, av).await.unwrap() }
    };
    for kortnavn in ["bruk", "publiser"] {
        tjeneste::tilgangsstyring::registrer_rettighet(&o.pool, "blogg", kortnavn, "Navn", "blogg").await.unwrap().unwrap();
    }
    let r = o.post("/api/roller", json!({"navn": "Blogg", "rettigheter": ["blogg:bruk"]})).await;
    assert_eq!(r.0, 200, "{:?}", r.1);

    assert_eq!(slett("blogg:bruk", "blogg").await,
        Err("Rettigheten blogg:bruk ligger i «Blogg». Super admin tar den ut av rollen under Tilgangsstyring først.".into()));
    assert_eq!(slett("kontakter:alt", "blogg").await, Err("Rettighetene til Kontakter er faste".into()));
    assert_eq!(slett("blogg:finnes-ikke", "blogg").await,
        Err("Rettigheten blogg:finnes-ikke finnes ikke (se tjeneste rettighet liste)".into()));
    assert!(slett("blogg:publiser", "Ikke En Drengr").await.is_err());

    assert_eq!(slett("blogg:publiser", "kontakter").await, Ok("Navn".to_string()));
    let igjen: Vec<String> = sqlx::query_scalar("select slug from rettighet where drengr = 'blogg'")
        .fetch_all(&o.pool).await.unwrap();
    assert_eq!(igjen, vec!["blogg:bruk"]);

    // Slettingen står i loggen med agenten, og rettigheten kan lages på nytt.
    let logg = o.get("/api/logg").await.1;
    let h = logg.as_array().unwrap().iter()
        .find(|h| h["hva"] == "rettighet.slettet" && h["gjelder"] == "rettighet:blogg:publiser").cloned().unwrap();
    assert_eq!(h["agent"], "kontakter");
    assert_eq!(
        tjeneste::tilgangsstyring::registrer_rettighet(&o.pool, "blogg", "publiser", "Ny", "blogg").await.unwrap(),
        Ok("blogg:publiser".to_string())
    );
}
