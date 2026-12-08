# AGENTS.md — kontakter

Fasit for hvordan vi jobber er RAVEN-normene i `KODE15AS/raven-platform`
(README «RAVEN-normer»). Følg dem; ikke gjenta dem her.

## Denne tjenesten

Kontakt database og struktur for registrering av admin av lokaler og tjenester i KODE15 as

Én Drengr: ett repo, én container. Koden er Rust (norm «stack»).

- **Bygg og start:** `docker compose up -d --build`
- **Sjekk:** `bash sjekk.sh`. Den skal være grønn før noe committes.

## Websiden

Tjenesten svarer på port 8000 (`EXPOSE` i `Dockerfile`). Websiden ligger i
`web/` og bygges inn i programmet. I Ravnkodr vises den til høyre for
samtalen, under `/web/`.

- **Relative adresser.** Skriv `puls` og `kode15.css`, ikke `/puls`. En
  adresse fra roten treffer Ravnkodr og ikke denne tjenesten.
- **Web-profilen** (norm «web-profil»): `web/kode15.css` er KODE15s profil
  og endres ikke her. Egen CSS bruker bare `--k15-*`.
- **Ny bygging.** Ravnkodr bygger ikke av seg selv. Når sjekken er grønn,
  bygges og startes containeren med `docker compose up -d --build`
  (verktøyet `bygg` i Ravnkodr), og websiden til høyre lastes på nytt.

## Handover, Sigma og planer

Start med `handover/HANDOVER.md` (målbildet) og den nyeste Σ-en i
`docs/sigma-historikk/` (tilstanden).

Reglene står i `docs/sigma-og-planer.md` i `KODE15AS/ravnkodr`:

- `docs/sigma-historikk/` har sammendragene av samtalene (Σ). Ravnkodr
  skriver dem med Σ-ut.
- `docs/planer-fremover/` har planene (Δ). Arkitekt skriver dem.
- `handover/` får en overlevering bare når brukeren ber om det.
