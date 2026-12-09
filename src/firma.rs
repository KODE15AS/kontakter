//! Firmaer: liste, nytt, rediger, deaktiver og personene i firmaet.

use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::Json;
use serde_json::{json, Map, Value};
use sqlx::PgConnection;

use crate::feil::{id_fra, Feil};
use crate::innlogging::{les, Innlogget, FIRMA};
use crate::{hendelse, normaliser, Tilstand};

/// Forespørselen som et JSON-objekt.
pub fn objekt(kropp: &Bytes) -> Result<Map<String, Value>, Feil> {
    match les::<Value>(kropp)? {
        Value::Object(o) => Ok(o),
        _ => Err(Feil::ugyldig()),
    }
}

/// `Some(b)` når feltet er med og er sant eller usant.
pub fn valgfri_bool(o: &Map<String, Value>, felt: &str) -> Result<Option<bool>, Feil> {
    match o.get(felt) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(Feil::bad(format!("Feltet {felt} må være sant eller usant"))),
    }
}

pub fn json_fra(tekst: String) -> Value {
    serde_json::from_str(&tekst).unwrap_or(Value::Null)
}

async fn orgnr_ledig(
    conn: &mut PgConnection,
    orgnr: &str,
    unntatt: Option<i64>,
) -> Result<(), Feil> {
    let finnes: bool = sqlx::query_scalar(
        "select exists (select 1 from firma where orgnr = $1 and id <> coalesce($2, 0))",
    )
    .bind(orgnr)
    .bind(unntatt)
    .fetch_one(conn)
    .await?;
    if finnes {
        Err(Feil::bad("Organisasjonsnummeret er alt registrert på et annet firma"))
    } else {
        Ok(())
    }
}

/// Lager firmaet og skriver hendelsen. Brukes også av personer (nytt firma og
/// privatperson).
pub async fn opprett(
    conn: &mut PgConnection,
    navn: &str,
    orgnr: Option<&str>,
    utfort_av: i64,
) -> Result<i64, Feil> {
    if navn == FIRMA {
        return Err(Feil::bad("Firmanavnet KODE15 AS er reservert"));
    }
    if let Some(o) = orgnr {
        orgnr_ledig(&mut *conn, o, None).await?;
    }
    let id: i64 = sqlx::query_scalar("insert into firma (navn, orgnr) values ($1, $2) returning id")
        .bind(navn)
        .bind(orgnr)
        .fetch_one(&mut *conn)
        .await?;
    hendelse::skriv(
        &mut *conn,
        Some(utfort_av),
        "firma.opprettet",
        Some(&format!("firma:{id}")),
        None,
    )
    .await?;
    Ok(id)
}

pub async fn liste(State(t): State<Tilstand>) -> Result<Json<Value>, Feil> {
    let tekst: String = sqlx::query_scalar(
        "select coalesce(json_agg(r order by lower(r.navn), r.id), '[]'::json)::text from ( \
           select f.id, f.navn, f.orgnr, f.aktiv, \
                  (select count(*) from person p where p.firma_id = f.id and p.aktiv) as antall_personer \
           from firma f) r",
    )
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json_fra(tekst)))
}

async fn hent_firma(db: &sqlx::PgPool, id: i64) -> Result<Value, Feil> {
    let tekst: Option<String> = sqlx::query_scalar(
        "select json_build_object('id', f.id, 'navn', f.navn, 'orgnr', f.orgnr, 'aktiv', f.aktiv, \
            'opprettet', f.opprettet, 'endret', f.endret, \
            'personer', coalesce((select json_agg(r order by lower(r.navn), r.id) from ( \
                select p.id, p.navn, p.mobil, p.epost, p.aktiv, \
                       coalesce((select json_agg(x.rolle order by x.rolle) from person_rolle x where x.person_id = p.id), '[]'::json) as roller \
                from person p where p.firma_id = f.id) r), '[]'::json))::text \
         from firma f where f.id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    tekst.map(json_fra).ok_or_else(Feil::ikke_funnet)
}

pub async fn hent(State(t): State<Tilstand>, Path(id): Path<String>) -> Result<Json<Value>, Feil> {
    Ok(Json(hent_firma(&t.db, id_fra(&id)?).await?))
}

pub async fn ny(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let o = objekt(&kropp)?;
    let navn = normaliser::krev_navn(&o)?;
    let orgnr = match normaliser::valgfri_tekst(&o, "orgnr")? {
        Some(Some(s)) => Some(normaliser::orgnr(&s)?),
        _ => None,
    };
    let mut tx = t.db.begin().await?;
    let id = opprett(&mut tx, &navn, orgnr.as_deref(), inn.person_id).await?;
    tx.commit().await?;
    Ok(Json(hent_firma(&t.db, id).await?))
}

pub async fn endre(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let o = objekt(&kropp)?;
    let mut tx = t.db.begin().await?;
    let rad: Option<(String, Option<String>, bool)> =
        sqlx::query_as("select navn, orgnr, aktiv from firma where id = $1 for update")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let (navn0, orgnr0, aktiv0) = rad.ok_or_else(Feil::ikke_funnet)?;
    let mut felter: Vec<&str> = Vec::new();

    let mut navn = navn0.clone();
    if o.contains_key("navn") {
        let n = normaliser::krev_navn(&o)?;
        if n != navn0 {
            if navn0 == FIRMA {
                return Err(Feil::bad("KODE15 AS kan ikke få nytt navn"));
            }
            if n == FIRMA {
                return Err(Feil::bad("Firmanavnet KODE15 AS er reservert"));
            }
            navn = n;
            felter.push("navn");
        }
    }

    let mut orgnr = orgnr0.clone();
    if let Some(v) = normaliser::valgfri_tekst(&o, "orgnr")? {
        let ny = v.map(|s| normaliser::orgnr(&s)).transpose()?;
        if ny != orgnr0 {
            if let Some(n) = &ny {
                orgnr_ledig(&mut tx, n, Some(id)).await?;
            }
            orgnr = ny;
            felter.push("orgnr");
        }
    }

    let mut aktiv = aktiv0;
    if let Some(a) = valgfri_bool(&o, "aktiv")? {
        if a != aktiv0 {
            if !a {
                if navn0 == FIRMA {
                    return Err(Feil::bad("KODE15 AS kan ikke deaktiveres"));
                }
                let aktive: i64 = sqlx::query_scalar(
                    "select count(*) from person where firma_id = $1 and aktiv",
                )
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
                if aktive > 0 {
                    return Err(Feil::bad("Firmaet har aktive personer"));
                }
            }
            aktiv = a;
            felter.push("aktiv");
        }
    }

    if !felter.is_empty() {
        sqlx::query("update firma set navn = $2, orgnr = $3, aktiv = $4, endret = now() where id = $1")
            .bind(id)
            .bind(&navn)
            .bind(&orgnr)
            .bind(aktiv)
            .execute(&mut *tx)
            .await?;
        hendelse::skriv(
            &mut *tx,
            Some(inn.person_id),
            "firma.endret",
            Some(&format!("firma:{id}")),
            Some(json!({ "felter": felter })),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(hent_firma(&t.db, id).await?))
}
