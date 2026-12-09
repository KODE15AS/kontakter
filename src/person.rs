//! Personer: liste med søk og filter, ny, rediger og personkortet.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Extension, Path, Query, State};
use axum::Json;
use serde_json::{json, Map, Value};
use sqlx::PgConnection;

use crate::feil::{id_fra, Feil};
use crate::firma::{json_fra, objekt, opprett as opprett_firma, valgfri_bool};
use crate::innlogging::{Innlogget, FIRMA};
use crate::{hendelse, normaliser, Tilstand};

pub const ROLLER: [&str; 6] = ["admin", "ansatt", "student", "leietager", "leverandør", "gjest"];

/// Krok til steg 4: når en person deaktiveres, avsluttes alle løpende adganger
/// (sluttiden settes til nå).
pub async fn avslutt_adgang(conn: &mut PgConnection, person_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update person_adgang set gyldig_til = now() \
         where person_id = $1 and (gyldig_til is null or gyldig_til > now())",
    )
    .bind(person_id)
    .execute(conn)
    .await?;
    Ok(())
}

fn roller_fra(o: &Map<String, Value>) -> Result<Option<Vec<String>>, Feil> {
    let Some(v) = o.get("roller") else {
        return Ok(None);
    };
    let Value::Array(liste) = v else {
        return Err(Feil::bad("Roller må være en liste"));
    };
    let mut ut: Vec<String> = Vec::new();
    for r in liste {
        let Value::String(s) = r else {
            return Err(Feil::bad("Roller må være en liste med tekst"));
        };
        let s = s.trim().to_lowercase();
        if !ROLLER.contains(&s.as_str()) {
            return Err(Feil::bad(format!("Ukjent rolle: {s}")));
        }
        if !ut.contains(&s) {
            ut.push(s);
        }
    }
    ut.sort();
    Ok(Some(ut))
}

async fn mobil_ledig(conn: &mut PgConnection, mobil: &str, unntatt: Option<i64>) -> Result<(), Feil> {
    let finnes: bool = sqlx::query_scalar(
        "select exists (select 1 from person where mobil = $1 and id <> coalesce($2, 0))",
    )
    .bind(mobil)
    .bind(unntatt)
    .fetch_one(conn)
    .await?;
    if finnes {
        Err(Feil::bad("Mobilnummeret er alt registrert på en annen person"))
    } else {
        Ok(())
    }
}

async fn epost_ledig(conn: &mut PgConnection, epost: &str, unntatt: Option<i64>) -> Result<(), Feil> {
    let finnes: bool = sqlx::query_scalar(
        "select exists (select 1 from person where epost = $1 and id <> coalesce($2, 0))",
    )
    .bind(epost)
    .bind(unntatt)
    .fetch_one(conn)
    .await?;
    if finnes {
        Err(Feil::bad("E-postadressen er alt registrert på en annen person"))
    } else {
        Ok(())
    }
}

fn mobil_felt(o: &Map<String, Value>) -> Result<Option<Option<String>>, Feil> {
    normaliser::valgfri_tekst(o, "mobil")?
        .map(|v| v.map(|s| normaliser::mobil(&s)).transpose())
        .transpose()
}

fn epost_felt(o: &Map<String, Value>) -> Result<Option<Option<String>>, Feil> {
    normaliser::valgfri_tekst(o, "epost")?
        .map(|v| v.map(|s| normaliser::epost(&s)).transpose())
        .transpose()
}

// --- Lesing --------------------------------------------------------------------

const PERSON_JSON: &str = "json_build_object('id', p.id, 'navn', p.navn, 'mobil', p.mobil, 'epost', p.epost, \
    'mobil_bekreftet', p.mobil_bekreftet, 'epost_bekreftet', p.epost_bekreftet, 'aktiv', p.aktiv, \
    'firma_id', p.firma_id, \
    'firma', json_build_object('id', f.id, 'navn', f.navn, 'orgnr', f.orgnr, 'aktiv', f.aktiv), \
    'roller', coalesce((select json_agg(x.rolle order by x.rolle) from person_rolle x where x.person_id = p.id), '[]'::json), \
    'adgang_utloper_i_dag', (select min(a.gyldig_til) from person_adgang a where a.person_id = p.id \
        and a.gyldig_til > now() and a.gyldig_til < ((date_trunc('day', now() at time zone 'Europe/Oslo') + interval '1 day') at time zone 'Europe/Oslo')), \
    'opprettet', p.opprettet, 'endret', p.endret)";

fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

pub async fn liste(
    State(t): State<Tilstand>,
    Query(sp): Query<HashMap<String, String>>,
) -> Result<Json<Value>, Feil> {
    let inaktive = sp.get("inaktive").map(|v| v == "1").unwrap_or(false);
    let utloper_i_dag = sp.get("utloper_i_dag").map(|v| v == "1").unwrap_or(false);
    let firma: Option<i64> = match sp.get("firma").filter(|v| !v.is_empty()) {
        Some(v) => Some(v.parse().map_err(|_| Feil::bad("Firma må være et tall"))?),
        None => None,
    };
    let rolle = sp.get("rolle").filter(|v| !v.is_empty()).cloned();
    let (q, q_mobil) = match sp.get("q").map(|s| s.trim()).filter(|s| !s.is_empty()) {
        Some(s) => {
            let uten: String = s.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
            (Some(format!("%{}%", escape_like(s))), Some(format!("%{}%", escape_like(&uten))))
        }
        None => (None, None),
    };
    let tekst: String = sqlx::query_scalar(&format!(
        "select coalesce(json_agg(r.j order by lower(r.navn), r.id), '[]'::json)::text from ( \
           select p.id, p.navn, {PERSON_JSON} as j \
           from person p join firma f on f.id = p.firma_id \
           where ($1 or p.aktiv) \
             and ($2::bigint is null or p.firma_id = $2) \
             and ($3::text is null or exists (select 1 from person_rolle x where x.person_id = p.id and x.rolle = $3)) \
             and ($4::text is null or p.navn ilike $4 or p.epost ilike $4 or f.navn ilike $4 or p.mobil ilike $5) \
             and (not $6 or exists (select 1 from person_adgang a where a.person_id = p.id \
                  and a.gyldig_til > now() \
                  and a.gyldig_til < ((date_trunc('day', now() at time zone 'Europe/Oslo') + interval '1 day') at time zone 'Europe/Oslo'))) \
         ) r"
    ))
    .bind(inaktive)
    .bind(firma)
    .bind(rolle)
    .bind(q)
    .bind(q_mobil)
    .bind(utloper_i_dag)
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json_fra(tekst)))
}

async fn person_json(conn: &mut PgConnection, id: i64) -> Result<Value, Feil> {
    let tekst: Option<String> = sqlx::query_scalar(&format!(
        "select {PERSON_JSON}::text from person p join firma f on f.id = p.firma_id where p.id = $1"
    ))
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    tekst.map(json_fra).ok_or_else(Feil::ikke_funnet)
}

/// Personkortet: personen, firmaet, rollene, adgangene (også utløpte) og
/// invitasjonene.
async fn kort(conn: &mut PgConnection, id: i64) -> Result<Value, Feil> {
    let mut p = person_json(&mut *conn, id).await?;
    let adgang: String = sqlx::query_scalar(
        "select coalesce(json_agg(r order by r.lopende desc, r.gitt desc, r.id desc), '[]'::json)::text from ( \
           select a.id, a.gruppe, g.navn as gruppe_navn, a.gyldig_til, a.gitt, a.gitt_av, \
                  (a.gyldig_til is null or a.gyldig_til > now()) as lopende \
           from person_adgang a join adgangsgruppe g on g.slug = a.gruppe where a.person_id = $1) r",
    )
    .bind(id)
    .fetch_one(&mut *conn)
    .await?;
    let invitasjoner: String = sqlx::query_scalar(
        "select coalesce(json_agg(r order by r.tid desc, r.id desc), '[]'::json)::text from ( \
           select id, tid, status, melding, sendt_av from invitasjon where person_id = $1) r",
    )
    .bind(id)
    .fetch_one(&mut *conn)
    .await?;
    if let Value::Object(o) = &mut p {
        o.insert("adgang".into(), json_fra(adgang));
        o.insert("invitasjoner".into(), json_fra(invitasjoner));
    }
    Ok(p)
}

pub async fn hent(State(t): State<Tilstand>, Path(id): Path<String>) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let mut c = t.db.acquire().await?;
    Ok(Json(kort(&mut c, id).await?))
}

// --- Ny ------------------------------------------------------------------------

async fn aktivt_firma(conn: &mut PgConnection, id: i64) -> Result<(), Feil> {
    let aktiv: Option<bool> = sqlx::query_scalar("select aktiv from firma where id = $1")
        .bind(id)
        .fetch_optional(conn)
        .await?;
    match aktiv {
        None => Err(Feil::bad("Firmaet finnes ikke")),
        Some(false) => Err(Feil::bad("Firmaet er deaktivert")),
        Some(true) => Ok(()),
    }
}

pub async fn ny(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let o = objekt(&kropp)?;
    let navn = normaliser::krev_navn(&o)?;

    let firma_id = match o.get("firma_id") {
        None | Some(Value::Null) => None,
        Some(Value::Number(n)) => Some(n.as_i64().ok_or_else(|| Feil::bad("Firma må være et tall"))?),
        Some(_) => return Err(Feil::bad("Firma må være et tall")),
    };
    let nytt_firma = match o.get("nytt_firma") {
        None | Some(Value::Null) => None,
        Some(Value::Object(f)) => {
            let fnavn = normaliser::krev_navn(f)?;
            let orgnr = match normaliser::valgfri_tekst(f, "orgnr")? {
                Some(Some(s)) => Some(normaliser::orgnr(&s)?),
                _ => None,
            };
            Some((fnavn, orgnr))
        }
        Some(_) => return Err(Feil::ugyldig()),
    };
    let privat = valgfri_bool(&o, "privatperson")?.unwrap_or(false);
    let antall = firma_id.is_some() as u8 + nytt_firma.is_some() as u8 + privat as u8;
    if antall == 0 {
        return Err(Feil::bad("Personen må høre til et firma"));
    }
    if antall > 1 {
        return Err(Feil::bad("Velg bare ett av firma, nytt firma og privatperson"));
    }

    let mobil = mobil_felt(&o)?.flatten();
    let epost = epost_felt(&o)?.flatten();
    if mobil.is_none() && epost.is_none() {
        return Err(Feil::bad("Mobil eller e-post må være satt"));
    }
    let roller = roller_fra(&o)?.unwrap_or_default();

    let mut tx = t.db.begin().await?;
    if let Some(m) = &mobil {
        mobil_ledig(&mut tx, m, None).await?;
    }
    if let Some(e) = &epost {
        epost_ledig(&mut tx, e, None).await?;
    }
    let firma = if let Some(id) = firma_id {
        aktivt_firma(&mut tx, id).await?;
        id
    } else if let Some((fnavn, orgnr)) = nytt_firma {
        opprett_firma(&mut tx, &fnavn, orgnr.as_deref(), inn.person_id).await?
    } else {
        opprett_firma(&mut tx, &navn, None, inn.person_id).await?
    };

    let id: i64 = sqlx::query_scalar(
        "insert into person (navn, firma_id, mobil, epost) values ($1, $2, $3, $4) returning id",
    )
    .bind(&navn)
    .bind(firma)
    .bind(&mobil)
    .bind(&epost)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("insert into person_rolle (person_id, rolle) select $1, unnest($2::text[])")
        .bind(id)
        .bind(&roller)
        .execute(&mut *tx)
        .await?;
    hendelse::skriv(
        &mut *tx,
        Some(inn.person_id),
        "person.opprettet",
        Some(&format!("person:{id}")),
        Some(json!({ "firma_id": firma, "roller": roller })),
    )
    .await?;
    let svar = person_json(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(svar))
}

// --- Endre ---------------------------------------------------------------------

pub async fn endre(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let o = objekt(&kropp)?;

    let mut tx = t.db.begin().await?;
    let rad: Option<(String, Option<String>, Option<String>, bool, String)> = sqlx::query_as(
        "select p.navn, p.mobil, p.epost, p.aktiv, f.navn from person p \
         join firma f on f.id = p.firma_id where p.id = $1 for update of p",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let (navn0, mobil0, epost0, aktiv0, firma_navn) = rad.ok_or_else(Feil::ikke_funnet)?;
    let roller0: Vec<String> =
        sqlx::query_scalar("select rolle from person_rolle where person_id = $1 order by rolle")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;

    let mut felter: Vec<&str> = Vec::new();

    let mut navn = navn0.clone();
    if o.contains_key("navn") {
        let n = normaliser::krev_navn(&o)?;
        if n != navn0 {
            navn = n;
            felter.push("navn");
        }
    }

    let mut mobil = mobil0.clone();
    let mut mobil_bekreftet_nullstilles = false;
    if let Some(v) = mobil_felt(&o)? {
        if v != mobil0 {
            if let Some(m) = &v {
                mobil_ledig(&mut tx, m, Some(id)).await?;
            }
            mobil = v;
            mobil_bekreftet_nullstilles = true;
            felter.push("mobil");
        }
    }
    let mut epost = epost0.clone();
    let mut epost_bekreftet_nullstilles = false;
    if let Some(v) = epost_felt(&o)? {
        if v != epost0 {
            if let Some(e) = &v {
                epost_ledig(&mut tx, e, Some(id)).await?;
            }
            epost = v;
            epost_bekreftet_nullstilles = true;
            felter.push("epost");
        }
    }
    if mobil.is_none() && epost.is_none() {
        return Err(Feil::bad("Mobil eller e-post må være satt"));
    }

    let mut roller = roller0.clone();
    if let Some(r) = roller_fra(&o)? {
        if r != roller0 {
            roller = r;
            felter.push("roller");
        }
    }
    let mut aktiv = aktiv0;
    let mut aktiv_endret = false;
    if let Some(a) = valgfri_bool(&o, "aktiv")? {
        if a != aktiv0 {
            aktiv = a;
            aktiv_endret = true;
        }
    }

    // Admin kan ikke stenge seg selv ute, og siste aktive admin er beskyttet.
    let var_admin = roller0.iter().any(|r| r == "admin");
    let er_admin = roller.iter().any(|r| r == "admin");
    if id == inn.person_id {
        if !aktiv {
            return Err(Feil::bad("Du kan ikke deaktivere deg selv"));
        }
        if var_admin && !er_admin {
            return Err(Feil::bad("Du kan ikke ta fra deg selv rollen admin"));
        }
    }
    if aktiv0 && var_admin && firma_navn == FIRMA && (!aktiv || !er_admin) {
        let andre: i64 = sqlx::query_scalar(
            "select count(*) from person p join firma f on f.id = p.firma_id \
             join person_rolle r on r.person_id = p.id and r.rolle = 'admin' \
             where p.aktiv and f.aktiv and f.navn = $1 and p.id <> $2",
        )
        .bind(FIRMA)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if andre == 0 {
            return Err(Feil::bad("Den siste aktive admin i KODE15 AS kan ikke fjernes"));
        }
    }

    if !felter.is_empty() || aktiv_endret {
        sqlx::query(
            "update person set navn = $2, mobil = $3, epost = $4, aktiv = $5, \
               mobil_bekreftet = case when $6 then false else mobil_bekreftet end, \
               epost_bekreftet = case when $7 then false else epost_bekreftet end, \
               endret = now() where id = $1",
        )
        .bind(id)
        .bind(&navn)
        .bind(&mobil)
        .bind(&epost)
        .bind(aktiv)
        .bind(mobil_bekreftet_nullstilles)
        .bind(epost_bekreftet_nullstilles)
        .execute(&mut *tx)
        .await?;
        if roller != roller0 {
            sqlx::query("delete from person_rolle where person_id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("insert into person_rolle (person_id, rolle) select $1, unnest($2::text[])")
                .bind(id)
                .bind(&roller)
                .execute(&mut *tx)
                .await?;
        }
        let gjelder = format!("person:{id}");
        if !felter.is_empty() {
            hendelse::skriv(
                &mut *tx,
                Some(inn.person_id),
                "person.endret",
                Some(&gjelder),
                Some(json!({ "felter": felter })),
            )
            .await?;
        }
        if aktiv_endret {
            if !aktiv {
                avslutt_adgang(&mut tx, id).await?;
            }
            hendelse::skriv(
                &mut *tx,
                Some(inn.person_id),
                if aktiv { "person.aktivert" } else { "person.deaktivert" },
                Some(&gjelder),
                None,
            )
            .await?;
        }
    }
    let svar = kort(&mut tx, id).await?;
    tx.commit().await?;
    // Nøkkel får beskjed ved endret rolle, mobil eller aktiv, ikke ved navn og e-post.
    if felter.contains(&"roller") || felter.contains(&"mobil") || aktiv_endret {
        t.meld_endret(id);
    }
    Ok(Json(svar))
}
