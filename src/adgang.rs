//! Adgang med sluttid: hurtigvalgene, gi, forleng og avslutt.

use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::Json;
use chrono::{DateTime, Duration, Months, NaiveTime, Utc};
use chrono_tz::Europe::Oslo;
use serde_json::{json, Value};
use sqlx::PgConnection;

use crate::feil::{id_fra, Feil};
use crate::firma::{json_fra, objekt};
use crate::innlogging::Innlogget;
use crate::{hendelse, Tilstand};

const SLUTTID_KREVES: &str = "Gjest og leverandør må ha en sluttid";

const ADGANG_JSON: &str = "json_build_object('id', id, 'person_id', person_id, 'gruppe', gruppe, \
    'gyldig_til', gyldig_til, 'gitt', gitt)::text";

/// Regner ut `gyldig_til` for et hurtigvalg, fra `na`. `None` betyr uten sluttid.
/// «Ut dagen» er kl. 23.59 norsk tid; er den alt passert (23.59.xx), gjelder
/// 23.59 neste dag. «1 måned» er en kalendermåned i norsk tid (31. januar
/// gir siste dag i februar). «Tid» må ligge fram i tid.
pub fn beregn(
    valg: &str,
    na: DateTime<Utc>,
    tid: Option<DateTime<Utc>>,
) -> Result<Option<DateTime<Utc>>, Feil> {
    match valg {
        "1t" => Ok(Some(na + Duration::hours(1))),
        "4t" => Ok(Some(na + Duration::hours(4))),
        "ut-dagen" | "dag" => {
            let lokal = na.with_timezone(&Oslo);
            let slutt = |dato: chrono::NaiveDate| {
                dato.and_time(NaiveTime::from_hms_opt(23, 59, 0).unwrap())
                    .and_local_timezone(Oslo)
                    .single()
                    .map(|d| d.with_timezone(&Utc))
            };
            let mut ut = slutt(lokal.date_naive()).ok_or_else(Feil::ugyldig)?;
            if ut <= na {
                ut = slutt(lokal.date_naive().succ_opt().ok_or_else(Feil::ugyldig)?)
                    .ok_or_else(Feil::ugyldig)?;
            }
            Ok(Some(ut))
        }
        "1u" | "uke" => Ok(Some(na + Duration::days(7))),
        "1m" | "mnd" => {
            let ut = na
                .with_timezone(&Oslo)
                .checked_add_months(Months::new(1))
                .ok_or_else(Feil::ugyldig)?;
            Ok(Some(ut.with_timezone(&Utc)))
        }
        "uten" => Ok(None),
        "tid" => {
            let t = tid.ok_or_else(|| Feil::bad("Tidspunktet mangler"))?;
            if t <= na {
                return Err(Feil::bad("Tidspunktet må ligge fram i tid"));
            }
            Ok(Some(t))
        }
        _ => Err(Feil::bad("Ukjent valg")),
    }
}

fn valg_fra(o: &serde_json::Map<String, Value>) -> Result<(String, Option<DateTime<Utc>>), Feil> {
    let valg = o
        .get("valg")
        .and_then(Value::as_str)
        .ok_or_else(|| Feil::bad("Valg mangler"))?
        .to_string();
    let tid = match o.get("gyldig_til").or_else(|| o.get("tid")) {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(
            DateTime::parse_from_rfc3339(s)
                .map_err(|_| Feil::bad("Tidspunktet er ikke gyldig"))?
                .with_timezone(&Utc),
        ),
        Some(_) => return Err(Feil::bad("Tidspunktet er ikke gyldig")),
    };
    Ok((valg, tid))
}

async fn krever_sluttid(conn: &mut PgConnection, person_id: i64) -> Result<bool, Feil> {
    Ok(sqlx::query_scalar(
        "select exists (select 1 from person_rolle where person_id = $1 and rolle in ('gjest', 'leverandør'))",
    )
    .bind(person_id)
    .fetch_one(conn)
    .await?)
}

async fn ror_person(conn: &mut PgConnection, person_id: i64) -> Result<(), Feil> {
    sqlx::query("update person set endret = now() where id = $1")
        .bind(person_id)
        .execute(conn)
        .await?;
    Ok(())
}

/// `POST api/personer/{id}/adgang`: gir adgang, eller forlenger den som løper i
/// samme gruppe.
pub async fn gi(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let person_id = id_fra(&id)?;
    let o = objekt(&kropp)?;
    let slug = o
        .get("adgangsgruppe")
        .or_else(|| o.get("gruppe"))
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| Feil::bad("Adgangsgruppen mangler"))?;
    let (valg, tid) = valg_fra(&o)?;

    let mut tx = t.db.begin().await?;
    let aktiv: Option<bool> = sqlx::query_scalar("select aktiv from person where id = $1 for update")
        .bind(person_id)
        .fetch_optional(&mut *tx)
        .await?;
    match aktiv {
        None => return Err(Feil::ikke_funnet()),
        Some(false) => return Err(Feil::bad("Personen er deaktivert")),
        Some(true) => {}
    }
    let finnes: bool = sqlx::query_scalar("select exists (select 1 from adgangsgruppe where slug = $1)")
        .bind(&slug)
        .fetch_one(&mut *tx)
        .await?;
    if !finnes {
        return Err(Feil::bad("Adgangsgruppen finnes ikke"));
    }
    let na = Utc::now();
    let gyldig_til = beregn(&valg, na, tid)?;
    if gyldig_til.is_none() && krever_sluttid(&mut tx, person_id).await? {
        return Err(Feil::bad(SLUTTID_KREVES));
    }

    let lopende: Option<i64> = sqlx::query_scalar(
        "select id from person_adgang where person_id = $1 and gruppe = $2 \
         and (gyldig_til is null or gyldig_til > $3) order by id desc limit 1 for update",
    )
    .bind(person_id)
    .bind(&slug)
    .bind(na)
    .fetch_optional(&mut *tx)
    .await?;

    let (tekst, hva): (String, &str) = if let Some(aid) = lopende {
        let r = sqlx::query_scalar(&format!(
            "update person_adgang set gyldig_til = $2 where id = $1 returning {ADGANG_JSON}"
        ))
        .bind(aid)
        .bind(gyldig_til)
        .fetch_one(&mut *tx)
        .await?;
        (r, "adgang.forlenget")
    } else {
        let r = sqlx::query_scalar(&format!(
            "insert into person_adgang (person_id, gruppe, gyldig_til, gitt_av, gitt) \
             values ($1, $2, $3, $4, $5) returning {ADGANG_JSON}"
        ))
        .bind(person_id)
        .bind(&slug)
        .bind(gyldig_til)
        .bind(inn.person_id)
        .bind(na)
        .fetch_one(&mut *tx)
        .await?;
        (r, "adgang.gitt")
    };
    let svar = json_fra(tekst);
    hendelse::skriv(
        &mut *tx,
        Some(inn.person_id),
        hva,
        Some(&format!("person:{person_id}")),
        Some(json!({ "adgang_id": svar["id"], "gruppe": slug, "valg": valg, "gyldig_til": svar["gyldig_til"] })),
    )
    .await?;
    ror_person(&mut tx, person_id).await?;
    tx.commit().await?;
    t.meld_endret(person_id);
    Ok(Json(svar))
}

/// Låser en adgang og sjekker at den løper. Gir (person_id, gruppe).
async fn lopende_adgang(conn: &mut PgConnection, id: i64, na: DateTime<Utc>) -> Result<(i64, String), Feil> {
    let rad: Option<(i64, String, Option<DateTime<Utc>>)> = sqlx::query_as(
        "select person_id, gruppe, gyldig_til from person_adgang where id = $1 for update",
    )
    .bind(id)
    .fetch_optional(conn)
    .await?;
    let (person_id, gruppe, til) = rad.ok_or_else(Feil::ikke_funnet)?;
    if matches!(til, Some(t) if t <= na) {
        return Err(Feil::bad("Adgangen er utløpt. Gi den på nytt"));
    }
    Ok((person_id, gruppe))
}

/// `POST api/adgang/{id}/forleng`: ny sluttid regnet fra nå.
pub async fn forleng(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let o = objekt(&kropp)?;
    let (valg, tid) = valg_fra(&o)?;
    let na = Utc::now();
    let gyldig_til = beregn(&valg, na, tid)?;

    let mut tx = t.db.begin().await?;
    let (person_id, gruppe) = lopende_adgang(&mut tx, id, na).await?;
    if gyldig_til.is_none() && krever_sluttid(&mut tx, person_id).await? {
        return Err(Feil::bad(SLUTTID_KREVES));
    }
    let tekst: String = sqlx::query_scalar(&format!(
        "update person_adgang set gyldig_til = $2 where id = $1 returning {ADGANG_JSON}"
    ))
    .bind(id)
    .bind(gyldig_til)
    .fetch_one(&mut *tx)
    .await?;
    let svar = json_fra(tekst);
    hendelse::skriv(
        &mut *tx,
        Some(inn.person_id),
        "adgang.forlenget",
        Some(&format!("person:{person_id}")),
        Some(json!({ "adgang_id": id, "gruppe": gruppe, "valg": valg, "gyldig_til": svar["gyldig_til"] })),
    )
    .await?;
    ror_person(&mut tx, person_id).await?;
    tx.commit().await?;
    t.meld_endret(person_id);
    Ok(Json(svar))
}

/// `POST api/adgang/{id}/avslutt`: sluttiden settes til nå.
pub async fn avslutt(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let na = Utc::now();
    let mut tx = t.db.begin().await?;
    let (person_id, gruppe) = lopende_adgang(&mut tx, id, na).await?;
    let tekst: String = sqlx::query_scalar(&format!(
        "update person_adgang set gyldig_til = $2 where id = $1 returning {ADGANG_JSON}"
    ))
    .bind(id)
    .bind(na)
    .fetch_one(&mut *tx)
    .await?;
    let svar = json_fra(tekst);
    hendelse::skriv(
        &mut *tx,
        Some(inn.person_id),
        "adgang.avsluttet",
        Some(&format!("person:{person_id}")),
        Some(json!({ "adgang_id": id, "gruppe": gruppe })),
    )
    .await?;
    ror_person(&mut tx, person_id).await?;
    tx.commit().await?;
    t.meld_endret(person_id);
    Ok(Json(svar))
}
