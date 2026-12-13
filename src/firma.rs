//! Firmaer: liste, nytt, rediger, deaktiver, personene i firmaet og rollene
//! den innloggede kan gi der.

use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::Json;
use serde_json::{json, Map, Value};
use sqlx::PgConnection;

use crate::feil::{id_fra, Feil};
use crate::innlogging::{les, FIRMA};
use crate::tilgang::{Innlogget, ROLLER_SOM_KAN_GIS};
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

/// Et valgfritt tall i JSON.
pub fn valgfri_id(o: &Map<String, Value>, felt: &str, melding: &str) -> Result<Option<i64>, Feil> {
    match o.get(felt) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n.as_i64().map(Some).ok_or_else(|| Feil::bad(melding)),
        Some(_) => Err(Feil::bad(melding)),
    }
}

/// En liste med tall, sortert og uten like.
pub fn id_liste(v: &Value, melding: &str) -> Result<Vec<i64>, Feil> {
    let Value::Array(a) = v else {
        return Err(Feil::bad(melding));
    };
    let mut ut: Vec<i64> = Vec::new();
    for x in a {
        let id = x.as_i64().ok_or_else(|| Feil::bad(melding))?;
        if !ut.contains(&id) {
            ut.push(id);
        }
    }
    ut.sort();
    Ok(ut)
}

/// En liste med tekst, trimmet, sortert og uten like.
pub fn tekst_liste(v: &Value, melding: &str) -> Result<Vec<String>, Feil> {
    let Value::Array(a) = v else {
        return Err(Feil::bad(melding));
    };
    let mut ut: Vec<String> = Vec::new();
    for x in a {
        let s = x.as_str().ok_or_else(|| Feil::bad(melding))?.trim().to_string();
        if !s.is_empty() && !ut.contains(&s) {
            ut.push(s);
        }
    }
    ut.sort();
    Ok(ut)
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
/// privatperson) og av synken med Fiken.
pub async fn opprett(
    conn: &mut PgConnection,
    navn: &str,
    orgnr: Option<&str>,
    privat: bool,
    utfort_av: Option<i64>,
) -> Result<i64, Feil> {
    if navn == FIRMA {
        return Err(Feil::bad("Firmanavnet KODE15 AS er reservert"));
    }
    if let Some(o) = orgnr {
        orgnr_ledig(&mut *conn, o, None).await?;
    }
    let id: i64 = sqlx::query_scalar(
        "insert into firma (navn, orgnr, privat) values ($1, $2, $3) returning id",
    )
    .bind(navn)
    .bind(orgnr)
    .bind(privat)
    .fetch_one(&mut *conn)
    .await?;
    hendelse::skriv(
        &mut *conn,
        utfort_av,
        "firma.opprettet",
        Some(&format!("firma:{id}")),
        Some(id),
        None,
    )
    .await?;
    Ok(id)
}

pub async fn liste(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
) -> Result<Json<Value>, Feil> {
    let tekst: String = sqlx::query_scalar(
        "select coalesce(json_agg(r order by lower(r.navn), r.id), '[]'::json)::text from ( \
           select f.id, f.navn, f.orgnr, f.aktiv, f.privat, f.fiken_kontakt_id, \
                  (select count(*) from tilknytning k join person p on p.id = k.person_id \
                   where k.firma_id = f.id and p.aktiv) as antall_personer, \
                  coalesce((select json_agg(g.navn order by g.navn) from gruppe_firma gf \
                            join gruppe g on g.id = gf.gruppe_id where gf.firma_id = f.id), '[]'::json) as grupper \
           from firma f where ($1::bigint[] is null or f.id = any($1))) r",
    )
    .bind(inn.omfang())
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json_fra(tekst)))
}

/// Rollene den innloggede kan gi i firmaet.
pub async fn roller_som_kan_gis(
    conn: &mut PgConnection,
    inn: &Innlogget,
    firma_id: i64,
) -> Result<Value, Feil> {
    let tekst: String = sqlx::query_scalar(&format!(
        "select coalesce(json_agg(json_build_object('id', r.id, 'slug', r.slug, 'navn', r.navn, \
            'krever_sluttid', r.krever_sluttid) order by lower(r.navn)), '[]'::json)::text \
         from rolle r where r.id in ({ROLLER_SOM_KAN_GIS})"
    ))
    .bind(inn.super_admin)
    .bind(firma_id)
    .bind(&inn.rettigheter)
    .fetch_one(conn)
    .await?;
    Ok(json_fra(tekst))
}

async fn hent_firma(conn: &mut PgConnection, inn: &Innlogget, id: i64) -> Result<Value, Feil> {
    let tekst: Option<String> = sqlx::query_scalar(
        "select json_build_object('id', f.id, 'navn', f.navn, 'orgnr', f.orgnr, 'aktiv', f.aktiv, \
            'privat', f.privat, 'fiken_kontakt_id', f.fiken_kontakt_id, \
            'opprettet', f.opprettet, 'endret', f.endret, \
            'grupper', coalesce((select json_agg(json_build_object('id', g.id, 'navn', g.navn) order by g.navn) \
                from gruppe_firma gf join gruppe g on g.id = gf.gruppe_id where gf.firma_id = f.id), '[]'::json), \
            'personer', coalesce((select json_agg(r order by lower(r.navn), r.id) from ( \
                select p.id, p.navn, p.mobil, p.epost, p.aktiv, k.fiken_kontaktperson_id, \
                       coalesce((select json_agg(distinct ro.navn) from tildeling t join rolle ro on ro.id = t.rolle_id \
                                 where t.person_id = p.id and t.firma_id = f.id \
                                   and (t.gyldig_til is null or t.gyldig_til > now())), '[]'::json) as roller \
                from tilknytning k join person p on p.id = k.person_id where k.firma_id = f.id) r), '[]'::json))::text \
         from firma f where f.id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    let mut f = tekst.map(json_fra).ok_or_else(Feil::ikke_funnet)?;
    let roller = roller_som_kan_gis(conn, inn, id).await?;
    if let Value::Object(o) = &mut f {
        o.insert("roller_kan_gis".into(), roller);
    }
    Ok(f)
}

pub async fn hent(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    if !inn.kan_firma(id) {
        return Err(Feil::ikke_funnet());
    }
    let mut c = t.db.acquire().await?;
    Ok(Json(hent_firma(&mut c, &inn, id).await?))
}

/// `GET api/firmaer/{id}/roller`: rollene den innloggede kan gi i firmaet.
pub async fn roller(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    if !inn.kan_firma(id) {
        return Err(Feil::ikke_funnet());
    }
    let mut c = t.db.acquire().await?;
    Ok(Json(roller_som_kan_gis(&mut c, &inn, id).await?))
}

pub async fn ny(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    inn.krev_super()?;
    let o = objekt(&kropp)?;
    let navn = normaliser::krev_navn(&o)?;
    let orgnr = match normaliser::valgfri_tekst(&o, "orgnr")? {
        Some(Some(s)) => Some(normaliser::orgnr(&s)?),
        _ => None,
    };
    let mut tx = t.db.begin().await?;
    let id = opprett(&mut tx, &navn, orgnr.as_deref(), false, Some(inn.person_id)).await?;
    tx.commit().await?;
    let mut c = t.db.acquire().await?;
    Ok(Json(hent_firma(&mut c, &inn, id).await?))
}

pub async fn endre(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    inn.krev_super()?;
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
                inn.krev_bekreftet()?;
                if navn0 == FIRMA {
                    return Err(Feil::bad("KODE15 AS kan ikke deaktiveres"));
                }
                let aktive: i64 = sqlx::query_scalar(
                    "select count(*) from tilknytning k join person p on p.id = k.person_id \
                     where k.firma_id = $1 and p.aktiv",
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

    if let Some(v) = o.get("grupper") {
        let ider = id_liste(v, "Grupper må være en liste med tall")?;
        let for_: Vec<i64> = sqlx::query_scalar(
            "select gruppe_id from gruppe_firma where firma_id = $1 order by gruppe_id",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        if ider != for_ {
            let kjente: i64 = sqlx::query_scalar("select count(*) from gruppe where id = any($1)")
                .bind(&ider)
                .fetch_one(&mut *tx)
                .await?;
            if kjente as usize != ider.len() {
                return Err(Feil::bad("Ukjent gruppe"));
            }
            sqlx::query("delete from gruppe_firma where firma_id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("insert into gruppe_firma (gruppe_id, firma_id) select unnest($2::bigint[]), $1")
                .bind(id)
                .bind(&ider)
                .execute(&mut *tx)
                .await?;
            felter.push("grupper");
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
            Some(id),
            Some(json!({ "felter": felter })),
        )
        .await?;
    }
    let svar = hent_firma(&mut tx, &inn, id).await?;
    tx.commit().await?;
    Ok(Json(svar))
}
