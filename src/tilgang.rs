//! Hvem den innloggede er, og hva den får gjøre.
//!
//! `kontakter:alt` (super admin) gjelder alle firmaer. `kontakter:eget-firma`
//! (firma-admin) gjelder firmaene der personen har den. Reglene håndheves i
//! hver rute med hjelperne her, ikke bare i flaten.

use axum::http::StatusCode;
use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use sqlx::{PgConnection, PgPool};

use crate::feil::Feil;

/// Hvor lenge en innlogging eller bekreftelse gjelder for de farligste
/// handlingene.
pub const BEKREFTET_I_MINUTTER: i64 = 15;

pub const ALT: &str = "kontakter:alt";
pub const EGET_FIRMA: &str = "kontakter:eget-firma";

/// Den innloggede, lagt på forespørselen av mellomvaren.
#[derive(Clone, Debug)]
pub struct Innlogget {
    pub person_id: i64,
    pub navn: String,
    pub sesjon_hash: String,
    pub super_admin: bool,
    /// Firmaene personen er firma-admin i.
    pub firmaer: Vec<i64>,
    /// Alle rettighetene som gjelder nå, fra alle tildelinger.
    pub rettigheter: Vec<String>,
    /// `sms` eller `passkey`.
    pub metode: String,
    /// Siste innlogging eller bekreftelse i denne sesjonen.
    pub bekreftet: DateTime<Utc>,
}

impl Innlogget {
    /// `None` betyr alle firmaer. Bindes som `bigint[]` i spørringene.
    pub fn omfang(&self) -> Option<Vec<i64>> {
        if self.super_admin {
            None
        } else {
            Some(self.firmaer.clone())
        }
    }

    pub fn kan_firma(&self, firma_id: i64) -> bool {
        self.super_admin || self.firmaer.contains(&firma_id)
    }

    pub fn krev_firma(&self, firma_id: i64) -> Result<(), Feil> {
        if self.kan_firma(firma_id) {
            Ok(())
        } else {
            Err(Feil::forbudt("Du forvalter ikke dette firmaet"))
        }
    }

    /// Super admin eller firma-admin: når flaten og API-et for Kontakter.
    pub fn admin(&self) -> bool {
        self.super_admin || !self.firmaer.is_empty()
    }

    /// De farligste handlingene krever at innloggingen er bekreftet de siste
    /// 15 minuttene. Svaret 403 har `bekreft: true`, så flaten kan spørre om
    /// passkey eller kode og prøve igjen.
    pub fn krev_bekreftet(&self) -> Result<(), Feil> {
        if Utc::now() - self.bekreftet <= Duration::minutes(BEKREFTET_I_MINUTTER) {
            Ok(())
        } else {
            Err(Feil::ny(StatusCode::FORBIDDEN, "Bekreft at det er deg før du gjør dette")
                .med(json!({ "bekreft": true })))
        }
    }

    pub fn krev_super(&self) -> Result<(), Feil> {
        if self.super_admin {
            Ok(())
        } else {
            Err(Feil::forbudt("Bare super admin kan gjøre dette"))
        }
    }
}

/// Spørringen som avgjør om en person får logge inn: en rolle i et aktivt
/// firma som gjelder nå. Flaten krever i tillegg adminrolle (`admin`).
pub const KAN_LOGGE_INN: &str = "exists (select 1 from tildeling t \
    join firma f on f.id = t.firma_id and f.aktiv \
    where t.person_id = p.id and (t.gyldig_til is null or t.gyldig_til > now()))";

/// Fyller inn rettighetene og firmaene for en person som er funnet.
pub async fn last(
    db: &PgPool,
    person_id: i64,
    navn: String,
    sesjon_hash: String,
) -> Result<Innlogget, sqlx::Error> {
    let rader: Vec<(String, i64)> = sqlx::query_as(
        "select rettighet, firma_id from gjeldende_rettighet where person_id = $1",
    )
    .bind(person_id)
    .fetch_all(db)
    .await?;
    let mut rettigheter: Vec<String> = Vec::new();
    let mut firmaer: Vec<i64> = Vec::new();
    for (r, f) in &rader {
        if !rettigheter.contains(r) {
            rettigheter.push(r.clone());
        }
        if r == EGET_FIRMA && !firmaer.contains(f) {
            firmaer.push(*f);
        }
    }
    rettigheter.sort();
    firmaer.sort();
    Ok(Innlogget {
        person_id,
        navn,
        sesjon_hash,
        super_admin: rettigheter.iter().any(|r| r == ALT),
        firmaer,
        rettigheter,
        metode: "sms".to_string(),
        bekreftet: Utc::now(),
    })
}

/// Rollene den innloggede kan gi i firmaet. Super admin kan gi alle. Andre
/// kan gi rollene i gruppene til firmaet, når hver rettighet i rollen hører
/// til en Drengr i gruppen, og når de har hver rettighet selv.
pub const ROLLER_SOM_KAN_GIS: &str = "select r.id from rolle r where $1 or ( \
      exists (select 1 from gruppe_rolle gr \
              join gruppe_firma gf on gf.gruppe_id = gr.gruppe_id and gf.firma_id = $2 \
              where gr.rolle_id = r.id \
                and not exists (select 1 from rolle_rettighet rr \
                                where rr.rolle_id = r.id \
                                  and split_part(rr.rettighet, ':', 1) not in \
                                      (select gd.drengr from gruppe_drengr gd where gd.gruppe_id = gr.gruppe_id))) \
      and not exists (select 1 from rolle_rettighet rr \
                      where rr.rolle_id = r.id and rr.rettighet <> all($3::text[])))";

pub async fn kan_gi(
    conn: &mut PgConnection,
    inn: &Innlogget,
    firma_id: i64,
    rolle_id: i64,
) -> Result<bool, Feil> {
    if !inn.kan_firma(firma_id) {
        return Ok(false);
    }
    Ok(sqlx::query_scalar(&format!(
        "select exists ({ROLLER_SOM_KAN_GIS} and r.id = $4)"
    ))
    .bind(inn.super_admin)
    .bind(firma_id)
    .bind(&inn.rettigheter)
    .bind(rolle_id)
    .fetch_one(conn)
    .await?)
}

/// Personens firmaer. Firma-admin kan bare endre en person som bare hører
/// til firmaer den forvalter.
pub async fn krev_person(
    conn: &mut PgConnection,
    inn: &Innlogget,
    person_id: i64,
) -> Result<(), Feil> {
    let firmaer: Vec<i64> =
        sqlx::query_scalar("select firma_id from tilknytning where person_id = $1")
            .bind(person_id)
            .fetch_all(conn)
            .await?;
    if firmaer.is_empty() && !inn.super_admin {
        return Err(Feil::ikke_funnet());
    }
    if firmaer.iter().all(|f| inn.kan_firma(*f)) {
        Ok(())
    } else if firmaer.iter().any(|f| inn.kan_firma(*f)) {
        Err(Feil::forbudt(
            "Personen hører også til et annet firma. Be KODE15 om endringen.",
        ))
    } else {
        Err(Feil::ikke_funnet())
    }
}

/// Personen må ha minst ett firma den innloggede forvalter (for å vises).
pub async fn krev_se_person(
    conn: &mut PgConnection,
    inn: &Innlogget,
    person_id: i64,
) -> Result<(), Feil> {
    let finnes: bool = sqlx::query_scalar(
        "select exists (select 1 from person where id = $1) \
         and ($2::bigint[] is null or exists (select 1 from tilknytning \
              where person_id = $1 and firma_id = any($2)))",
    )
    .bind(person_id)
    .bind(inn.omfang())
    .fetch_one(conn)
    .await?;
    if finnes {
        Ok(())
    } else {
        Err(Feil::ikke_funnet())
    }
}

/// Antall personer som er super admin nå, unntatt tildelingen `unntatt`.
pub async fn andre_super_admin(
    conn: &mut PgConnection,
    unntatt_tildeling: Option<i64>,
    unntatt_person: Option<i64>,
) -> Result<i64, Feil> {
    Ok(sqlx::query_scalar(
        "select count(distinct person_id) from gjeldende_rettighet \
         where rettighet = 'kontakter:alt' \
           and tildeling_id <> coalesce($1, 0) and person_id <> coalesce($2, 0)",
    )
    .bind(unntatt_tildeling)
    .bind(unntatt_person)
    .fetch_one(conn)
    .await?)
}
