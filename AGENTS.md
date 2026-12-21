# AGENTS.md — kontakter

Fasit for hvordan vi jobber er RAVEN-normene i `KODE15AS/raven-platform`
(README «RAVEN-normer»). Følg dem; ikke gjenta dem her.

## Denne tjenesten

Kontakt database og struktur for registrering av admin av lokaler og tjenester i KODE15 as

Én Drengr: ett repo, én container. Koden er Rust (norm «stack»).

- **Bygg og start:** `docker compose up -d --build`
- **Sjekk:** `bash sjekk.sh`. Den skal være grønn før noe committes.
- **Prøveutgave:** `bash prove.sh opp|opp uten-nokkel|kode|nettleser|ned`
  (eget Compose-prosjekt `kontakter-prove`, port 8001).
- **Database:** Kontakter bruker databasen `kontakter` i Drengen `postgres`.
  Rør ikke `postgres`, `postgres-nett` eller `postgres-data`, og skriv aldri
  ut `DATABASE_URL`.

## Identitetstilbyderen

Kontakter er identitetstilbyderen for KODE15 og fasiten for tilgang. Andre
Drengir logger inn gjennom Kontakter, logger ut via Kontakter og spør
Kontakter om tilgang. Kontakter sender aldri tilgang ut.

- **Veiledningen** for Drengir er `docs/koble-til-kontakter.md`. Den som
  endrer innloggingen, rollene, OIDC eller `api/tjeneste/…`, oppdaterer
  den i samme commit.
- **Grenser:** lokaler, leie, møterom og besøkende hører til Drengr'en
  `booking`, ikke Kontakter. Det trådløse nettet (Omada) holdes utenfor.
- **Ord:** én Drengr, flere Drengir, Drengr'ene.

## Enkel tilgang

Tilgangen skal være lett å overskue for den som gir den (Jørn 21.12.2026).

- **Én rettighet per Drengr** er regelen: `<drengr>:bruk`. Den som har
  den, kan bruke hele Drengr'en.
- **Del bare opp på beskjed.** En rettighet til lages bare når Jørn har
  sagt at noen skal kunne mindre enn andre i dag. «Kan bli nyttig senere»
  er ikke grunn nok.
- **Rydd opp.** En rettighet som ikke ligger i noen rolle og ikke skal
  brukes, slettes med `tjeneste rettighet slett`. La den ikke stå inaktiv.
- **Tre begreper:** rettighet, rolle og tildeling. Gruppene er fjernet
  (21.12.2026) og skal ikke tilbake. Løs ikke ett tilfelle med en ny
  rolle, et nytt nivå eller en ny type. Bruk en rolle som finnes, eller
  én rolle per Drengr.
- **Når en Drengr ber om flere rettigheter,** svarer Kontakter med én og
  lar Jørn bestemme resten. Kontakter anbefaler ikke oppdeling selv.

## Websiden

Tjenesten svarer på port 8000 (`EXPOSE` i `Dockerfile`). Websiden bygges fra
`frontend/` (Svelte 5, Vite) og bygges inn i programmet. `web/` har bare
profilen (`kode15.css`, logoen). I Ravnkodr vises den til høyre for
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
