# kontakter

Kontakter er KODE15s register over firmaer og personer: fasit for hvem en
person er, hvilke roller den har, og hvilken adgang den har til lokaler og
tjenester. Andre tjenester leser registeret gjennom et API.

## Lenker

| Hva | Tilgang | URL |
|---|---|---|
| GitHub-repo | 🔒 | https://github.com/KODE15AS/kontakter |
| Web-UI | 🔒 | Vises i Ravnkodr under `/web/`, og på https://cadify104raven.tail14de1b.ts.net:8446/ |
| Web-UI (offentlig) | 🌐 | https://kontakter.kode15.app |
| Healthcheck | 🔒 | http://127.0.0.1:8000/healthz |
| Tjeneste-API | 🔒 | http://kontakter:8000/api/tjeneste/ (bare på `drengr-nett`, eller `127.0.0.1:8000` på verten) |
| GatewayAPI-panelet | 🔒 | https://gatewayapi.com |

## Hva dette er

En Drengr: ett repo, én container (`kontakter`). En admin under KODE15 AS
logger inn med kode på SMS, legger inn firmaer og personer, gir roller og
adgang med sluttid, og sender en nøkkelinvitasjon gjennom Drengen Nøkkel.
Andre tjenester leser registeret gjennom et API med token.

- Backend: Rust (axum, sqlx, reqwest). Flaten: Svelte 5 og TypeScript i
  `frontend/`, bygget med Vite og lagt inn i programmet.
- Databasen er `kontakter` i Drengen `postgres` (nettet `postgres-nett`).
  Tjenesten lager tabellene selv ved oppstart (`migrations/`).
- Containeren står på `drengr-nett` og `postgres-nett`, med porten
  `127.0.0.1:8000`.

## Kjøre og sjekke

```sh
docker compose up -d --build   # bygg og start containeren (eller `bygg` i Ravnkodr)
bash sjekk.sh                  # sjekken: bygger og kjører prøvene
```

`sjekk.sh` starter en egen midlertidig PostgreSQL og fjerner alt etterpå.
Den rører aldri `postgres`.

## Prøveutgaven

Et eget Compose-prosjekt (`kontakter-prove`) med egen database og
liksom-Nøkkel. Den bruker ikke `.env` og når ikke den ekte databasen.

```sh
bash prove.sh opp               # bygg og start
bash prove.sh opp uten-nokkel   # som over, med NOKKEL_URL tom
bash prove.sh kode              # siste engangskode fra loggen
bash prove.sh nettleser         # Playwright-scenarioene, bilder i prove-bilder/
bash prove.sh ned               # fjern alt
```

Tjenesten går på `127.0.0.1:8001`, og liksom-Nøkkel på `127.0.0.1:8190`.

## Første admin

```sh
docker exec kontakter tjeneste admin "<navn>" <mobil>
```

Kommandoen lager firmaet KODE15 AS hvis det mangler, og personen med rollen
`admin`. Bare aktive admin under KODE15 AS får kode på SMS.

## Konfigurasjon (`.env`)

`.env` ligger ikke i Git. `.env.example` viser formen.

Hemmelighetene ligger ikke i `.env`. Masterkopien er i Bitwarden, og Bitvordr
leverer dem som filer til `secrets/` (gitignorert, 600):

| Fil | Leses som | Bitvordr-navn |
|---|---|---|
| `secrets/postgres/PASS` | `DATABASE_PASSORD_FIL` | `kontakter/postgres/USER` + `PASS` |
| `secrets/gatewayapi/TOKEN-VALUE` | `GATEWAYAPI_TOKEN_FIL` | `kontakter/gatewayapi/TOKEN-NAME` + `TOKEN-VALUE` |
| `secrets/tjeneste/TOKEN-VALUE` | `TJENESTE_TOKEN_FIL` | `kontakter/tjeneste/TOKEN-NAME` + `TOKEN-VALUE` |

`compose.yaml` monterer filene som Compose-secrets under `/run/secrets/`.
Uten `<NAVN>_FIL` leses `<NAVN>` fra miljøet, slik prøvene gjør. Ny verdi:
roter i Bitvordr, lever, og start containeren på nytt.

| Variabel | Hva |
|---|---|
| `DATABASE_URL` | adressen til databasen i Drengen `postgres`, uten passord. Skrives aldri ut |
| `DATABASE_PASSORD` | passordet, settes inn i `DATABASE_URL` (fra fil, se over) |
| `BASE_URL` | den offentlige adressen (logges ved start) |
| `COOKIE_SECURE` | sesjonscookien får `Secure` (mangler = `true`) |
| `GATEWAYAPI_TOKEN` | token til GatewayAPI (fra fil, se over) |
| `SMS_SENDER` | avsender på SMS |
| `SMS_AKTIV` | `true` sender ekte SMS (mangler = `false`: koden skrives i loggen) |
| `TJENESTE_TOKEN` | token for `api/tjeneste/…` (fra fil, se over; tomt = API-et svarer 503) |
| `NOKKEL_URL` | adressen til Nøkkel (tomt = ikke koblet) |
| `NOKKEL_TOKEN` | token mot Nøkkel (tomt = ikke koblet) |

## API for tjenester

Alle kall har `Authorization: Bearer {TJENESTE_TOKEN}`. Uten token
svarer API-et 503, mangler eller feil token gir 401.

`api/tjeneste/*` nås bare innenfra: fra `drengr-nett` (`kontakter:8000`) eller
fra verten (`127.0.0.1:8000`). Gatewayen gir 404 på `api/tjeneste/*` utenfra,
også på `kontakter.kode15.app`.

| Kall | Svar |
|---|---|
| `GET api/tjeneste/personer` | `{"hentet": "…", "personer": [person, …]}`, også inaktive |
| `GET api/tjeneste/personer/{id}` | `{"hentet": "…", "person": person}` |
| `GET api/tjeneste/adgangsgrupper` | `{"adgangsgrupper": [{"slug", "navn"}]}` |
| `GET healthz` | uten token: at tjenesten lever |

En person har `id`, `navn`, `mobil`, `epost`, `aktiv`, `roller`, `firma`,
`adgang` (`gruppe`, `gyldig_til`, null = uten sluttid) og `endret`. Utløpt
adgang er ikke med. Feil er JSON `{"feil": "…"}`.

## Backup

Kontakter har ikke eget volum og ingen data i containeren. Databasen dumpes
kryptert hver natt av Drengen `postgres` (`~/dev/postgres/backup-db.sh`), og
det er den backupen som gjelder. `.env` ligger utenfor Git.
