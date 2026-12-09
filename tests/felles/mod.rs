//! Felles hjelpere for prøvene: egen database per prøve.
#![allow(dead_code)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, Response};
use axum::Router;
use http_body_util::BodyExt;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tower::ServiceExt;

static TELLER: AtomicU64 = AtomicU64::new(0);

/// Vertsnavnet i en postgres-adresse.
fn vertsnavn(url: &str) -> String {
    let etter_alfa = url.rsplit('@').next().unwrap_or("");
    etter_alfa
        .split(['/', ':'])
        .next()
        .unwrap_or("")
        .to_string()
}

/// Lager en ny database og kjører migreringene der. Prøvene feiler (hopper
/// ikke over) når `TEST_DATABASE_URL` mangler, og nekter alt som ikke er den
/// midlertidige databasen til sjekk.sh.
pub async fn ny_database() -> PgPool {
    let admin_url = std::env::var("TEST_DATABASE_URL")
        .expect("TEST_DATABASE_URL mangler. Prøvene kjøres av sjekk.sh.");
    let vert = vertsnavn(&admin_url);
    assert!(
        vert.starts_with("kontakter-sjekk-db"),
        "Prøvene kjører bare mot kontakter-sjekk-db*, ikke mot {vert}"
    );

    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let navn = format!(
        "t_{}_{}_{}",
        std::process::id(),
        nanos,
        TELLER.fetch_add(1, Ordering::SeqCst)
    );

    let admin = PgPoolOptions::new()
        .max_connections(1)
        .connect(&admin_url)
        .await
        .expect("kobler til prøvedatabasen");
    sqlx::query(&format!("create database {navn}"))
        .execute(&admin)
        .await
        .expect("lager databasen for prøven");
    admin.close().await;

    let (grunn, _) = admin_url.rsplit_once('/').expect("adresse med databasenavn");
    PgPoolOptions::new()
        .max_connections(5)
        .connect(&format!("{grunn}/{navn}"))
        .await
        .expect("kobler til databasen for prøven")
}

pub async fn migrert_database() -> PgPool {
    let pool = ny_database().await;
    tjeneste::db::migrer(&pool).await.expect("migreringene går");
    pool
}

pub fn ruter(pool: PgPool) -> Router {
    tjeneste::app(tjeneste::Tilstand::ny(pool, std::sync::Arc::new(tjeneste::sms::Sms::fanger())))
}

/// Ruteren med tilstand prøven kan se på og endre.
pub fn ruter_med(tilstand: tjeneste::Tilstand) -> Router {
    tjeneste::app(tilstand)
}

pub struct SvarMedHeadere {
    pub svar: Svar,
    pub headere: Vec<(String, String)>,
}

pub async fn post_json(
    ruter: &Router,
    sti: &str,
    json: serde_json::Value,
    ekstra: &[(&str, &str)],
    med_header: bool,
) -> SvarMedHeadere {
    let mut b = Request::builder()
        .method("POST")
        .uri(sti)
        .header("content-type", "application/json");
    if med_header {
        b = b.header("x-kontakter", "1");
    }
    for (k, v) in ekstra {
        b = b.header(*k, *v);
    }
    let forespoersel = b.body(Body::from(json.to_string())).unwrap();
    let svar = ruter.clone().oneshot(forespoersel).await.unwrap();
    let status = svar.status().as_u16();
    let headere = svar
        .headers()
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
        .collect();
    let kropp = svar.into_body().collect().await.unwrap().to_bytes().to_vec();
    SvarMedHeadere {
        svar: Svar {
            status,
            innholdstype: String::new(),
            kropp,
        },
        headere,
    }
}

pub async fn hent_med_cookie(ruter: &Router, sti: &str, cookie: &str) -> Svar {
    kall(
        ruter,
        Request::builder()
            .uri(sti)
            .header("cookie", cookie)
            .body(Body::empty())
            .unwrap(),
    )
    .await
}

pub struct Svar {
    pub status: u16,
    pub innholdstype: String,
    pub kropp: Vec<u8>,
}

impl Svar {
    pub fn tekst(&self) -> String {
        String::from_utf8_lossy(&self.kropp).to_string()
    }
}

pub async fn hent(ruter: &Router, sti: &str) -> Svar {
    kall(ruter, Request::builder().uri(sti).body(Body::empty()).unwrap()).await
}

pub async fn kall(ruter: &Router, forespørsel: Request<Body>) -> Svar {
    let svar: Response<Body> = ruter.clone().oneshot(forespørsel).await.unwrap();
    let status = svar.status().as_u16();
    let innholdstype = svar
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let kropp = svar.into_body().collect().await.unwrap().to_bytes().to_vec();
    Svar {
        status,
        innholdstype,
        kropp,
    }
}
