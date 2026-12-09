//! Serverer flaten fra `frontend/dist`, bygget inn i programmet.

use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

use crate::feil::Feil;

#[derive(RustEmbed)]
#[folder = "frontend/dist"]
struct Flate;

fn innholdstype(sti: &str) -> &'static str {
    match sti.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "map" => "application/json",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

pub async fn tjen(uri: Uri) -> Response {
    let sti = uri.path().trim_start_matches('/');
    let sti = if sti.is_empty() { "index.html" } else { sti };
    match Flate::get(sti) {
        Some(fil) => {
            let cache = if sti == "index.html" {
                "no-cache"
            } else if sti.starts_with("assets/") {
                "public, max-age=31536000, immutable"
            } else {
                "no-cache"
            };
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, innholdstype(sti)),
                    (header::CACHE_CONTROL, cache),
                ],
                fil.data.into_owned(),
            )
                .into_response()
        }
        None => Feil::ikke_funnet().into_response(),
    }
}
