//! Tjenesten til Prosjektet. Svarer på port 8000.
//!
//! Websiden ligger i `web/` og bygges inn i programmet. Den bruker
//! relative adresser, så den virker både på sin egen adresse og under
//! `/web/` i Ravnkodr.

use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Instant,
};

const HTML: &str = "text/html; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
const TEKST: &str = "text/plain; charset=utf-8";
const JSON: &str = "application/json";

/// Det tjenesten husker mens den kjører.
struct Tilstand {
    startet: Instant,
    /// Hvor mange ganger knappen på startsiden er trykket.
    trykk: AtomicU64,
}

impl Tilstand {
    fn ny() -> Self {
        Tilstand { startet: Instant::now(), trykk: AtomicU64::new(0) }
    }
}

struct Svar {
    status: &'static str,
    innholdstype: &'static str,
    innhold: Vec<u8>,
}

fn svar_med(status: &'static str, innholdstype: &'static str, innhold: impl Into<Vec<u8>>) -> Svar {
    Svar { status, innholdstype, innhold: innhold.into() }
}

/// Pulsen: hvor lenge tjenesten har vært oppe, og antall trykk.
fn puls(t: &Tilstand) -> Svar {
    let innhold = format!("{{\"oppe_sekunder\":{},\"trykk\":{}}}\n", t.startet.elapsed().as_secs(), t.trykk.load(Ordering::Relaxed));
    svar_med("200 OK", JSON, innhold)
}

/// Svaret på en forespørsel.
fn svar(t: &Tilstand, metode: &str, sti: &str) -> Svar {
    let sti = sti.split('?').next().unwrap_or("/");
    match (metode, sti) {
        ("GET", "/healthz") => svar_med("200 OK", TEKST, "ok\n"),
        ("GET", "/") => svar_med("200 OK", HTML, include_str!("../web/index.html")),
        ("GET", "/kode15.css") => svar_med("200 OK", CSS, include_str!("../web/kode15.css")),
        ("GET", "/kode15-logo.png") => svar_med("200 OK", "image/png", include_bytes!("../web/kode15-logo.png").as_slice()),
        ("GET", "/puls") => puls(t),
        ("POST", "/trykk") => {
            t.trykk.fetch_add(1, Ordering::Relaxed);
            puls(t)
        }
        (_, "/healthz" | "/" | "/kode15.css" | "/kode15-logo.png" | "/puls" | "/trykk") => svar_med("405 Method Not Allowed", TEKST, "Metoden støttes ikke her.\n"),
        _ => svar_med("404 Not Found", TEKST, "Finnes ikke.\n"),
    }
}

fn betjen(mut forbindelse: TcpStream, t: &Tilstand) -> std::io::Result<()> {
    let mut leser = BufReader::new(&forbindelse);
    let mut forste = String::new();
    leser.read_line(&mut forste)?;
    // Resten av hodet leses ut før svaret sendes. Tjenesten bruker
    // ingenting av det.
    let mut linje = String::new();
    while leser.read_line(&mut linje)? > 2 {
        linje.clear();
    }
    let mut ord = forste.split_whitespace();
    let (metode, sti) = (ord.next().unwrap_or("GET"), ord.next().unwrap_or("/"));
    let s = svar(t, metode, sti);
    write!(forbindelse, "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", s.status, s.innholdstype, s.innhold.len())?;
    forbindelse.write_all(&s.innhold)
}

fn main() -> std::io::Result<()> {
    let tilstand = Arc::new(Tilstand::ny());
    let lytter = TcpListener::bind("0.0.0.0:8000")?;
    println!("Lytter på port 8000");
    for forbindelse in lytter.incoming().flatten() {
        let tilstand = tilstand.clone();
        std::thread::spawn(move || {
            let _ = betjen(forbindelse, &tilstand);
        });
    }
    Ok(())
}

#[cfg(test)]
mod prover {
    use super::{svar, Tilstand};

    fn tekst(t: &Tilstand, metode: &str, sti: &str) -> (&'static str, String) {
        let s = svar(t, metode, sti);
        (s.status, String::from_utf8_lossy(&s.innhold).to_string())
    }

    #[test]
    fn healthz_svarer_ok() {
        assert_eq!(tekst(&Tilstand::ny(), "GET", "/healthz"), ("200 OK", "ok\n".to_string()));
    }

    #[test]
    fn ukjent_sti_er_404() {
        assert_eq!(tekst(&Tilstand::ny(), "GET", "/finnes-ikke").0, "404 Not Found");
    }

    #[test]
    fn startsiden_bruker_relative_adresser() {
        let (status, side) = tekst(&Tilstand::ny(), "GET", "/");
        assert_eq!(status, "200 OK");
        // Under /web/ i Ravnkodr ville en adresse fra roten treffe Ravnkodr.
        for feil in ["href=\"/", "src=\"/", "fetch('/"] {
            assert!(!side.contains(feil), "startsiden har en adresse fra roten: {feil}");
        }
    }

    #[test]
    fn profilen_og_logoen_folger_med() {
        let t = Tilstand::ny();
        assert_eq!(svar(&t, "GET", "/kode15.css").innholdstype, "text/css; charset=utf-8");
        assert_eq!(svar(&t, "GET", "/kode15-logo.png").innholdstype, "image/png");
    }

    #[test]
    fn trykk_teller_opp() {
        let t = Tilstand::ny();
        assert!(tekst(&t, "GET", "/puls").1.contains("\"trykk\":0"));
        assert!(tekst(&t, "POST", "/trykk").1.contains("\"trykk\":1"));
        assert!(tekst(&t, "POST", "/trykk").1.contains("\"trykk\":2"));
        assert!(tekst(&t, "GET", "/puls?x=1").1.contains("\"trykk\":2"));
    }

    #[test]
    fn trykk_krever_post() {
        let t = Tilstand::ny();
        assert_eq!(tekst(&t, "GET", "/trykk").0, "405 Method Not Allowed");
        assert!(tekst(&t, "GET", "/puls").1.contains("\"trykk\":0"));
    }
}
