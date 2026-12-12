//! Normalisering av mobil, e-post, orgnr og slug.

use axum::http::StatusCode;
use serde_json::{Map, Value};

use crate::feil::Feil;

/// Orgnr uten mellomrom, ni siffer.
pub fn orgnr(inn: &str) -> Result<String, Feil> {
    let r: String = inn.chars().filter(|c| !c.is_whitespace()).collect();
    if r.len() == 9 && r.chars().all(|c| c.is_ascii_digit()) {
        Ok(r)
    } else {
        Err(Feil::bad("Organisasjonsnummeret må ha ni siffer"))
    }
}

pub fn slug_gyldig(s: &str) -> bool {
    !s.is_empty()
        && s
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Kortnavn fra et navn: «Leverandør på kontor 3» gir «leverandor-pa-kontor-3».
pub fn slug_fra(navn: &str) -> String {
    let mut ut = String::new();
    for c in navn.to_lowercase().chars() {
        let erstatning = match c {
            'æ' => "ae",
            'ø' => "o",
            'å' => "a",
            'é' | 'è' => "e",
            c if c.is_ascii_lowercase() || c.is_ascii_digit() => {
                ut.push(c);
                continue;
            }
            _ => "-",
        };
        ut.push_str(erstatning);
    }
    let mut renset = String::new();
    for del in ut.split('-').filter(|d| !d.is_empty()) {
        if !renset.is_empty() {
            renset.push('-');
        }
        renset.push_str(del);
    }
    renset
}

/// Et valgfritt tekstfelt i JSON. `None` = feltet er ikke med. `Some(None)` =
/// null eller tom tekst (fjernes). `Some(Some(s))` = trimmet tekst.
pub fn valgfri_tekst(o: &Map<String, Value>, felt: &str) -> Result<Option<Option<String>>, Feil> {
    match o.get(felt) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(s)) => {
            let s = s.trim();
            Ok(Some(if s.is_empty() { None } else { Some(s.to_string()) }))
        }
        Some(_) => Err(Feil::bad(format!("Feltet {felt} må være tekst"))),
    }
}

/// Navn som må være satt.
pub fn krev_navn(o: &Map<String, Value>) -> Result<String, Feil> {
    match valgfri_tekst(o, "navn")? {
        Some(Some(n)) => Ok(n),
        _ => Err(Feil::bad("Navn må være satt")),
    }
}

/// Mobil i internasjonal form: `+4741234567`.
///
/// Mellomrom og bindestrek fjernes. `00` foran blir `+`. Åtte siffer blir
/// norske (`+47…`). Ellers må nummeret ha `+` og 8–15 siffer.
pub fn mobil(inn: &str) -> Result<String, Feil> {
    let ugyldig = || Feil::ny(StatusCode::BAD_REQUEST, "Mobilnummeret er ikke gyldig");
    let ren: String = inn
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();

    let med_pluss = if let Some(rest) = ren.strip_prefix("00") {
        format!("+{rest}")
    } else if ren.starts_with('+') {
        ren
    } else if ren.len() == 8 && ren.chars().all(|c| c.is_ascii_digit()) {
        format!("+47{ren}")
    } else {
        return Err(ugyldig());
    };

    let siffer = &med_pluss[1..];
    if !(8..=15).contains(&siffer.len()) || !siffer.chars().all(|c| c.is_ascii_digit()) {
        return Err(ugyldig());
    }
    Ok(med_pluss)
}

/// E-post: trimmet, små bokstaver, må ha `@`.
pub fn epost(inn: &str) -> Result<String, Feil> {
    let e = inn.trim().to_lowercase();
    if e.contains('@') && !e.starts_with('@') && !e.ends_with('@') {
        Ok(e)
    } else {
        Err(Feil::ny(StatusCode::BAD_REQUEST, "E-postadressen er ikke gyldig"))
    }
}
