//! Tildelinger: en person får en rolle i ett firma, med sluttid. Gi, endre
//! (tidligere eller senere), avslutt og angre.

use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::Json;
use chrono::{DateTime, Duration, Months, NaiveTime, Utc};
use chrono_tz::Europe::Oslo;
use serde_json::{json, Map, Value};
use sqlx::PgConnection;

use crate::feil::{id_fra, Feil};
use crate::firma::{json_fra, objekt, valgfri_id};
use crate::tilgang::{self, Innlogget};
use crate::{hendelse, Tilstand};

/// Hvor lenge en ny tildeling kan angres (slettes) av den som ga den.
const ANGRE_SEKUNDER: i64 = 120;

pub const TILDELING_JSON: &str = "json_build_object('id', t.id, 'person_id', t.person_id, \
    'firma_id', t.firma_id, 'firma_navn', f.navn, 'rolle_id', t.rolle_id, 'rolle_slug', r.slug, \
    'rolle_navn', r.navn, 'krever_sluttid', r.krever_sluttid, 'gyldig_til', t.gyldig_til, \
    'gitt', t.gitt, 'gitt_av', t.gitt_av, \
    'lopende', (t.gyldig_til is null or t.gyldig_til > now()))";

const TILDELING_FRA: &str =
    "from tildeling t join rolle r on r.id = t.rolle_id join firma f on f.id = t.firma_id";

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

/// Valget og et eget tidspunkt fra forespørselen.
pub fn valg_fra(o: &Map<String, Value>) -> Result<(String, Option<DateTime<Utc>>), Feil> {
    let valg = o
        .get("valg")
        .and_then(Value::as_str)
        .ok_or_else(|| Feil::bad("Velg hvor lenge"))?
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

async fn tildeling_json(conn: &mut PgConnection, id: i64) -> Result<Value, Feil> {
    let tekst: Option<String> = sqlx::query_scalar(&format!(
        "select {TILDELING_JSON}::text {TILDELING_FRA} where t.id = $1"
    ))
    .bind(id)
    .fetch_optional(conn)
    .await?;
    tekst.map(json_fra).ok_or_else(Feil::ikke_funnet)
}

async fn ror_person(conn: &mut PgConnection, person_id: i64) -> Result<(), Feil> {
    sqlx::query("update person set endret = now() where id = $1")
        .bind(person_id)
        .execute(conn)
        .await?;
    Ok(())
}

/// Resultatet av å gi en rolle: tildelingen, om den er ny, og sluttiden før
/// (når en løpende tildeling fikk ny sluttid).
pub struct Gitt {
    pub tildeling: Value,
    pub ny: bool,
    pub forrige: Option<Option<DateTime<Utc>>>,
    pub fiken: bool,
}

/// Gir rollen i transaksjonen. Sjekker personen, firmaet, tilknytningen, at
/// den innloggede kan gi rollen, og sluttiden. En løpende tildeling av samme
/// rolle i samme firma får ny sluttid i stedet for en ny rad.
pub async fn gi_i(
    conn: &mut PgConnection,
    inn: &Innlogget,
    person_id: i64,
    firma_id: i64,
    rolle_id: i64,
    valg: &str,
    tid: Option<DateTime<Utc>>,
) -> Result<Gitt, Feil> {
    let aktiv: Option<bool> = sqlx::query_scalar("select aktiv from person where id = $1 for update")
        .bind(person_id)
        .fetch_optional(&mut *conn)
        .await?;
    match aktiv {
        None => return Err(Feil::ikke_funnet()),
        Some(false) => return Err(Feil::bad("Personen er deaktivert")),
        Some(true) => {}
    }
    let firma_aktiv: Option<bool> = sqlx::query_scalar("select aktiv from firma where id = $1")
        .bind(firma_id)
        .fetch_optional(&mut *conn)
        .await?;
    match firma_aktiv {
        None => return Err(Feil::bad("Firmaet finnes ikke")),
        Some(false) => return Err(Feil::bad("Firmaet er deaktivert")),
        Some(true) => {}
    }
    inn.krev_firma(firma_id)?;
    let tilknyttet: bool = sqlx::query_scalar(
        "select exists (select 1 from tilknytning where person_id = $1 and firma_id = $2)",
    )
    .bind(person_id)
    .bind(firma_id)
    .fetch_one(&mut *conn)
    .await?;
    if !tilknyttet {
        return Err(Feil::bad("Personen hører ikke til firmaet"));
    }
    let rolle: Option<(bool, bool)> =
        sqlx::query_as("select krever_sluttid, fiken from rolle where id = $1")
            .bind(rolle_id)
            .fetch_optional(&mut *conn)
            .await?;
    let (krever_sluttid, fiken) = rolle.ok_or_else(|| Feil::bad("Rollen finnes ikke"))?;
    if !tilgang::kan_gi(&mut *conn, inn, firma_id, rolle_id).await? {
        return Err(Feil::forbudt("Du kan ikke gi denne rollen i dette firmaet"));
    }
    bekreftet_for_super(&mut *conn, inn, rolle_id).await?;
    let na = Utc::now();
    let gyldig_til = beregn(valg, na, tid)?;
    if gyldig_til.is_none() && krever_sluttid {
        return Err(Feil::bad("Denne rollen må ha en sluttid"));
    }

    let lopende: Option<(i64, Option<DateTime<Utc>>)> = sqlx::query_as(
        "select id, gyldig_til from tildeling where person_id = $1 and firma_id = $2 and rolle_id = $3 \
         and (gyldig_til is null or gyldig_til > $4) order by id desc limit 1 for update",
    )
    .bind(person_id)
    .bind(firma_id)
    .bind(rolle_id)
    .bind(na)
    .fetch_optional(&mut *conn)
    .await?;

    let (id, ny, forrige) = if let Some((tid_id, gammel)) = lopende {
        sqlx::query("update tildeling set gyldig_til = $2 where id = $1")
            .bind(tid_id)
            .bind(gyldig_til)
            .execute(&mut *conn)
            .await?;
        (tid_id, false, Some(gammel))
    } else {
        let id: i64 = sqlx::query_scalar(
            "insert into tildeling (person_id, firma_id, rolle_id, gyldig_til, gitt_av, gitt) \
             values ($1, $2, $3, $4, $5, $6) returning id",
        )
        .bind(person_id)
        .bind(firma_id)
        .bind(rolle_id)
        .bind(gyldig_til)
        .bind(inn.person_id)
        .bind(na)
        .fetch_one(&mut *conn)
        .await?;
        (id, true, None)
    };
    hendelse::skriv(
        &mut *conn,
        Some(inn.person_id),
        if ny { "tildeling.gitt" } else { "tildeling.endret" },
        Some(&format!("person:{person_id}")),
        Some(firma_id),
        Some(json!({ "tildeling_id": id, "rolle_id": rolle_id, "valg": valg,
            "gyldig_til": gyldig_til.map(|d| d.to_rfc3339()) })),
    )
    .await?;
    ror_person(&mut *conn, person_id).await?;
    let tildeling = tildeling_json(&mut *conn, id).await?;
    Ok(Gitt {
        tildeling,
        ny,
        forrige,
        fiken,
    })
}

pub fn gitt_svar(g: &Gitt) -> Value {
    json!({
        "tildeling": g.tildeling,
        "ny": g.ny,
        "forrige_gyldig_til": g.forrige.map(|f| f.map(|d| d.to_rfc3339())),
    })
}

/// `POST api/tildelinger` med `person_id`, `firma_id`, `rolle_id`, `valg` og
/// eventuelt `gyldig_til`.
pub async fn gi(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let o = objekt(&kropp)?;
    let person_id = valgfri_id(&o, "person_id", "Personen mangler")?.ok_or_else(|| Feil::bad("Personen mangler"))?;
    let firma_id = valgfri_id(&o, "firma_id", "Velg firma")?.ok_or_else(|| Feil::bad("Velg firma"))?;
    let rolle_id = valgfri_id(&o, "rolle_id", "Velg rolle")?.ok_or_else(|| Feil::bad("Velg rolle"))?;
    let (valg, tid) = valg_fra(&o)?;
    let mut tx = t.db.begin().await?;
    let g = gi_i(&mut tx, &inn, person_id, firma_id, rolle_id, &valg, tid).await?;
    tx.commit().await?;
    if g.fiken {
        t.vekk_fiken();
    }
    Ok(Json(gitt_svar(&g)))
}

/// Låser tildelingen og sjekker at den innloggede kan endre den.
/// Gir (person_id, firma_id, rolle_id, gyldig_til, gitt, gitt_av).
async fn last_tildeling(
    conn: &mut PgConnection,
    inn: &Innlogget,
    id: i64,
) -> Result<(i64, i64, i64, Option<DateTime<Utc>>, DateTime<Utc>, Option<i64>), Feil> {
    let rad: Option<(i64, i64, i64, Option<DateTime<Utc>>, DateTime<Utc>, Option<i64>)> = sqlx::query_as(
        "select person_id, firma_id, rolle_id, gyldig_til, gitt, gitt_av from tildeling where id = $1 for update",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    let rad = rad.ok_or_else(Feil::ikke_funnet)?;
    if !inn.kan_firma(rad.1) {
        return Err(Feil::ikke_funnet());
    }
    if !tilgang::kan_gi(&mut *conn, inn, rad.1, rad.2).await? {
        return Err(Feil::forbudt("Du kan ikke endre denne rollen i dette firmaet"));
    }
    bekreftet_for_super(&mut *conn, inn, rad.2).await?;
    Ok(rad)
}

/// Å gi, endre eller ta super admin krever bekreftet innlogging.
async fn bekreftet_for_super(conn: &mut PgConnection, inn: &Innlogget, rolle_id: i64) -> Result<(), Feil> {
    let super_rolle: bool = sqlx::query_scalar(
        "select exists (select 1 from rolle_rettighet where rolle_id = $1 and rettighet = 'kontakter:alt')",
    )
    .bind(rolle_id)
    .fetch_one(&mut *conn)
    .await?;
    if super_rolle {
        inn.krev_bekreftet()?;
    }
    Ok(())
}

/// En tildeling som gir `kontakter:…`, kan ikke avsluttes av personen selv,
/// og den siste super admin kan ikke miste rollen.
async fn vern(
    conn: &mut PgConnection,
    inn: &Innlogget,
    tildeling_id: i64,
    person_id: i64,
    rolle_id: i64,
) -> Result<(), Feil> {
    let rettigheter: Vec<String> =
        sqlx::query_scalar("select rettighet from rolle_rettighet where rolle_id = $1")
            .bind(rolle_id)
            .fetch_all(&mut *conn)
            .await?;
    let admin = rettigheter.iter().any(|r| r.starts_with("kontakter:"));
    if admin && person_id == inn.person_id {
        return Err(Feil::bad("Du kan ikke avslutte din egen administratorrolle"));
    }
    if rettigheter.iter().any(|r| r == tilgang::ALT)
        && tilgang::andre_super_admin(&mut *conn, Some(tildeling_id), None).await? == 0
    {
        return Err(Feil::bad("Den siste super admin kan ikke miste rollen"));
    }
    Ok(())
}

/// `POST api/tildelinger/{id}/endre`: ny sluttid, tidligere eller senere. Kan
/// også gi en utløpt tildeling ny sluttid.
pub async fn endre(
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
    let (person_id, firma_id, rolle_id, forrige, _, _) = last_tildeling(&mut tx, &inn, id).await?;
    let krever: bool = sqlx::query_scalar("select krever_sluttid from rolle where id = $1")
        .bind(rolle_id)
        .fetch_one(&mut *tx)
        .await?;
    if gyldig_til.is_none() && krever {
        return Err(Feil::bad("Denne rollen må ha en sluttid"));
    }
    sqlx::query("update tildeling set gyldig_til = $2 where id = $1")
        .bind(id)
        .bind(gyldig_til)
        .execute(&mut *tx)
        .await?;
    hendelse::skriv(
        &mut *tx,
        Some(inn.person_id),
        "tildeling.endret",
        Some(&format!("person:{person_id}")),
        Some(firma_id),
        Some(json!({ "tildeling_id": id, "valg": valg, "gyldig_til": gyldig_til.map(|d| d.to_rfc3339()) })),
    )
    .await?;
    ror_person(&mut tx, person_id).await?;
    let svar = tildeling_json(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "tildeling": svar,
        "forrige_gyldig_til": forrige.map(|d| d.to_rfc3339()),
    })))
}

/// `POST api/tildelinger/{id}/avslutt`: sluttiden settes til nå.
pub async fn avslutt(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let na = Utc::now();
    let mut tx = t.db.begin().await?;
    let (person_id, firma_id, rolle_id, forrige, _, _) = last_tildeling(&mut tx, &inn, id).await?;
    if matches!(forrige, Some(t) if t <= na) {
        return Err(Feil::bad("Rollen er alt utløpt"));
    }
    vern(&mut tx, &inn, id, person_id, rolle_id).await?;
    sqlx::query("update tildeling set gyldig_til = $2 where id = $1")
        .bind(id)
        .bind(na)
        .execute(&mut *tx)
        .await?;
    hendelse::skriv(
        &mut *tx,
        Some(inn.person_id),
        "tildeling.avsluttet",
        Some(&format!("person:{person_id}")),
        Some(firma_id),
        Some(json!({ "tildeling_id": id })),
    )
    .await?;
    ror_person(&mut tx, person_id).await?;
    let svar = tildeling_json(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "tildeling": svar,
        "forrige_gyldig_til": forrige.map(|d| d.to_rfc3339()),
    })))
}

/// `POST api/tildelinger/{id}/angre`: sletter en tildeling den innloggede ga
/// for under to minutter siden.
pub async fn angre(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(id): Path<String>,
) -> Result<Json<Value>, Feil> {
    let id = id_fra(&id)?;
    let mut tx = t.db.begin().await?;
    let (person_id, firma_id, rolle_id, _, gitt, gitt_av) = last_tildeling(&mut tx, &inn, id).await?;
    if gitt_av != Some(inn.person_id) || Utc::now() - gitt > Duration::seconds(ANGRE_SEKUNDER) {
        return Err(Feil::bad("Tildelingen kan ikke angres lenger. Avslutt den i stedet."));
    }
    vern(&mut tx, &inn, id, person_id, rolle_id).await?;
    sqlx::query("delete from tildeling where id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    hendelse::skriv(
        &mut *tx,
        Some(inn.person_id),
        "tildeling.angret",
        Some(&format!("person:{person_id}")),
        Some(firma_id),
        Some(json!({ "tildeling_id": id, "rolle_id": rolle_id })),
    )
    .await?;
    ror_person(&mut tx, person_id).await?;
    tx.commit().await?;
    Ok(Json(json!({ "angret": true })))
}

/// Alle løpende tildelinger for personen får sluttid nå (ved deaktivering).
pub async fn avslutt_alle(conn: &mut PgConnection, person_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update tildeling set gyldig_til = now() \
         where person_id = $1 and (gyldig_til is null or gyldig_til > now())",
    )
    .bind(person_id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Tildelingene for personen i firmaene den innloggede ser, løpende først.
pub async fn for_person(
    conn: &mut PgConnection,
    inn: &Innlogget,
    person_id: i64,
) -> Result<Value, Feil> {
    let tekst: String = sqlx::query_scalar(&format!(
        "select coalesce(json_agg(x.j order by x.lopende desc, x.gitt desc, x.id desc), '[]'::json)::text \
         from (select t.id, t.gitt, (t.gyldig_til is null or t.gyldig_til > now()) as lopende, \
                      {TILDELING_JSON} as j \
               {TILDELING_FRA} where t.person_id = $1 and ($2::bigint[] is null or t.firma_id = any($2))) x"
    ))
    .bind(person_id)
    .bind(inn.omfang())
    .fetch_one(conn)
    .await?;
    Ok(json_fra(tekst))
}

/// `GET api/oversikt`: det som løper ut i dag, og tall til startsiden.
pub async fn oversikt(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
) -> Result<Json<Value>, Feil> {
    let omfang = inn.omfang();
    let tekst: String = sqlx::query_scalar(&format!(
        "select json_build_object( \
           'utloper_i_dag', coalesce((select json_agg(x.j order by x.gyldig_til) from ( \
               select t.gyldig_til, ({TILDELING_JSON}::jsonb || jsonb_build_object('person_navn', p.navn)) as j \
               {TILDELING_FRA} join person p on p.id = t.person_id \
               where p.aktiv and t.gyldig_til > now() \
                 and t.gyldig_til < ((date_trunc('day', now() at time zone 'Europe/Oslo') + interval '1 day') at time zone 'Europe/Oslo') \
                 and ($1::bigint[] is null or t.firma_id = any($1))) x), '[]'::json), \
           'personer', (select count(*) from person p where p.aktiv and ($1::bigint[] is null or exists \
               (select 1 from tilknytning k where k.person_id = p.id and k.firma_id = any($1)))), \
           'firmaer', (select count(*) from firma f where f.aktiv and ($1::bigint[] is null or f.id = any($1))), \
           'varsler', (select count(*) from varsel v where v.lost is null \
               and ($1::bigint[] is null or v.firma_id = any($1))))::text"
    ))
    .bind(omfang)
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json_fra(tekst)))
}
