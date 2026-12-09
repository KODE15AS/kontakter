//! Adgangsgrupper: liste, ny (slug og navn) og endre navn.

use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::Json;
use serde_json::{json, Value};

use crate::feil::Feil;
use crate::firma::{json_fra, objekt};
use crate::innlogging::Innlogget;
use crate::{hendelse, normaliser, Tilstand};

pub async fn liste(State(t): State<Tilstand>) -> Result<Json<Value>, Feil> {
    let tekst: String = sqlx::query_scalar(
        "select coalesce(json_agg(r order by lower(r.navn), r.slug), '[]'::json)::text \
         from (select slug, navn from adgangsgruppe) r",
    )
    .fetch_one(&t.db)
    .await?;
    Ok(Json(json_fra(tekst)))
}

pub async fn ny(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let o = objekt(&kropp)?;
    let navn = normaliser::krev_navn(&o)?;
    let slug = match normaliser::valgfri_tekst(&o, "slug")? {
        Some(Some(s)) => s,
        _ => return Err(Feil::bad("Slug må være satt")),
    };
    if !normaliser::slug_gyldig(&slug) {
        return Err(Feil::bad(
            "Slug kan bare ha små bokstaver, tall og bindestrek",
        ));
    }
    let mut tx = t.db.begin().await?;
    let finnes: bool = sqlx::query_scalar("select exists (select 1 from adgangsgruppe where slug = $1)")
        .bind(&slug)
        .fetch_one(&mut *tx)
        .await?;
    if finnes {
        return Err(Feil::bad("Slugen er alt i bruk"));
    }
    sqlx::query("insert into adgangsgruppe (slug, navn) values ($1, $2)")
        .bind(&slug)
        .bind(&navn)
        .execute(&mut *tx)
        .await?;
    hendelse::skriv(
        &mut *tx,
        Some(inn.person_id),
        "adgangsgruppe.opprettet",
        Some(&format!("adgangsgruppe:{slug}")),
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "slug": slug, "navn": navn })))
}

pub async fn endre(
    State(t): State<Tilstand>,
    Extension(inn): Extension<Innlogget>,
    Path(slug): Path<String>,
    kropp: Bytes,
) -> Result<Json<Value>, Feil> {
    let o = objekt(&kropp)?;
    let navn = normaliser::krev_navn(&o)?;
    let mut tx = t.db.begin().await?;
    let funnet = sqlx::query("update adgangsgruppe set navn = $2 where slug = $1")
        .bind(&slug)
        .bind(&navn)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if funnet == 0 {
        return Err(Feil::ikke_funnet());
    }
    hendelse::skriv(
        &mut *tx,
        Some(inn.person_id),
        "adgangsgruppe.endret",
        Some(&format!("adgangsgruppe:{slug}")),
        Some(json!({ "felter": ["navn"] })),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "slug": slug, "navn": navn })))
}
