//! Synken med Fiken, gjennom Regnskapssjefen. Kontakter snakker aldri med
//! Fiken selv. Fiken eier firmanavn og organisasjonsnummer; Kontakter eier
//! personene, mobil, e-post og rollene.
//!
//! Én runde: hent alle kontakter, koble eller lag firmaer og personer her,
//! legg personer med en regnskapsrolle inn i Fiken når de mangler der, og
//! varsle når en koblet kontakt er borte fra Fiken. Oppslag skjer bare på
//! Fiken-id, organisasjonsnummer, mobil og e-post, aldri på navn.

use std::time::Duration;

use axum::extract::{Extension, State};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::PgConnection;

use crate::feil::Feil;
use crate::tilgang::Innlogget;
use crate::{firma, hendelse, normaliser, varsel, Tilstand};

pub const IKKE_KOBLET: &str = "Fiken er ikke koblet til";

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Kontaktperson {
    #[serde(rename = "contactPersonId")]
    pub id: i64,
    pub navn: String,
    pub epost: Option<String>,
    pub mobil: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Kontakt {
    #[serde(rename = "contactId")]
    pub id: i64,
    pub navn: String,
    pub orgnr: Option<String>,
    pub epost: Option<String>,
    pub mobil: Option<String>,
    #[serde(default)]
    pub kunde: bool,
    #[serde(default)]
    pub leverandor: bool,
    #[serde(default)]
    pub inaktiv: bool,
    #[serde(default)]
    pub kontaktpersoner: Vec<Kontaktperson>,
}

#[derive(Clone, Debug)]
pub struct Regnskapssjef {
    pub url: String,
    pub token: String,
    pub frist: Duration,
}

impl Regnskapssjef {
    pub fn ny(url: &str, token: &str) -> Regnskapssjef {
        Regnskapssjef {
            url: url.trim_end_matches('/').to_string(),
            token: token.to_string(),
            frist: Duration::from_secs(30),
        }
    }

    fn klient(&self) -> Result<reqwest::Client, String> {
        reqwest::Client::builder()
            .timeout(self.frist)
            .build()
            .map_err(|_| "Kunne ikke lage HTTP-klienten".to_string())
    }

    async fn svar(svar: reqwest::Response) -> Result<Value, String> {
        let status = svar.status();
        let data: Value = svar.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            return Err(data
                .get("feil")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("Regnskapssjefen svarte HTTP {}", status.as_u16())));
        }
        Ok(data)
    }

    pub async fn hent(&self) -> Result<Vec<Kontakt>, String> {
        let svar = self
            .klient()?
            .get(format!("{}/api/kontakter/fiken?fersk=1", self.url))
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|_| "Kunne ikke nå Regnskapssjefen".to_string())?;
        let data = Self::svar(svar).await?;
        serde_json::from_value(data.get("kontakter").cloned().unwrap_or(Value::Null))
            .map_err(|_| "Svaret fra Regnskapssjefen har feil form".to_string())
    }

    async fn post(&self, sti: &str, kropp: Value) -> Result<Value, String> {
        let svar = self
            .klient()?
            .post(format!("{}{}", self.url, sti))
            .bearer_auth(&self.token)
            .json(&kropp)
            .send()
            .await
            .map_err(|_| "Kunne ikke nå Regnskapssjefen".to_string())?;
        Self::svar(svar).await
    }

    pub async fn lag_kontakt(&self, kropp: Value) -> Result<i64, String> {
        let data = self.post("/api/kontakter/fiken", kropp).await?;
        data.get("contactId")
            .and_then(Value::as_i64)
            .ok_or_else(|| "Regnskapssjefen ga ingen contactId".to_string())
    }

    pub async fn lag_kontaktperson(&self, kontakt: i64, kropp: Value) -> Result<i64, String> {
        let data = self
            .post(&format!("/api/kontakter/fiken/{kontakt}/kontaktpersoner"), kropp)
            .await?;
        data.get("contactPersonId")
            .and_then(Value::as_i64)
            .ok_or_else(|| "Regnskapssjefen ga ingen contactPersonId".to_string())
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Rapport {
    pub kontakter: usize,
    pub firmaer_laget: usize,
    pub personer_laget: usize,
    pub koblet: usize,
    pub lagt_i_fiken: usize,
    pub varsler: usize,
}

fn mobil(s: &Option<String>) -> Option<String> {
    s.as_deref().and_then(|m| normaliser::mobil(m).ok())
}

fn epost(s: &Option<String>) -> Option<String> {
    s.as_deref().and_then(|e| normaliser::epost(e).ok())
}

async fn person_for(
    conn: &mut PgConnection,
    mobil: &Option<String>,
    epost: &Option<String>,
) -> Result<Option<i64>, sqlx::Error> {
    if mobil.is_none() && epost.is_none() {
        return Ok(None);
    }
    sqlx::query_scalar(
        "select id from person where mobil = $1 or epost = $2 order by (mobil = $1) desc nulls last limit 1",
    )
    .bind(mobil)
    .bind(epost)
    .fetch_optional(conn)
    .await
}

/// Lager personen. E-posten tas bare med når den er ledig.
async fn lag_person(
    conn: &mut PgConnection,
    navn: &str,
    mobil: &Option<String>,
    epost: &Option<String>,
    firma_id: i64,
) -> Result<i64, sqlx::Error> {
    let epost_ledig: bool = match epost {
        Some(e) => !sqlx::query_scalar::<_, bool>("select exists (select 1 from person where epost = $1)")
            .bind(e)
            .fetch_one(&mut *conn)
            .await?,
        None => false,
    };
    let id: i64 = sqlx::query_scalar("insert into person (navn, mobil, epost) values ($1, $2, $3) returning id")
        .bind(navn)
        .bind(mobil)
        .bind(if epost_ledig { epost.clone() } else { None })
        .fetch_one(&mut *conn)
        .await?;
    hendelse::skriv(&mut *conn, None, "person.fra_fiken", Some(&format!("person:{id}")), Some(firma_id), None).await?;
    Ok(id)
}

async fn knytt(
    conn: &mut PgConnection,
    person_id: i64,
    firma_id: i64,
    kontaktperson: Option<i64>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into tilknytning (person_id, firma_id, fiken_kontaktperson_id) values ($1, $2, $3) \
         on conflict (person_id, firma_id) do update \
           set fiken_kontaktperson_id = coalesce(tilknytning.fiken_kontaktperson_id, excluded.fiken_kontaktperson_id)",
    )
    .bind(person_id)
    .bind(firma_id)
    .bind(kontaktperson)
    .execute(conn)
    .await?;
    Ok(())
}

/// Kontakten fra Fiken inn i Kontakter.
async fn ta_inn(conn: &mut PgConnection, k: &Kontakt, r: &mut Rapport) -> Result<(), Feil> {
    let orgnr = k.orgnr.as_deref().and_then(|o| normaliser::orgnr(o).ok());
    let k_mobil = mobil(&k.mobil);
    let k_epost = epost(&k.epost);
    let privat = orgnr.is_none() && k_mobil.is_some();

    let mut firma_id: Option<i64> = sqlx::query_scalar("select id from firma where fiken_kontakt_id = $1")
        .bind(k.id)
        .fetch_optional(&mut *conn)
        .await?;
    if firma_id.is_none() {
        if let Some(o) = &orgnr {
            firma_id = sqlx::query_scalar("select id from firma where orgnr = $1")
                .bind(o)
                .fetch_optional(&mut *conn)
                .await?;
        } else if privat {
            if let Some(p) = person_for(&mut *conn, &k_mobil, &k_epost).await? {
                firma_id = sqlx::query_scalar(
                    "select f.id from firma f join tilknytning t on t.firma_id = f.id \
                     where t.person_id = $1 and f.privat and f.fiken_kontakt_id is null order by f.id limit 1",
                )
                .bind(p)
                .fetch_optional(&mut *conn)
                .await?;
            }
        }
        if let Some(f) = firma_id {
            sqlx::query("update firma set fiken_kontakt_id = $2 where id = $1")
                .bind(f)
                .bind(k.id)
                .execute(&mut *conn)
                .await?;
            r.koblet += 1;
        }
    }
    let firma_id = match firma_id {
        Some(f) => {
            // Fiken eier navnet og organisasjonsnummeret.
            let (navn, gammelt): (String, Option<String>) =
                sqlx::query_as("select navn, orgnr from firma where id = $1").bind(f).fetch_one(&mut *conn).await?;
            if navn != k.navn && navn != crate::innlogging::FIRMA {
                sqlx::query("update firma set navn = $2, endret = now() where id = $1")
                    .bind(f).bind(&k.navn).execute(&mut *conn).await?;
            }
            if orgnr.is_some() && orgnr != gammelt {
                let opptatt: bool = sqlx::query_scalar("select exists (select 1 from firma where orgnr = $1 and id <> $2)")
                    .bind(&orgnr).bind(f).fetch_one(&mut *conn).await?;
                if opptatt {
                    if varsel::lag(&mut *conn, "fiken-orgnr", Some(f), None,
                        "Organisasjonsnummeret i Fiken er registrert på et annet firma i Kontakter.").await? {
                        r.varsler += 1;
                    }
                } else {
                    sqlx::query("update firma set orgnr = $2, endret = now() where id = $1")
                        .bind(f).bind(&orgnr).execute(&mut *conn).await?;
                }
            }
            f
        }
        None => {
            if k.inaktiv {
                return Ok(());
            }
            let navn = if k.navn == crate::innlogging::FIRMA { format!("{} (Fiken)", k.navn) } else { k.navn.clone() };
            let f = firma::opprett(&mut *conn, &navn, orgnr.as_deref(), privat, None).await?;
            sqlx::query("update firma set fiken_kontakt_id = $2 where id = $1")
                .bind(f).bind(k.id).execute(&mut *conn).await?;
            r.firmaer_laget += 1;
            f
        }
    };

    if privat {
        let p = match person_for(&mut *conn, &k_mobil, &k_epost).await? {
            Some(p) => p,
            None => {
                r.personer_laget += 1;
                lag_person(&mut *conn, &k.navn, &k_mobil, &k_epost, firma_id).await?
            }
        };
        knytt(&mut *conn, p, firma_id, None).await?;
    }

    for kp in &k.kontaktpersoner {
        let kp_mobil = mobil(&kp.mobil);
        let kp_epost = epost(&kp.epost);
        let koblet: Option<i64> = sqlx::query_scalar("select person_id from tilknytning where fiken_kontaktperson_id = $1")
            .bind(kp.id)
            .fetch_optional(&mut *conn)
            .await?;
        if koblet.is_some() {
            continue;
        }
        let p = match person_for(&mut *conn, &kp_mobil, &kp_epost).await? {
            Some(p) => {
                r.koblet += 1;
                p
            }
            None if kp_mobil.is_some() || kp_epost.is_some() => {
                r.personer_laget += 1;
                lag_person(&mut *conn, &kp.navn, &kp_mobil, &kp_epost, firma_id).await?
            }
            None => continue,
        };
        knytt(&mut *conn, p, firma_id, Some(kp.id)).await?;
    }
    Ok(())
}

/// Personer med en regnskapsrolle som mangler i Fiken, legges inn der.
async fn legg_ut(
    t: &Tilstand,
    rs: &Regnskapssjef,
    liste: &mut Vec<Kontakt>,
    r: &mut Rapport,
) -> Result<(), Feil> {
    let kandidater: Vec<(i64, i64, String, Option<String>, Option<String>, String, Option<String>, bool, Option<i64>, bool)> =
        sqlx::query_as(
            "select distinct p.id, f.id, p.navn, p.mobil, p.epost, f.navn, f.orgnr, f.privat, f.fiken_kontakt_id, \
                    bool_or(r.slug = 'leietager') over (partition by p.id, f.id) \
             from tildeling t join rolle r on r.id = t.rolle_id and r.fiken \
             join person p on p.id = t.person_id and p.aktiv \
             join firma f on f.id = t.firma_id and f.aktiv \
             join tilknytning k on k.person_id = p.id and k.firma_id = f.id \
             where (t.gyldig_til is null or t.gyldig_til > now()) \
               and k.fiken_kontaktperson_id is null \
               and not (f.privat and f.fiken_kontakt_id is not null) \
               and f.navn <> 'KODE15 AS'",
        )
        .fetch_all(&t.db)
        .await?;
    for (person_id, firma_id, navn, p_mobil, p_epost, firmanavn, orgnr, privat, fiken_id, kunde) in kandidater {
        let mut c = t.db.acquire().await?;
        if privat {
            let funnet = liste.iter().find(|k| {
                k.orgnr.is_none()
                    && ((p_mobil.is_some() && mobil(&k.mobil) == p_mobil) || (p_epost.is_some() && epost(&k.epost) == p_epost))
            });
            let kontakt = match funnet {
                Some(k) => k.id,
                None => {
                    let kropp = json!({ "navn": navn, "mobil": p_mobil, "epost": p_epost,
                        "kunde": kunde, "leverandor": !kunde });
                    match rs.lag_kontakt(kropp).await {
                        Ok(id) => {
                            liste.push(Kontakt { id, navn: navn.clone(), orgnr: None, epost: p_epost.clone(),
                                mobil: p_mobil.clone(), kunde, leverandor: !kunde, inaktiv: false, kontaktpersoner: vec![] });
                            r.lagt_i_fiken += 1;
                            hendelse::skriv(&mut *c, None, "fiken.kontakt_laget", Some(&format!("person:{person_id}")), Some(firma_id), None).await?;
                            id
                        }
                        Err(feil) => {
                            tracing::warn!("Regnskapssjefen la ikke person {person_id} i Fiken: {feil}");
                            continue;
                        }
                    }
                }
            };
            sqlx::query("update firma set fiken_kontakt_id = $2 where id = $1 and fiken_kontakt_id is null")
                .bind(firma_id).bind(kontakt).execute(&mut *c).await?;
            continue;
        }
        let Some(orgnr) = orgnr else {
            if varsel::lag(&mut *c, "fiken-orgnr", Some(firma_id), Some(person_id),
                "Firmaet mangler organisasjonsnummer, så personen er ikke lagt i Fiken. Legg inn organisasjonsnummeret.").await? {
                r.varsler += 1;
            }
            continue;
        };
        let kontakt = match fiken_id.or_else(|| liste.iter().find(|k| k.orgnr.as_deref() == Some(orgnr.as_str())).map(|k| k.id)) {
            Some(k) => k,
            None => match rs.lag_kontakt(json!({ "navn": firmanavn, "orgnr": orgnr, "kunde": kunde, "leverandor": !kunde })).await {
                Ok(id) => {
                    liste.push(Kontakt { id, navn: firmanavn.clone(), orgnr: Some(orgnr.clone()), epost: None, mobil: None,
                        kunde, leverandor: !kunde, inaktiv: false, kontaktpersoner: vec![] });
                    r.lagt_i_fiken += 1;
                    hendelse::skriv(&mut *c, None, "fiken.kontakt_laget", Some(&format!("firma:{firma_id}")), Some(firma_id), None).await?;
                    id
                }
                Err(feil) => {
                    tracing::warn!("Regnskapssjefen la ikke firma {firma_id} i Fiken: {feil}");
                    continue;
                }
            },
        };
        sqlx::query("update firma set fiken_kontakt_id = $2 where id = $1 and fiken_kontakt_id is null")
            .bind(firma_id).bind(kontakt).execute(&mut *c).await?;
        let i_kontakten = liste.iter().find(|k| k.id == kontakt).and_then(|k| {
            k.kontaktpersoner.iter().find(|kp| {
                (p_mobil.is_some() && mobil(&kp.mobil) == p_mobil) || (p_epost.is_some() && epost(&kp.epost) == p_epost)
            })
        });
        let kp = match i_kontakten {
            Some(kp) => kp.id,
            None => match rs.lag_kontaktperson(kontakt, json!({ "navn": navn, "mobil": p_mobil, "epost": p_epost })).await {
                Ok(id) => {
                    if let Some(k) = liste.iter_mut().find(|k| k.id == kontakt) {
                        k.kontaktpersoner.push(Kontaktperson { id, navn: navn.clone(), epost: p_epost.clone(), mobil: p_mobil.clone() });
                    }
                    r.lagt_i_fiken += 1;
                    hendelse::skriv(&mut *c, None, "fiken.kontaktperson_laget", Some(&format!("person:{person_id}")), Some(firma_id), None).await?;
                    id
                }
                Err(feil) => {
                    tracing::warn!("Regnskapssjefen la ikke person {person_id} i Fiken: {feil}");
                    continue;
                }
            },
        };
        sqlx::query("update tilknytning set fiken_kontaktperson_id = $3 where person_id = $1 and firma_id = $2")
            .bind(person_id).bind(firma_id).bind(kp).execute(&mut *c).await?;
    }
    Ok(())
}

/// Koblede kontakter som er borte fra Fiken, gir et varsel. Ingenting
/// deaktiveres av seg selv.
async fn borte(conn: &mut PgConnection, liste: &[Kontakt], r: &mut Rapport) -> Result<(), Feil> {
    let kontakter: Vec<i64> = liste.iter().map(|k| k.id).collect();
    let personer: Vec<i64> = liste.iter().flat_map(|k| k.kontaktpersoner.iter().map(|p| p.id)).collect();
    let firmaer: Vec<i64> = sqlx::query_scalar(
        "select id from firma where fiken_kontakt_id is not null and fiken_kontakt_id <> all($1)",
    )
    .bind(&kontakter)
    .fetch_all(&mut *conn)
    .await?;
    for f in firmaer {
        if varsel::lag(&mut *conn, "fiken-borte", Some(f), None,
            "Firmaet er borte fra Fiken. Avgjør om det skal deaktiveres her.").await? {
            r.varsler += 1;
        }
    }
    let tilknytninger: Vec<(i64, i64)> = sqlx::query_as(
        "select person_id, firma_id from tilknytning \
         where fiken_kontaktperson_id is not null and fiken_kontaktperson_id <> all($1)",
    )
    .bind(&personer)
    .fetch_all(&mut *conn)
    .await?;
    for (p, f) in tilknytninger {
        if varsel::lag(&mut *conn, "fiken-borte", Some(f), Some(p),
            "Kontaktpersonen er borte fra Fiken. Avgjør om personen skal deaktiveres her.").await? {
            r.varsler += 1;
        }
    }
    Ok(())
}

/// Én runde mot Fiken. Bare én runde går om gangen.
pub async fn synk(t: &Tilstand) -> Result<Rapport, String> {
    let Some(rs) = t.fiken.clone() else {
        return Err(IKKE_KOBLET.to_string());
    };
    let _las = t.fiken_las.lock().await;
    let mut liste = rs.hent().await?;
    let mut r = Rapport { kontakter: liste.len(), ..Rapport::default() };
    let db_feil = |_| "Databasefeil under synken med Fiken".to_string();
    {
        let mut c = t.db.acquire().await.map_err(|_| "Databasefeil".to_string())?;
        for k in &liste {
            let mut tx = sqlx::Connection::begin(&mut *c).await.map_err(|_| "Databasefeil".to_string())?;
            ta_inn(&mut tx, k, &mut r).await.map_err(|f| f.melding)?;
            tx.commit().await.map_err(db_feil)?;
        }
    }
    legg_ut(t, &rs, &mut liste, &mut r).await.map_err(|f| f.melding)?;
    {
        let mut c = t.db.acquire().await.map_err(|_| "Databasefeil".to_string())?;
        borte(&mut c, &liste, &mut r).await.map_err(|f| f.melding)?;
    }
    tracing::info!(
        "Synk med Fiken: {} kontakter, {} firmaer og {} personer laget, {} koblet, {} lagt i Fiken, {} varsler.",
        r.kontakter, r.firmaer_laget, r.personer_laget, r.koblet, r.lagt_i_fiken, r.varsler
    );
    Ok(r)
}

/// `POST api/fiken/synk`: super admin starter en runde nå.
pub async fn synk_na(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
) -> Result<Json<Value>, Feil> {
    inn.krev_super()?;
    if t.fiken.is_none() {
        return Err(Feil::bad(IKKE_KOBLET));
    }
    match synk(&t).await {
        Ok(r) => {
            hendelse::skriv(&t.db, Some(inn.person_id), "fiken.synk", None, None,
                Some(serde_json::to_value(&r).unwrap_or(Value::Null))).await?;
            Ok(Json(serde_json::to_value(&r).unwrap_or(Value::Null)))
        }
        Err(m) => Err(Feil::ny(axum::http::StatusCode::BAD_GATEWAY, m)),
    }
}
