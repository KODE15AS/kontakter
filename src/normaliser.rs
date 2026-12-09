//! Normalisering av mobil og e-post.

use axum::http::StatusCode;

use crate::feil::Feil;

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
