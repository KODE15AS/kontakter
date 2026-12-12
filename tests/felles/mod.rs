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

// --- Innlogget oppsett -----------------------------------------------------------

use serde_json::Value;
use sha2::{Digest, Sha256};

/// En innlogget person: ruteren og cookien.
pub struct O {
    pub pool: PgPool,
    pub ruter: Router,
    pub cookie: String,
    pub admin_id: i64,
    pub tilstand: tjeneste::Tilstand,
}

/// Sesjon rett i databasen: innloggingen har sine egne prøver.
pub async fn sesjon(pool: &PgPool, person_id: i64) -> String {
    let token = format!("prove-sesjon-{person_id}-{}", TELLER.fetch_add(1, Ordering::SeqCst));
    sqlx::query("insert into sesjon (hash, person_id, utloper) values ($1, $2, now() + interval '1 hour')")
        .bind(hex::encode(Sha256::digest(token.as_bytes())))
        .bind(person_id)
        .execute(pool)
        .await
        .unwrap();
    format!("kontakter_sesjon={token}")
}

/// Ny database med super admin «Prøve Admin» (40000001) i KODE15 AS, logget inn.
pub async fn oppsett_med(endre: impl FnOnce(&mut tjeneste::Tilstand)) -> O {
    let pool = migrert_database().await;
    let (admin_id, _) = tjeneste::admin_cli::lag_admin(&pool, "Prøve Admin", "40000001")
        .await
        .unwrap()
        .unwrap();
    let mut t = tjeneste::Tilstand::ny(pool.clone(), std::sync::Arc::new(tjeneste::sms::Sms::fanger()));
    endre(&mut t);
    O {
        ruter: ruter_med(t.clone()),
        cookie: sesjon(&pool, admin_id).await,
        pool,
        admin_id,
        tilstand: t,
    }
}

pub async fn oppsett() -> O {
    oppsett_med(|_| {}).await
}

impl O {
    /// Samme ruter, logget inn som en annen person.
    pub async fn som(&self, person_id: i64) -> O {
        O {
            pool: self.pool.clone(),
            ruter: self.ruter.clone(),
            cookie: sesjon(&self.pool, person_id).await,
            admin_id: person_id,
            tilstand: self.tilstand.clone(),
        }
    }

    pub async fn send(&self, metode: &str, sti: &str, kropp: Option<Value>) -> (u16, Value) {
        let mut b = Request::builder().method(metode).uri(sti).header("cookie", &self.cookie);
        let body = match kropp {
            Some(k) => {
                b = b.header("content-type", "application/json").header("x-kontakter", "1");
                Body::from(k.to_string())
            }
            None => Body::empty(),
        };
        let s = kall(&self.ruter, b.body(body).unwrap()).await;
        (s.status, serde_json::from_slice(&s.kropp).unwrap_or(Value::Null))
    }
    pub async fn get(&self, sti: &str) -> (u16, Value) {
        self.send("GET", sti, None).await
    }
    pub async fn post(&self, sti: &str, k: Value) -> (u16, Value) {
        self.send("POST", sti, Some(k)).await
    }
    pub async fn put(&self, sti: &str, k: Value) -> (u16, Value) {
        self.send("PUT", sti, Some(k)).await
    }

    pub async fn rolle(&self, slug: &str) -> i64 {
        sqlx::query_scalar("select id from rolle where slug = $1")
            .bind(slug)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    pub async fn kode15(&self) -> i64 {
        sqlx::query_scalar("select id from firma where navn = 'KODE15 AS'")
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    pub async fn gruppe(&self, slug: &str) -> i64 {
        sqlx::query_scalar("select id from gruppe where slug = $1")
            .bind(slug)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    pub async fn firma(&self, navn: &str, orgnr: Option<&str>) -> i64 {
        let r = self.post("/api/firmaer", serde_json::json!({"navn": navn, "orgnr": orgnr})).await;
        assert_eq!(r.0, 200, "{:?}", r.1);
        r.1["id"].as_i64().unwrap()
    }

    pub async fn person(&self, navn: &str, mobil: &str, firma_id: i64) -> i64 {
        let r = self
            .post("/api/personer", serde_json::json!({"navn": navn, "mobil": mobil, "firma_id": firma_id}))
            .await;
        assert_eq!(r.0, 200, "{:?}", r.1);
        r.1["id"].as_i64().unwrap()
    }

    /// Gir rollen og gir tildelingen.
    pub async fn gi(&self, person: i64, firma: i64, rolle: &str, valg: &str) -> Value {
        let rolle_id = self.rolle(rolle).await;
        let r = self
            .post(
                "/api/tildelinger",
                serde_json::json!({"person_id": person, "firma_id": firma, "rolle_id": rolle_id, "valg": valg}),
            )
            .await;
        assert_eq!(r.0, 200, "{:?}", r.1);
        r.1["tildeling"].clone()
    }
}

pub fn feil(r: &(u16, Value), status: u16, melding: &str) {
    assert_eq!(r.0, status, "{:?}", r.1);
    assert_eq!(r.1["feil"], melding, "{:?}", r.1);
}

/// Starter en ruter (liksom-tjeneste) på en ledig port.
pub async fn start(ruter: Router) -> String {
    let lytter = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let adresse = format!("http://{}", lytter.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(lytter, ruter).await;
    });
    adresse
}
