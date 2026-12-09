# Plan: Kontakter etappe 1

Grunnlaget er spesifikasjonen «2026 12 08 Design Spec og Stack for kode15 app
KONTAKTER Rev 1» (heretter *spesifikasjonen*). Den gjelder foran `README.md` og
`handover/HANDOVER.md`. Paragrafhenvisninger (§) viser til den.

Koder bygger de seks stegene etter hverandre uten å stoppe. Kontrollør prøver
`## Ferdig når` til slutt. Alt som står her, er bestemt. Det som var uklart, er
avgjort under `## Antakelser`.

## Målet

En admin under KODE15 AS logger inn med kode på SMS, legger inn firmaer og
personer, gir roller og adgang med sluttid, og sender en nøkkelinvitasjon
gjennom Drengen Nøkkel. Andre tjenester leser registeret gjennom et API med
token. Tjenesten kjører mot databasen `kontakter` i Drengen `postgres` og lager
tabellene selv ved oppstart.

## Arkitekturen

### Crates

Én crate, `tjeneste` (navnet beholdes fra malen), med både `src/lib.rs` og
`src/main.rs`, så prøvene i `tests/` kan bruke ruteren direkte.

| Crate | Bruk |
|---|---|
| `tokio` (full) | kjøretid |
| `axum` | HTTP-ruter, uttrekk av JSON og stier |
| `axum-extra` (feature `cookie`) | sesjonscookien |
| `tower` (feature `util`), `http-body-util` | bare i prøvene: `oneshot` mot ruteren |
| `sqlx` (features `runtime-tokio`, `tls-rustls`, `postgres`, `chrono`, `migrate`, `macros`) | PostgreSQL og migreringer. **`query!`-makroene brukes ikke.** Spørringer skrives med `sqlx::query`/`query_as` og `FromRow`. `sqlx::migrate!("./migrations")` er lov: den trenger ingen database ved kompilering |
| `reqwest` (features `json`, `rustls-tls`, uten standardfeatures) | GatewayAPI og Nøkkel |
| `serde`, `serde_json` | JSON |
| `sha2`, `hex` | hash av engangskode, sesjon og token |
| `rand` | engangskode og sesjonstoken |
| `chrono`, `chrono-tz` | tid, og «ut dagen» i norsk tid (`Europe/Oslo`) |
| `rust-embed` | flaten fra `frontend/dist` bygges inn i programmet |
| `tracing`, `tracing-subscriber` | logg til stdout. Filter `info,sqlx=warn`, så spørringer ikke logges |

`Cargo.lock` committes.

### Filstrukturen

| Sti | Innhold |
|---|---|
| `Cargo.toml`, `Cargo.lock` | crate `tjeneste` |
| `src/main.rs` | leser argumentene: ingen = tjeneren; `admin "<navn>" <mobil>`; `skjema`; `liksom-nokkel` |
| `src/lib.rs` | `app(tilstand) -> Router`, modulene |
| `src/konfig.rs` | leser miljøvariablene. Skriver aldri ut `DATABASE_URL` |
| `src/db.rs` | tilkobling med nye forsøk i 60 s, migreringer, logglinja om skjemaet |
| `src/feil.rs` | feiltypen. Alle feil blir JSON `{"feil": "…"}` med riktig status |
| `src/normaliser.rs` | mobil, e-post, orgnr og slug |
| `src/innlogging.rs` | engangskode, sesjon, grenser for forsøk, kravet om `X-Kontakter: 1`, uttrekket «innlogget admin» |
| `src/sms.rs` | GatewayAPI-klienten og logg-utgaven når `SMS_AKTIV=false` |
| `src/firma.rs`, `src/person.rs`, `src/adgangsgruppe.rs` | registeret |
| `src/adgang.rs` | hurtigvalgene, gi, forleng og avslutt |
| `src/hendelse.rs` | skriver og leser loggen (`hendelse`) |
| `src/nokkel.rs` | klienten mot Nøkkel: invitasjon og endret |
| `src/tjeneste_api.rs` | `api/tjeneste/…` med token |
| `src/web.rs` | serverer flaten fra `frontend/dist` |
| `src/admin_cli.rs` | `tjeneste admin` og `tjeneste skjema` |
| `src/liksom_nokkel.rs` | liksom-tjenesten for Nøkkel (bare for prøvene) |
| `migrations/0001_skjema.sql` | hele skjemaet (§4) |
| `tests/felles/mod.rs` | egen database per prøve, innlogging, liksom-tjenester |
| `tests/grunnmur.rs`, `tests/innlogging.rs`, `tests/register.rs`, `tests/adgang.rs`, `tests/integrasjoner.rs` | prøvene per steg |
| `frontend/` | Svelte 5 + TypeScript + Vite: `package.json`, `package-lock.json`, `vite.config.ts`, `svelte.config.js`, `tsconfig.json`, `index.html`, `src/main.ts`, `src/App.svelte`, `src/lib/api.ts`, `src/lib/tid.ts` (+ `tid.test.ts`), `src/visninger/*.svelte`, `src/komponenter/*.svelte`, `src/stil.css` |
| `web/` | bare profilen: `kode15.css` (uendret) og `kode15-app-logo.png`. `web/index.html` og `web/kode15-logo.png` fra malen fjernes |
| `e2e/` | Playwright-scenarioene for prøveutgaven: `package.json`, `package-lock.json`, `playwright.config.ts`, `scenarioer/*.spec.ts` |
| `compose.yaml` | den ekte containeren |
| `compose.prove.yaml`, `prove.sh` | prøveutgaven |
| `sjekk.sh` | sjekken |
| `.env.example`, `.dockerignore`, `.gitignore` | se under |

`.gitignore` får i tillegg: `frontend/node_modules/`, `frontend/dist/`,
`e2e/node_modules/`, `e2e/test-results/`, `prove-bilder/`.

`.dockerignore`: `.env`, `data/`, `.git/`, `target/`, `frontend/node_modules/`,
`frontend/dist/`, `e2e/`, `prove-bilder/`. `.env` skal aldri inn i
byggekonteksten.

### Hvordan Svelte bygges inn

- Vite har `root` = `frontend/`, `base: './'`, `outDir: 'dist'` og
  `publicDir: '../web'`. Da kommer `kode15.css` og `kode15-app-logo.png` med i
  `dist/` uendret, og `index.html` viser til dem relativt.
- Visningene byttes med `#/…`. API-kall skrives uten skråstrek foran
  (`api/personer`). `src/lib/api.ts` er den ene stedet som kaller `fetch`: den
  setter `X-Kontakter: 1` og `Content-Type` på endrende kall, og gjør
  `{"feil": …}` om til en melding visningen viser der feilen oppstod.
- All tid vises med `timeZone: 'Europe/Oslo'` satt uttrykkelig (nettleseren i
  prøvene går i UTC).
- Egen CSS i `src/stil.css` og i komponentene bruker bare `var(--k15-*)`.
- `web.rs` serverer `index.html` på `/` (med `Cache-Control: no-cache`),
  `assets/*`, `kode15.css` og `kode15-app-logo.png` fra `rust-embed`. Ukjente
  stier utenfor `api/` gir 404.
- Logoen er `kode15-app-logo.png` (domenet kode15.app), 58 px høy (42 px på
  mobil), med lenke til `https://kode15.app`. Kopien hentes ferdig nedskalert fra
  `/home/cadify/dev/regnskapssjef/web/kode15-app-logo.png` (en nedskalert kopi av
  fasiten i `raven-platform/webprofil-kode15/`). Den filen endres ikke.

### Dockerfile

Fire trinn:

1. **`flate`** (`node:24-slim`): `npm ci` på `package.json` og
   `package-lock.json`, så kopieres `frontend/` og `web/`, og
   `npm run check` (svelte-check), `npm run test` (vitest) og `npm run build`
   kjøres. Feiler en av dem, feiler bygget.
2. **`bygg`** (`rust:1-slim-trixie`): kopierer `Cargo.toml`, `Cargo.lock`,
   `src/`, `migrations/`, `tests/` og `frontend/dist` fra `flate`, og kjører
   `cargo build --release --locked`.
3. **`prove`** (fra `bygg`): `cargo test --release --locked --no-run`. Prøvene
   trenger en database, så de kjøres av `sjekk.sh`, ikke her.
4. **Kjøring** (`debian:trixie-slim`): `ca-certificates`, programmet som
   `/usr/local/bin/tjeneste`, `EXPOSE 8000`, `CMD ["tjeneste"]`.

### compose.yaml

- Tjenesten `kontakter`: `build: .`, `image: kontakter:latest`,
  `container_name: kontakter`, `restart: unless-stopped`, `init: true`,
  `env_file: .env`, `ports: "127.0.0.1:8000:8000"`.
- Nettene `drengr-nett` og `postgres-nett`, begge `external: true`. Ingen andre
  nett. `postgres-nett` har ingen vei ut, så GatewayAPI nås over `drengr-nett`.
- Ingen `volumes`.

### .env.example

Alle variablene fra §11, med verdier som bare viser formen, og en kommentar
over hver:

| Variabel | Form i `.env.example` | Når den mangler |
|---|---|---|
| `DATABASE_URL` | `postgres://kontakter:PASSORD@postgres:5432/kontakter` | tjenesten starter ikke |
| `BASE_URL` | `https://kontakter.kode15.app` | ingenting (bare logget ved start) |
| `COOKIE_SECURE` | `true` | `true` |
| `GATEWAYAPI_TOKEN` | tom | ingen SMS |
| `SMS_SENDER` | `KODE15` | ingen SMS |
| `SMS_AKTIV` | `false` | `false` |
| `TJENESTE_TOKEN` | tom | `api/tjeneste/…` svarer 503 |
| `NOKKEL_URL` | tom | «Nøkkeltjenesten er ikke koblet til» |
| `NOKKEL_TOKEN` | tom | som over |

Den ekte `.env` har `DATABASE_URL` og endres ikke av agentene.

### Datamodellen (migrations/0001_skjema.sql)

Hele skjemaet lages i steg 1, så tabellene i den ekte databasen er på plass fra
første bygging. Nye migreringer etter dette får neste nummer.

| Tabell | Felt og regler |
|---|---|
| `firma` | `id bigserial`, `navn text not null`, `orgnr text` (unik når satt: delvis unik indeks), `aktiv bool default true`, `opprettet`, `endret timestamptz` |
| `person` | `id bigserial`, `navn`, `firma_id` (fremmednøkkel, not null), `mobil` og `epost` (begge unike når satt), `mobil_bekreftet`, `epost_bekreftet bool default false`, `aktiv`, `opprettet`, `endret`. Sjekk: minst én av `mobil` og `epost` |
| `person_rolle` | `person_id`, `rolle`. Nøkkel (`person_id`, `rolle`). Sjekk: `admin`, `ansatt`, `student`, `leietager`, `leverandør`, `gjest` |
| `adgangsgruppe` | `slug` (nøkkel, sjekk `^[a-z0-9-]+$`), `navn` |
| `person_adgang` | `id bigserial`, `person_id`, `gruppe` (fremmednøkkel til `slug`), `gyldig_til timestamptz` (null = uten sluttid), `gitt_av` (person_id), `gitt timestamptz` |
| `invitasjon` | `id`, `person_id`, `sendt_av`, `tid`, `status` (`sendt` eller `feilet`), `melding` |
| `hendelse` | `id`, `tid`, `utfort_av` (person_id, null = kommandolinjen), `hva`, `gjelder` (for eksempel `person:12`), `detaljer jsonb`. Bare ID-er, feltnavn, roller og slugger. Aldri navn, mobil eller e-post |
| `engangskode` | `hash`, `person_id`, `utloper`, `forsok` |
| `sesjon` | `hash`, `person_id`, `utloper` |

Oppstart: `db.rs` teller migreringene i `_sqlx_migrations` før og etter, og
logger `Skjemaet er oppdatert: N nye migreringer, M i alt.` Ved en ny start er
N = 0.

`tjeneste skjema` er lesende: den skriver tabellene, migreringene som er kjørt,
og antall rader per tabell. Ingen innhold, og aldri `DATABASE_URL`.

### API-et

Alle stier er relative til roten av tjenesten. Endrende kall (POST, PUT) under
`api/` krever `X-Kontakter: 1`, ellers 403. Alle kall under `api/` unntatt
`api/kode`, `api/innlogging` og `api/tjeneste/…` krever sesjon, ellers 401.
Feil er alltid `{"feil": "…"}`.

| Kall | Hva |
|---|---|
| `GET healthz` | `{"tjeneste":"ok","database":"ok"}`, eller 503 med `"database":"feil"` |
| `POST api/kode` `{mobil}` | ber om kode. Samme svar uansett: 200 `{"melding":"Er nummeret registrert som admin, kommer en kode på SMS."}`. 429 over grensen |
| `POST api/innlogging` `{mobil, kode}` | riktig kode: 200 og cookien `kontakter_sesjon`. Ellers 401 `Koden er feil eller utløpt` |
| `POST api/utlogging` | sletter sesjonen og cookien |
| `GET api/meg` | `{id, navn, nokkel_koblet}` |
| `GET/POST api/firmaer`, `GET/PUT api/firmaer/{id}` | firmaer. `GET {id}` har personene i firmaet. `PUT` tar `navn`, `orgnr`, `aktiv` |
| `GET/POST api/personer`, `GET/PUT api/personer/{id}` | personer. `GET` tar `q`, `firma`, `rolle`, `inaktive=1`. `GET {id}` er personkortet: person, firma, roller, adgang (også utløpt), invitasjoner |
| `POST api/personer/{id}/adgang` `{gruppe, valg, gyldig_til?}` | gi adgang, eller forleng den som løper i samme gruppe |
| `POST api/adgang/{id}/forleng` `{valg, gyldig_til?}`, `POST api/adgang/{id}/avslutt` | forleng fra nå, avslutt nå |
| `POST api/personer/{id}/invitasjon` | nøkkelinvitasjonen |
| `GET/POST api/adgangsgrupper`, `PUT api/adgangsgrupper/{slug}` | liste, ny, endre navn |
| `GET api/logg` | hendelsene, nyeste først, med navnet på den som gjorde det slått opp ved visning |
| `GET api/tjeneste/personer`, `…/personer/{id}`, `…/adgangsgrupper` | §9, med `Authorization: Bearer {TJENESTE_TOKEN}` |

`valg` er `1t`, `4t`, `ut-dagen`, `1u`, `1m`, `uten` eller `tid` (med
`gyldig_til` i RFC 3339).

Sesjonscookien settes uten `Path`. Da blir stien katalogen til kallet,
`/api` på roten og `/web/api` under Ravnkodr, og cookien følger alle
`api/`-kall i begge tilfeller. Derfor ligger `api/innlogging` rett under `api/`.

## Prøveutgaven for Kontrollør

Prøveutgaven er et eget Compose-prosjekt med navnet `kontakter-prove`, fra
`compose.prove.yaml`, og styres bare med `prove.sh`. Den bruker ikke `.env`, når
ikke `postgres-nett` eller `drengr-nett`, og kan ikke nå den ekte containeren
eller databasen.

### compose.prove.yaml

- Toppnivå `name: kontakter-prove`.
- **`kontakter-prove`**: `build: .`, `image: kontakter-prove:latest`,
  `container_name: kontakter-prove`, `ports: "127.0.0.1:8001:8000"`, nettet
  `kontakter-prove-nett`, `depends_on` databasen (`service_healthy`). Ingen
  `env_file`, ingen `restart`. Miljøet står ordrett i fila:
  - `DATABASE_URL=postgres://kontakter:prove@kontakter-prove-db:5432/kontakter`
  - `BASE_URL=http://127.0.0.1:8001`
  - `COOKIE_SECURE=false`
  - `SMS_AKTIV=false`, `GATEWAYAPI_TOKEN=` og `SMS_SENDER=` tomme
  - `TJENESTE_TOKEN=prove-tjeneste-token`
  - `NOKKEL_URL=${PROVE_NOKKEL_URL-http://kontakter-prove-nokkel:8100}` (den
    eneste interpolasjonen i fila)
  - `NOKKEL_TOKEN=prove-nokkel-token`
- **`kontakter-prove-db`**: `image: postgres:18`,
  `container_name: kontakter-prove-db`, `POSTGRES_USER=kontakter`,
  `POSTGRES_PASSWORD=prove`, `POSTGRES_DB=kontakter`, volumet
  `kontakter-prove-data` på `/var/lib/postgresql` (stien for PostgreSQL 18),
  `healthcheck` med `pg_isready -U kontakter -d kontakter`, ingen porter.
- **`kontakter-prove-nokkel`** (fra steg 5): `image: kontakter-prove:latest`,
  `pull_policy: never`, `container_name: kontakter-prove-nokkel`,
  `command: ["tjeneste", "liksom-nokkel"]`, `NOKKEL_TOKEN=prove-nokkel-token`,
  `ports: "127.0.0.1:8101:8100"`.
- Nettet `kontakter-prove-nett` (`name:` satt, ikke `external`). Volumet
  `kontakter-prove-data` (`name:` satt).

### prove.sh

Alle `docker compose`-kall i skriptet er
`docker compose --env-file /dev/null -p kontakter-prove -f compose.prove.yaml …`,
så `.env` aldri leses, heller ikke til interpolasjon.

| Kommando | Hva den gjør |
|---|---|
| `bash prove.sh opp` | bygger og starter med `up -d --build --wait`, venter til `http://127.0.0.1:8001/healthz` svarer (høyst 90 s), og skriver adressen, tokenene for prøving og hvordan prøve-admin lages |
| `bash prove.sh opp uten-nokkel` | det samme, med `PROVE_NOKKEL_URL=` tom, så `NOKKEL_URL` er tom. Kjøres etter `ned`, eller over en som kjører (containeren lages på nytt) |
| `bash prove.sh kode` | skriver siste linje med `Engangskode for person` fra `docker logs kontakter-prove` |
| `bash prove.sh nettleser` | kjører Playwright-scenarioene i `e2e/` mot prøveutgaven og lagrer bildene i `prove-bilder/` |
| `bash prove.sh ned` | `down -v --remove-orphans`, `docker image rm kontakter-prove:latest`, og ser etter at ingen container, nett eller volum med navnet `kontakter-prove` står igjen. Skriver `Prøveutgaven er fjernet.` eller hva som står igjen, og avslutter da med 1 |

Skriptet stopper med en melding hvis det blir bedt om noe annet enn disse.

### Prøve-admin og koden

1. `docker exec kontakter-prove tjeneste admin "Prøve Admin" 40000001`
   svarer `Admin opprettet: person <id> i firma <id> (KODE15 AS).` Nummeret er
   oppdiktet, og ingen SMS sendes.
2. `curl -s -X POST -H 'X-Kontakter: 1' -H 'Content-Type: application/json' -d '{"mobil":"40000001"}' http://127.0.0.1:8001/api/kode`
3. `bash prove.sh kode` gir linja fra loggen:
   `SMS_AKTIV=false, ingen SMS sendt. Engangskode for person <id>: <seks siffer>`.
   Linja har person-ID-en, ikke nummeret.
4. `curl -s -c /tmp/kp.jar -X POST -H 'X-Kontakter: 1' -H 'Content-Type: application/json' -d '{"mobil":"40000001","kode":"<koden>"}' http://127.0.0.1:8001/api/innlogging`
   Deretter brukes `-b /tmp/kp.jar` på alle kall som krever sesjon.

### Nettleseren for prøveutgaven

Nettleseren i Ravnkodr når bare den ekte containeren `kontakter`. Flaten med data
prøves derfor med Playwright i `bash prove.sh nettleser`:

- Skriptet lager en egen admin for nettleseren hvis den mangler
  (`tjeneste admin "Nettleser Admin" 40000002`), så grensen for kode på
  40000001 ikke brukes opp. Det følger `docker logs -f kontakter-prove` inn i
  `prove-bilder/kontakter-prove.log` i bakgrunnen, og stopper det med `trap`.
- Playwright logger inn én gang i et globalt oppsett (scenario `e01`), leser
  koden fra loggfila, og gjenbruker sesjonen (`storageState`) i de andre
  scenarioene.
- Containeren heter `kontakter-prove-nettleser`, kjøres med `--rm` på
  `kontakter-prove-nett`, fra et fast versjonert `mcr.microsoft.com/playwright`-image
  som passer `@playwright/test` i `e2e/package.json`, med `e2e/` og
  `prove-bilder/` montert. Den kjører `npm ci` og så scenarioene. Adressen er
  `http://kontakter-prove:8000/`. Liksom-Nøkkel nås som
  `http://kontakter-prove-nokkel:8100`.
- Hvert scenario tar et bilde: `prove-bilder/<scenario>.png`. Utskriften viser
  hvert scenario som bestått eller feilet.

Scenarioene (de bygges i stegene som står i parentes):

| Scenario | Hva det gjør og viser |
|---|---|
| `e01-innlogging` (1, 2) | innloggingen med logoen for kode15.app; mobil og kode; personlista vises |
| `e02-firma` (3) | nytt firma, rediger, deaktiver |
| `e03-privatperson` (3) | ny person med «Privatperson» avkrysset; firmaet med personens navn står i firmalista |
| `e04-duplikat` (3) | samme mobil på en ny person; meldingen «Mobilnummeret er alt registrert på en annen person» står ved feltet |
| `e05-adgang-to-trykk` (4) | på personkortet: «Gi adgang», så «1 time»; raden viser «utløper om 59 minutter» (eller 60) |
| `e06-sluttid` (4) | «uten sluttid»; «velg dato og klokkeslett» 45 min fram («utløper om 44 minutter» eller 45); forleng med «4 timer» gir formen «utløper DD.MM. kl. HH.MM»; «Avslutt nå» gir en grå rad med «utløpt» |
| `e07-gjest` (4) | for en gjest er «uten sluttid» ikke å velge, og ingen tid er forvalgt |
| `e08-utloper-i-dag` (4) | personlista merker personen med adgang som løper ut i dag |
| `e09-invitasjon` (5) | liksom i modus `ok`: «Nøkkelinvitasjonen er sendt»; modus `feil`: feilmeldingen fra liksom-tjenesten; begge står i lista over invitasjoner |
| `e10-logg` (3, 5) | loggen viser «Prøve Admin» og hva som ble gjort, nyeste først |

## Hvordan sjekk.sh virker

`bash sjekk.sh` er grønn bare når alt under går:

1. **Statiske prøver** i skallet, før bygging:
   - ingen adresse fra roten i `frontend/index.html` og `frontend/src`
     (`src="/`, `href="/`, `fetch('/`, `'/api`);
   - `var(--` i `frontend/src` brukes bare med `--k15-`;
   - `compose.yaml` har begge nettene som `external`, porten
     `127.0.0.1:8000:8000`, og ingen `volumes`;
   - `compose.prove.yaml` har ingen `env_file`, ingen av `postgres-nett` og
     `drengr-nett`, og ingen `${` utenom `PROVE_NOKKEL_URL`;
   - `git ls-files .env` er tom.
2. **Bygget**: `docker build --target prove -t kontakter-sjekk:latest .` Dette
   kjører også `npm run check`, `npm run test` og `npm run build` (trinnet
   `flate`) og kompilerer Rust-prøvene.
3. **Midlertidig database**: med `N=$$` lages nettet `kontakter-sjekk-nett-$N`,
   volumet `kontakter-sjekk-data-$N` og containeren `kontakter-sjekk-db-$N`
   (`postgres:18`, volum på `/var/lib/postgresql`, superbruker `kontakter`,
   passord `sjekk`). Skriptet venter på `pg_isready` (høyst 60 s).
4. **Rust-prøvene**: `docker run --rm --name kontakter-sjekk-prove-$N --network kontakter-sjekk-nett-$N -e TEST_DATABASE_URL=postgres://kontakter:sjekk@kontakter-sjekk-db-$N:5432/postgres kontakter-sjekk:latest cargo test --release --locked`.
   Hjelperen i `tests/felles` lager en ny database per prøve (`CREATE DATABASE
   t_<tilfeldig>`) og kjører migreringene der. Den nekter å kjøre hvis vertsnavnet
   ikke begynner med `kontakter-sjekk-db`, og prøvene feiler (hopper ikke over)
   hvis `TEST_DATABASE_URL` mangler.
5. **Rydding**: `trap rydd EXIT INT TERM` fjerner containerne, nettet og volumet
   med `$N` i navnet, også når noe feiler. Til slutt ser skriptet etter at ingen
   container, nett eller volum med `kontakter-sjekk` i navnet står igjen.
6. **Prøve av ryddingen**: `SJEKK_TVING_FEIL=1 bash sjekk.sh` avbryter med
   avslutningskode 1 rett etter at databasen er startet. Ryddingen skal likevel
   gå.

Feiler noe, skrives slutten av utskriften (60 linjer) og
`Sjekken er rød: …` med hvilket ledd som feilet. Grønn: `Sjekken er grønn:
koden bygger, og prøvene går.` Sjekken bruker aldri `.env`, `postgres`,
`postgres-nett` eller `drengr-nett`.

## Arbeidsgangen i hvert steg

1. Bygg det steget sier, og legg prøvene i sjekken.
2. `bash sjekk.sh` er grønn.
3. Commit med meldingen steget oppgir, og `git push`.
4. Bygg og start den ekte containeren: `docker compose up -d --build`. Se at
   `curl -s 127.0.0.1:8000/healthz` gir `{"tjeneste":"ok","database":"ok"}`.
   Ingen andre kall som skriver, gjøres mot den ekte.
5. Fra steg 3: `bash prove.sh opp`, `bash prove.sh nettleser`, og
   `bash prove.sh ned` når steget er prøvd.

## Steg 1: Grunnmuren

**Bygges:**
- Malens `src/main.rs` (puls og trykk) erstattes. `web/index.html` og
  `web/kode15-logo.png` fjernes. `web/kode15-app-logo.png` legges inn.
- `konfig.rs`, `db.rs` (tilkobling, migreringer, logglinja), `feil.rs`,
  `web.rs`, `healthz`, `tjeneste skjema`, logging med `tracing`.
- Hele skjemaet i `migrations/0001_skjema.sql`.
- Svelte-skallet: topplinje med logoen, tittelen «Kontakter» og en tom
  innloggingsvisning. `src/lib/api.ts`.
- Dockerfile med fire trinn, `compose.yaml`, `.env.example`, `.dockerignore`,
  `.gitignore`.
- `sjekk.sh` med alt over, `compose.prove.yaml` (app og database), `prove.sh`
  med `opp`, `ned`, `kode`, `nettleser`, og `e2e/` med scenarioet `e01`
  (innloggingen vises).

**Filer:** `Cargo.toml`, `Cargo.lock`, `src/main.rs`, `src/lib.rs`,
`src/konfig.rs`, `src/db.rs`, `src/feil.rs`, `src/web.rs`,
`src/admin_cli.rs`, `migrations/0001_skjema.sql`, `frontend/…`, `web/`,
`Dockerfile`, `compose.yaml`, `compose.prove.yaml`, `prove.sh`, `sjekk.sh`,
`e2e/…`, `.env.example`, `.dockerignore`, `.gitignore`, `tests/felles/mod.rs`,
`tests/grunnmur.rs`.

**Prøver i sjekken:**
- `healthz` svarer `ok` for tjeneste og database.
- Migreringene mot en tom database lager de ni tabellene. Andre gang er det 0 nye.
- `/` er HTML med bare relative adresser; `kode15.css` er `text/css`;
  `kode15-app-logo.png` er `image/png`; en ukjent sti gir 404.
- `api/…` uten sesjon gir 401 som JSON (en plassholder-rute er nok i steg 1).
- vitest: `api.ts` setter `X-Kontakter: 1` på POST og gjør `{"feil"}` om til
  meldingen.
- de statiske prøvene og ryddeprøven.

**Commit:** `Grunnmur: axum, PostgreSQL-skjema, Svelte-flate, sjekk og prøveutgave`

Etter denne byggingen er tabellene laget i den ekte databasen `kontakter`.

## Steg 2: Innloggingen

**Bygges (§6):**
- `normaliser.rs`: mobil (fjern mellomrom og bindestrek; `00` foran blir `+`;
  åtte siffer blir `+47…`; ellers `+` og 8–15 siffer, eller 400
  «Mobilnummeret er ikke gyldig»). E-post: trimmet, små bokstaver, må ha `@`.
- `tjeneste admin "<navn>" <mobil>`: lager firmaet `KODE15 AS` hvis det mangler,
  og personen med rollen `admin`. Finnes nummeret alt under KODE15 AS, får
  personen rollen `admin` og blir aktiv. Finnes det under et annet firma, stopper
  kommandoen med en melding og avslutningskode 1. Hendelsen `admin.opprettet`
  med `utfort_av` = null. Utskriften har ID-ene, aldri nummeret.
- `api/kode`: bare aktive personer med rollen `admin` i det aktive firmaet
  `KODE15 AS` får kode. Seks siffer fra `rand`, lagres som sha256 av
  `person_id:kode`, gjelder ti minutter. En ny kode gjør de forrige ugyldige.
  Svaret er det samme uansett. Grenser: tre kall per nummer og tjue per
  avsenderadresse på 15 minutter, i minnet; over grensen 429
  «For mange forsøk. Vent litt og prøv igjen.»
- `sms.rs`: med `SMS_AKTIV=true` og både `GATEWAYAPI_TOKEN` og `SMS_SENDER`:
  `POST https://gatewayapi.com/rest/mtsms` med `Authorization: Token …`,
  `sender`, `message` og `recipients[{msisdn}]` (som i `nokkel/server/src/sms.rs`),
  frist ti sekunder. Teksten er «Koden din til Kontakter er 123456. Den gjelder i
  10 minutter.», uten lenke. Med `SMS_AKTIV=false`: logglinja over. Med
  `SMS_AKTIV=true` men token eller avsender tom: advarsel ved start, ingen SMS,
  og koden logges ikke. Adressen til GatewayAPI kan settes i koden for
  prøvene, ikke fra miljøet.
- `api/innlogging`: fem forsøk per kode; etter femte feil er koden ugyldig.
  Riktig kode sletter koden, lager en sesjon (32 tilfeldige byte, sha256 lagret,
  12 timer), setter `mobil_bekreftet`, og sender cookien `kontakter_sesjon`
  med `HttpOnly`, `SameSite=Strict`, og `Secure` når `COOKIE_SECURE` ikke er
  `false`. Hendelsen `innlogging`.
- Uttrekket «innlogget admin» slår opp sesjonen på hvert kall og krever at
  personen fortsatt er aktiv admin i KODE15 AS. `X-Kontakter: 1` kreves på alle
  endrende kall under `api/`, også innloggingen.
- `api/utlogging`, `api/meg`.
- Flaten: innloggingen (mobil, så kode), topplinje med navnet og «Logg ut»,
  ruting med `#/…`. Etter innlogging vises `#/personer` (tom i dette steget).

**Filer:** `src/normaliser.rs`, `src/innlogging.rs`, `src/sms.rs`,
`src/admin_cli.rs`, `src/hendelse.rs`, `src/lib.rs`, `src/main.rs`,
`frontend/src/visninger/Innlogging.svelte`, `frontend/src/App.svelte`,
`tests/innlogging.rs`, `e2e/scenarioer/e01-innlogging.spec.ts`.

**Prøver i sjekken:**
- `412 34 567`, `41234567`, `+47 412 34 567` og `0047 41234567` blir
  `+4741234567`; ugyldige nummer gir feil.
- `tjeneste admin` lager KODE15 AS første gang og ikke andre gang.
- Kjent og ukjent nummer gir byte-likt svar; bare kjent admin får kode (fanget
  av en liksom-SMS i prøven).
- En person med `admin` i et annet firma, og en inaktiv admin, får ingen kode.
- Fjerde kall for samme nummer gir 429.
- Feil kode fem ganger gjør også riktig kode ugyldig. En kode med utløpt tid
  (satt rett i prøvedatabasen) avvises.
- Riktig kode gir cookien med de tre attributtene, og `mobil_bekreftet` er satt.
- `COOKIE_SECURE=false` gir cookien uten `Secure`.
- Endrende kall uten `X-Kontakter` gir 403; uten sesjon 401; en deaktivert
  admins sesjon gir 401.
- GatewayAPI-klienten mot en lokal liksom-server: riktig header og JSON, og
  teksten har verken `http` eller `www`.
- Ingen logglinje har nummeret eller navnet.

**Commit:** `Innlogging: engangskode på SMS, sesjon og første admin fra kommandolinjen`

## Steg 3: Registeret

**Bygges (§4, §7):**
- Firmaer: liste, nytt, rediger, deaktiver/aktiver, personene i firmaet. Orgnr
  uten mellomrom, ni siffer, unikt. Et firma med aktive personer kan ikke
  deaktiveres (400 «Firmaet har aktive personer»). `KODE15 AS` kan ikke få nytt
  navn eller deaktiveres (400).
- Personer: liste med søk (`q` i navn, mobil, e-post og firmanavn) og filter på
  firma og rolle; inaktive skjult uten `inaktive=1`. Ny person, rediger,
  deaktiver/aktiver. Firma er påkrevd: nøyaktig ett av `firma_id`,
  `nytt_firma {navn, orgnr?}` eller `privatperson: true`, ellers 400
  «Personen må høre til et firma». «Privatperson» lager et firma med personens
  navn, i samme transaksjon. Minst én av mobil og e-post. Flere roller.
  Ny mobil eller e-post nullstiller `…_bekreftet`. En admin kan ikke
  deaktivere seg selv eller ta fra seg rollen `admin`.
- Klare feil: «Mobilnummeret er alt registrert på en annen person»,
  «E-postadressen er alt registrert på en annen person»,
  «Organisasjonsnummeret er alt registrert på et annet firma».
- Adgangsgrupper: liste, ny (`slug`, `navn`), endre navn. Slug kan ikke endres.
- Logg: `api/logg` og visningen. Hver endring skriver en hendelse
  (`firma.opprettet`, `firma.endret`, `person.opprettet`, `person.endret`,
  `person.deaktivert`, `adgangsgruppe.opprettet`, `adgangsgruppe.endret` …)
  med feltnavnene som ble endret i `detaljer`.
- `person.endret` (tidspunktet) oppdateres også når roller endres.
- Flaten: `#/personer`, `#/personer/{id}` (personkortet uten adgang),
  `#/ny-person`, `#/firmaer`, `#/firmaer/{id}`, `#/adgangsgrupper`, `#/logg`.
  Feilen vises ved feltet eller skjemaet der den oppstod.

**Filer:** `src/firma.rs`, `src/person.rs`, `src/adgangsgruppe.rs`,
`src/hendelse.rs`, `src/normaliser.rs`, `src/lib.rs`,
`frontend/src/visninger/{Personer,Personkort,NyPerson,Firmaer,Firma,Adgangsgrupper,Logg}.svelte`,
`tests/register.rs`, `e2e/scenarioer/e02…e04, e10`.

**Prøver i sjekken:**
- Firma: opprett, endre, deaktiver; med aktiv person avvist; orgnr unikt og
  valgfritt; KODE15 AS beskyttet.
- Person uten firma avvises; uten både mobil og e-post avvises.
- Privatperson lager firmaet med personens navn.
- Samme mobil (også `412 34 567` mot `+47 412 34 567`) og samme e-post (også med
  store bokstaver) avvises med meldingene over.
- Flere roller lagres og vises; ukjent rolle avvises.
- Søk og filter på firma og rolle.
- Slug med store bokstaver eller mellomrom avvises.
- `hendelse.detaljer` har aldri navnet, mobilen eller e-posten fra prøven.
- Alle nye ruter gir 401 uten sesjon og 403 uten `X-Kontakter`.

**Commit:** `Registeret: firmaer, personer, roller, adgangsgrupper og logg`

## Steg 4: Adgang med sluttid

**Bygges (§5):**
- Hurtigvalgene regnes ut på tjeneren, fra nå: `1t`, `4t`, `ut-dagen`
  (kl. 23.59 i dag, norsk tid), `1u` (sju døgn), `1m` (samme dato neste måned),
  `uten`, og `tid` (må være fram i tid).
- Gi adgang: aktiv person, gruppe som finnes. Har personen en løpende adgang i
  samme gruppe, forlenges den i stedet. Har personen rollen `gjest` eller
  `leverandør`, avvises `uten` med 400 «Gjest og leverandør må ha en sluttid».
- Forleng (fra nå) og avslutt (sluttid = nå) på en løpende adgang. En utløpt
  adgang endres ikke; den gis på nytt som en ny rad.
- Deaktiveres en person, settes sluttiden på alle løpende adganger til nå (B5).
- Personkortet: adgangene med tiden som er igjen i klartekst, løpende først,
  utløpte under, gråtonet. «Gi adgang» åpner gruppevalget (første gruppe
  forvalgt) og hurtigvalgene; ett trykk på et hurtigvalg gir adgangen. For
  andre roller enn gjest og leverandør er «uten sluttid» forvalgt; for dem er
  ingen forvalgt, og «uten sluttid» er ikke å velge. Hver løpende adgang har
  hurtigvalgene for forleng og «Avslutt nå».
- `frontend/src/lib/tid.ts`: «utløper om N minutter» (under 60 minutter; «1
  minutt» i entall), ellers «utløper DD.MM. kl. HH.MM» i norsk tid,
  «uten sluttid», «utløpt».
- Personlista viser «Adgang utløper i dag kl. HH.MM» for personer med en
  adgang som løper ut før midnatt norsk tid, og har filteret «Utløper i dag».
- Hendelsene `adgang.gitt`, `adgang.forlenget`, `adgang.avsluttet`.

**Filer:** `src/adgang.rs`, `src/person.rs`, `src/lib.rs`,
`frontend/src/lib/tid.ts`, `frontend/src/lib/tid.test.ts`,
`frontend/src/komponenter/{Adgang,Hurtigvalg}.svelte`,
`frontend/src/visninger/{Personkort,Personer}.svelte`, `tests/adgang.rs`,
`e2e/scenarioer/e05…e08`.

**Prøver i sjekken:**
- Hvert hurtigvalg gir riktig `gyldig_til` mot en fast «nå», også «ut dagen»
  over sommertid og vintertid.
- Gjest og leverandør: `uten` avvises, både ved gi og forleng.
- Forleng regnes fra nå; avslutt setter sluttiden til nå.
- En ny adgang i en gruppe med løpende adgang lager ikke en ny rad.
- Deaktivering avslutter alle løpende adganger.
- `tid` bakover i tid avvises.
- vitest for `tid.ts`: 42 minutter, 1 minutt, en dato, `null`, utløpt.

**Commit:** `Adgang med sluttid: hurtigvalg, forleng, avslutt og utløpt`

## Steg 5: Integrasjonene

**Bygges (§8, §9):**
- `api/tjeneste/…`: tom `TJENESTE_TOKEN` gir 503 «API-et er stengt»; mangler
  eller feil token gir 401; tokenet sammenlignes som sha256-hash. Personene
  i formen fra §9, også inaktive; bare adganger som ikke er utløpt
  (`gyldig_til` er null eller etter nå, regnet i spørringen); `hentet` er nå.
  Ukjent id 404, id som ikke er et tall 400.
- `nokkel.rs`: «koblet» når både `NOKKEL_URL` og `NOKKEL_TOKEN` er satt.
  Invitasjonen: personen er aktiv, har mobil, og har minst én løpende adgang
  eller rollen `admin`, ellers 400 med hva som mangler. `POST
  {NOKKEL_URL}/api/kontakter/invitasjon` med `Bearer` og `{"person_id": …}`,
  frist ti sekunder. `{"sendt": true}` lagres som `sendt`; alt annet
  (`sendt: false`, annen status, tidsavbrudd) lagres som `feilet` med
  meldingen. Svaret viser resultatet med en gang. Ingen nye forsøk i
  bakgrunnen. Ikke koblet: 400 «Nøkkeltjenesten er ikke koblet til», ingen rad.
- `endret`: når roller, adgang, mobil eller `aktiv` endres, sendes
  `POST {NOKKEL_URL}/api/kontakter/endret` etter commit, i bakgrunnen, én gang.
  Feiler det, logges `Nøkkel svarte ikke på endret for person <id>`, og
  endringen står.
- `tjeneste liksom-nokkel` på port 8100: de to rutene over (401 uten riktig
  `Bearer`), `PUT /liksom/modus` med `ok`, `feil` eller `nede` (`nede` = 503),
  `GET /liksom/modus`, og `GET /liksom/mottatt` med stien, `person_id` og tiden
  for hvert kall. `feil` svarer `{"sendt": false, "feil": "Liksom-feil: nøkkelen
  ble ikke sendt"}`.
- Tjenesten `kontakter-prove-nokkel` i `compose.prove.yaml`.
- Personkortet: knappen «Send en nøkkelinvitasjon», eller teksten
  «Nøkkeltjenesten er ikke koblet til» (fra `api/meg`), resultatet og lista over
  invitasjoner.

**Filer:** `src/tjeneste_api.rs`, `src/nokkel.rs`, `src/liksom_nokkel.rs`,
`src/main.rs`, `src/person.rs`, `src/adgang.rs`, `src/lib.rs`,
`compose.prove.yaml`, `frontend/src/visninger/Personkort.svelte`,
`tests/integrasjoner.rs`, `e2e/scenarioer/e09…e10`.

**Prøver i sjekken:**
- Tjeneste-API: 503 uten token i konfigurasjonen, 401 uten og med feil token,
  200 med riktig, formen fra §9, inaktive med, utløpt adgang ute (rad satt et
  sekund bak i tid), uten sluttid som `null`, 404 og 400.
- Invitasjon mot liksom-tjenesten i prosess: `sendt`, `feilet` med melding,
  tidsavbrudd (fristen kortet ned i prøven), og «ikke koblet» uten rad.
- Invitasjon avvises for inaktiv person, person uten mobil, og person uten
  adgang og uten admin.
- `endret` sendes ved rolle, adgang, mobil og aktiv, ikke ved navn; en
  mottaker som er nede stopper ikke endringen.

**Commit:** `Integrasjoner: API for tjenester og nøkkelinvitasjon mot Nøkkel`

## Steg 6: Overtakelsen

**Skrives:**
- `README.md`: intro; `## Lenker` rett etter introen (norm «lenker»), med
  GitHub-repo 🔒, Web-UI 🔒 (under `/web/` i Ravnkodr og
  `https://cadify104raven.tail14de1b.ts.net:8446/`), `https://kontakter.kode15.app`
  🌐 (når pekerne er sendt), healthcheck 🔒 `http://127.0.0.1:8000/healthz`,
  tjeneste-API 🔒 `http://kontakter:8000/api/tjeneste/` (bare på `drengr-nett`),
  GatewayAPI-panelet 🔒. Avsnittene: hva Kontakter er; kjøre og sjekke
  (`docker compose up -d --build`, `bash sjekk.sh`); prøveutgaven
  (`prove.sh`); konfigurasjonen (tabellen over `.env`); første admin
  (`docker exec kontakter tjeneste admin …`); API-et; **backup**: databasen
  dumpes kryptert hver natt av Drengen `postgres`
  (`~/dev/postgres/backup-db.sh`), Kontakter har ingen egen backup og ingen
  data i containeren.
- `handover/HANDOVER.md`: «Hva dette er» etter §1, og punktene for etappe 1 (ett
  per minstekrav og per steg), huket av med dato når de er levert og prøvd. Det
  som står igjen til brukeren, uten hake. «Ikke i etappe 1» fra §3.
- `handover/2026-12-09-pekere-etappe-1.md` (datoen den skrives): pekerne, hver
  med mottaker, hva som bestilles, og hvorfor:
  - **`deploi-dns`**: A-post for `kontakter.kode15.app` til den offentlige
    adressen (VIP 104, som de andre i kode15.app).
  - **`web-gateway`**: rute for `kontakter.kode15.app` til `kontakter:8000` på
    `drengr-nett`, og ingen rute for `/api/tjeneste/` utenfra (svar 404).
  - **`raven-platform`**: Kontakter føres opp under «Brukes av» i
    `docs/kontoer/gatewayapi.md`, med eget token i `.env` i `kontakter` og
    avsenderen.
  - **Nøkkel**: lage `POST /api/kontakter/invitasjon` og
    `POST /api/kontakter/endret` med `Authorization: Bearer {NOKKEL_TOKEN}`,
    `{"person_id": …}`, svar `{"sendt": true}` eller `{"sendt": false, "feil":
    "…"}` innen ti sekunder; lese personene fra
    `http://kontakter:8000/api/tjeneste/…` med `TJENESTE_TOKEN` over
    `drengr-nett`, og håndheve sluttiden selv; oppgi adressen som blir
    `NOKKEL_URL`.
- `.env.example` gått gjennom mot tabellen over.

**Gjøres:** etter siste bygging startes den ekte containeren én gang til med
`docker restart kontakter`, så siste logglinje om skjemaet viser at en ny start
ikke endrer noe. Prøveutgaven tas ned.

**Prøver i sjekken:** de statiske prøvene ser i tillegg etter at `.env.example`
har alle ni variablene, og at `README.md` har `## Lenker` og et avsnitt om
backup.

**Commit:** `Overtakelse: README, HANDOVER, pekere og .env.example`

## Antakelser

1. Rollene lagres slik spesifikasjonen skriver dem, også `leverandør` med ø.
2. Firmaet `KODE15 AS` kjennes på navnet, nøyaktig slik. Det kan ikke få nytt
   navn eller deaktiveres fra flaten, så innloggingen ikke kan brytes ved et
   uhell.
3. Firma-admin i andre firmaer er bare en rolle, uten innlogging (B4).
4. «Ut dagen» er kl. 23.59 i dag, norsk tid. «1 måned» er samme dato neste
   måned. «Velg dato og klokkeslett» må være fram i tid; det er ingen nedre
   grense.
5. Tiden i klartekst: under 60 minutter «utløper om N minutter», ellers
   «utløper DD.MM. kl. HH.MM».
6. En person har høyst én løpende adgang per gruppe. Å gi adgang i en gruppe
   med løpende adgang forlenger den. Utløpte adganger endres ikke.
7. Regelen om sluttid for gjest og leverandør gjelder når adgang gis eller
   forlenges. Adganger som finnes, endres ikke når rollen endres.
8. Deaktiveres en person, avsluttes alle løpende adganger. Et firma kan bare
   deaktiveres uten aktive personer (B5). En person kan aktiveres igjen; adgangen
   må da gis på nytt.
9. En admin kan ikke deaktivere seg selv eller ta fra seg rollen `admin`.
10. En person kan ha null roller.
11. Orgnr lagres uten mellomrom og må være ni siffer. E-post må ha `@`.
12. Grensene for kode: tre per nummer og tjue per avsenderadresse per 15
    minutter, i minnet (nullstilles ved omstart). Avsenderadressen er
    TCP-adressen; bak web-gateway deler alle den samme, og grensen per nummer
    er da den som virker.
13. Sesjonen varer 12 timer fra innlogging, og krever på hvert kall at personen
    fortsatt er aktiv admin i KODE15 AS.
14. `BASE_URL` leses og logges ved start, men brukes ikke til noe i etappe 1.
15. `SMS_AKTIV` mangler = `false`. `COOKIE_SECURE` mangler = `true`.
    `SMS_AKTIV=true` uten token eller avsender gir en advarsel, ingen SMS og
    ingen kode i loggen.
16. Nøkkel er koblet når både `NOKKEL_URL` og `NOKKEL_TOKEN` er satt. Ingen
    adgangsgrupper legges inn på forhånd (B6).
17. `endret` sendes etter commit, én gang, ikke ved endring av navn eller
    e-post. `person.endret` (tidspunktet) oppdateres når roller eller adgang
    endres, så de som leser API-et ser det.
18. Feil i admin-API-et: 400 for alt som er feil i det som sendes (også
    duplikater), 401, 403 for manglende `X-Kontakter`, 404 og 429.
19. Ravnkodr sender `Cookie` og `Set-Cookie` gjennom under `/web/`. Gjør den
    ikke det, virker innloggingen bare på roten og på kontakter.kode15.app.
    Det prøves av brukeren ved første innlogging.
20. Nettleseren i Ravnkodr når bare den ekte containeren. Flaten med data prøves
    derfor med Playwright mot prøveutgaven (`prove.sh nettleser`).
21. Logoen er en ferdig nedskalert kopi fra `regnskapssjef/web/`.
22. Hele skjemaet lages i steg 1. `healthz` spør databasen.
23. Tjeneste-API-et har ingen sidedeling i etappe 1.
24. Prøvenumrene (for eksempel 40000001) er oppdiktet. Med `SMS_AKTIV=false`
    sendes ingenting.

## Grenser

Ingen agent gjør dette:

- sender ekte SMS (`SMS_AKTIV=true` settes aldri av en agent);
- kobler til den ekte Nøkkel (`NOKKEL_URL` står tom i `.env`; prøvene bruker
  liksom-tjenesten);
- sender DNS eller rute. Pekerne skrives bare i `handover/`, og andre repoer
  endres ikke;
- rører containeren `postgres`, nettet `postgres-nett` eller volumet
  `postgres-data`, eller containere, image og volumer til andre Prosjekter
  (også `nokkel`). Imaget `postgres:18` fjernes aldri;
- leser `.env` inn i samtalen eller skriver ut `DATABASE_URL`. Det betyr også:
  ingen `cat .env`, ingen `docker compose config`, ingen `docker inspect`
  uten `--format` som utelater miljøet, ingen `env`/`printenv` i containeren.
  Om variabelen er satt, sjekkes med
  `docker exec kontakter sh -c 'test -n "$DATABASE_URL" && echo satt'`;
- legger oppdiktede data i den ekte databasen. Mot `kontakter` kjøres aldri
  `tjeneste admin`, og ingen kall som skriver. Bare migreringene ved oppstart
  skriver der;
- skriver brukerens mobilnummer fra §12 i spesifikasjonen inn i kode, prøver,
  logg, dokumenter eller Git.

## Står igjen til brukeren

1. Eget GatewayAPI-token i `GATEWAYAPI_TOKEN`, `SMS_SENDER` og `SMS_AKTIV=true`
   i `.env`.
2. `TJENESTE_TOKEN` i `.env`.
3. Ny start etter endringene i `.env`: `docker compose up -d` (eller `bygg` i
   Ravnkodr).
4. Første ekte admin: `docker exec kontakter tjeneste admin "<navn>" <mobil>`.
5. Innlogging med ekte SMS fra egen mobil, og de første kontaktene.
6. Sende pekerne i `handover/2026-12-09-pekere-etappe-1.md` til `deploi-dns`,
   `web-gateway`, `raven-platform` og Nøkkel.
7. `NOKKEL_URL` og `NOKKEL_TOKEN` i `.env` når Nøkkel er klar.

## Ferdig når

Kontrollør prøver hvert punkt. Alt med data prøves i prøveutgaven
(`http://127.0.0.1:8001`). Mot den ekte containeren `kontakter` prøves bare
punkt 32–37, og bare med lesende kall. Ekte SMS og den ekte Nøkkel er ikke med
(se «Står igjen til brukeren»). Endrende kall har alltid
`-H 'X-Kontakter: 1' -H 'Content-Type: application/json'` når ikke annet står,
og innlogging er gjort som i «Prøve-admin og koden», med cookien i
`/tmp/kp.jar`. Grensen for kode står i minnet og nullstilles når prøveutgaven
startes på nytt.

**Sjekken**

1. `bash sjekk.sh` avslutter med 0, og siste linje er `Sjekken er grønn: koden
   bygger, og prøvene går.` Utskriften viser at `npm run check`, vitest og
   `cargo test` har gått.
2. Sjekken legger ingenting igjen og rører ikke `postgres`: skriv
   `docker inspect postgres --format '{{.State.StartedAt}}'` før og etter punkt 1
   (likt), og `docker ps -a --filter name=kontakter-sjekk -q`,
   `docker network ls --filter name=kontakter-sjekk -q` og
   `docker volume ls --filter name=kontakter-sjekk -q` er tomme.
3. Sjekken rydder også når den feiler: `SJEKK_TVING_FEIL=1 bash sjekk.sh`
   avslutter med 1, og de tre kommandoene i punkt 2 er fortsatt tomme.

**Prøveutgaven og skjemaet**

4. `bash prove.sh opp` avslutter med 0, og
   `curl -s 127.0.0.1:8001/healthz` gir `{"tjeneste":"ok","database":"ok"}`.
5. Prøveutgaven er skilt fra den ekte:
   `docker inspect kontakter-prove --format '{{range $k, $v := .NetworkSettings.Networks}}{{$k}} {{end}}'`
   gir bare `kontakter-prove-nett`, og både
   `docker exec kontakter-prove getent hosts postgres` og
   `docker exec kontakter-prove getent hosts kontakter` avslutter uten svar
   (kode 2).
6. Tjenesten lager skjemaet i en tom database: `docker logs kontakter-prove 2>&1 | grep Skjemaet`
   viser `1 nye migreringer` (eller flere), og
   `docker exec kontakter-prove tjeneste skjema` viser tabellene `firma`,
   `person`, `person_rolle`, `adgangsgruppe`, `person_adgang`, `invitasjon`,
   `hendelse`, `engangskode` og `sesjon`.
7. En ny start endrer ingenting: `docker restart kontakter-prove`, vent til
   `healthz` svarer, og siste linje fra `docker logs kontakter-prove 2>&1 | grep Skjemaet`
   viser `0 nye migreringer`. `tjeneste skjema` viser det samme som i punkt 6.

**Innloggingen**

8. Første admin lages fra kommandolinjen og logger inn med kode: stegene i
   «Prøve-admin og koden» gir `Admin opprettet: …`, en kode fra
   `bash prove.sh kode`, og `api/innlogging` svarer 200 med en `Set-Cookie`
   `kontakter_sesjon` som har `HttpOnly` og `SameSite=Strict` (vis med
   `curl -si`). Deretter gir `curl -s -b /tmp/kp.jar 127.0.0.1:8001/api/meg`
   navnet «Prøve Admin».
9. Et ukjent nummer får samme svar og ingen kode:
   `curl -s -X POST -H 'X-Kontakter: 1' -H 'Content-Type: application/json' -d '{"mobil":"40000099"}' 127.0.0.1:8001/api/kode` gir
   samme status og tekst som for 40000001, og `bash prove.sh kode` viser
   ikke en ny linje.
10. Fem feil koder sperrer koden: be om en ny kode, send fem feil koder til
    `api/innlogging` (alle 401), og send så den riktige: også 401.
11. Grensen virker: fire kall til `api/kode` for det ubrukte nummeret
    `40000098` etter hverandre gir 200, 200, 200 og så 429.
12. En admin i et annet firma får ingen kode: lag en person med rollen `admin`
    i et annet firma (punkt 14), be om kode for nummeret, og `prove.sh kode`
    viser ingen linje for den personen.
13. Ruter som krever innlogging, avviser kall uten sesjon og uten header:
    `curl -s -o /dev/null -w '%{http_code}' 127.0.0.1:8001/api/personer` gir 401,
    og `curl -s -o /dev/null -w '%{http_code}' -b /tmp/kp.jar -X POST -H 'Content-Type: application/json' -d '{}' 127.0.0.1:8001/api/firmaer`
    gir 403.

**Registeret**

14. Firma opprettes, endres og deaktiveres: `POST api/firmaer` med navn og
    orgnr gir 200 og en id; `PUT api/firmaer/{id}` med nytt navn gir det nye
    navnet i `GET`; `PUT` med `"aktiv": false` gir `aktiv: false`. Et firma med
    en aktiv person gir 400 `Firmaet har aktive personer`. I nettleseren:
    `prove.sh nettleser`, scenario `e02-firma` bestått, og bildet viser firmaet.
15. Person opprettes, endres og deaktiveres, og en person uten firma avvises:
    `POST api/personer` uten `firma_id`, `nytt_firma` og `privatperson` gir 400
    `Personen må høre til et firma`; med `firma_id` gir 200; `PUT` endrer navn;
    `PUT` med `"aktiv": false` gir `aktiv: false`, og personen er borte fra
    `GET api/personer` men med i `GET api/personer?inaktive=1`.
16. «Privatperson» lager et firma med personens navn: `POST api/personer` med
    `"privatperson": true` og navnet «Kari Prøve», og `GET api/firmaer` har et
    firma «Kari Prøve» som personen hører til. Scenario `e03-privatperson`
    bestått, og bildet viser firmaet.
17. Samme mobil eller e-post avvises med klar melding: en ny person med samme
    mobil gir 400 `Mobilnummeret er alt registrert på en annen person`; samme
    e-post med store bokstaver gir 400 `E-postadressen er alt registrert på en
    annen person`. Scenario `e04-duplikat`: bildet viser meldingen ved feltet.
18. `412 34 567` og `+47 412 34 567` er samme nummer: en person med
    `"mobil": "412 34 567"` får `"mobil": "+4741234567"` i svaret, og en ny
    person med `"mobil": "+47 412 34 567"` gir 400 med meldingen fra punkt 17.
19. En person kan ha flere roller: `PUT` med `"roller": ["ansatt","leietager"]`
    gir begge i `GET api/personer/{id}`, og `GET api/personer?rolle=leietager`
    har personen.

**Adgang med sluttid**

20. Adgang kan gis for 1 time, med egen dato og klokkeslett, og uten sluttid,
    og kan forlenges og avsluttes: lag gruppen
    `POST api/adgangsgrupper {"slug":"port","navn":"Port"}`. På en ansatt:
    `valg: "1t"` gir `gyldig_til` om en time (±1 min); `valg: "tid"` med en
    tid i morgen gir den tiden; i gruppen `port` på en annen person gir
    `valg: "uten"` `gyldig_til: null`. `POST api/adgang/{id}/forleng` med
    `"4t"` gir fire timer fra nå; `POST api/adgang/{id}/avslutt` gir
    `gyldig_til` ≈ nå. Scenarioene `e05-adgang-to-trykk` og `e06-sluttid`
    bestått: bildene viser «utløper om 59 minutter» (eller 60), «utløper om 44
    minutter» (eller 45), «utløper DD.MM. kl. HH.MM», «uten sluttid», og en grå
    rad med «utløpt». Gi-adgang tar to trykk: «Gi adgang» og hurtigvalget.
21. Gjest og leverandør må få sluttid: en person med rollen `gjest` og
    `valg: "uten"` gir 400 `Gjest og leverandør må ha en sluttid`. Scenario
    `e07-gjest`: bildet viser at «uten sluttid» ikke kan velges.
22. Personlista viser adgang som løper ut i dag: scenario `e08-utloper-i-dag`
    bestått, og bildet viser «Adgang utløper i dag kl. …» ved personen.
23. Deaktivering avslutter adgangen: en person med løpende adgang deaktiveres,
    og `GET api/personer/{id}` viser alle adgangene med `gyldig_til` ≤ nå.

**API for tjenester**

24. API-et svarer 401 uten token og gir riktige data med token:
    `curl -s -w ' %{http_code}' 127.0.0.1:8001/api/tjeneste/personer` gir
    `{"feil": …} 401`; med `-H 'Authorization: Bearer feil'` også 401; med
    `-H 'Authorization: Bearer prove-tjeneste-token'` 200 med `hentet` og
    personene i formen fra §9 (felt `id`, `navn`, `mobil`, `epost`, `aktiv`,
    `roller`, `firma`, `adgang`, `endret`), med de inaktive (`"aktiv": false`)
    og `"gyldig_til": null` for adgangen uten sluttid.
    `…/personer/999999` gir 404, `…/personer/abc` gir 400, og
    `…/adgangsgrupper` har `{"slug":"port","navn":"Port"}`.
25. Utløpt adgang faller ut av API-et i det tiden er ute, og vises som utløpt:
    gi en adgang med `valg: "tid"` 90 sekunder fram. `…/api/tjeneste/personer/{id}`
    har den i `adgang`; etter 100 sekunder har den ikke det, og
    `GET api/personer/{id}` viser den fortsatt, med tiden passert. En adgang som
    avsluttes med `avslutt`, er borte fra API-et med en gang.

**Nøkkelinvitasjonen**

26. Invitasjonen viser både vellykket og feilet sending, mot liksom-tjenesten:
    `curl -s -X PUT -d ok 127.0.0.1:8101/liksom/modus`, så
    `POST api/personer/{id}/invitasjon` på en person med mobil og løpende
    adgang gir `status: "sendt"`. Med modus `feil` gir det samme kallet
    `status: "feilet"` og meldingen `Liksom-feil: nøkkelen ble ikke sendt`.
    Begge står i `GET api/personer/{id}`. Scenario `e09-invitasjon`: bildene
    viser begge resultatene.
27. Endringer meldes til Nøkkel, og lagres når Nøkkel er nede: endre rollene til
    en person, og `curl -s 127.0.0.1:8101/liksom/mottatt` har et kall til
    `/api/kontakter/endret` med personens id. Sett modus `nede`, endre mobilen,
    og `GET api/personer/{id}` har den nye mobilen;
    `docker logs kontakter-prove 2>&1 | grep 'Nøkkel svarte ikke'` har en linje
    med personens id.
28. Uten `NOKKEL_URL` sendes ingenting: `bash prove.sh opp uten-nokkel`, logg
    inn på nytt, og `GET api/meg` har `"nokkel_koblet": false`;
    `POST api/personer/{id}/invitasjon` gir 400
    `Nøkkeltjenesten er ikke koblet til`, og
    `curl -s 127.0.0.1:8101/liksom/mottatt` får ingen ny invitasjon. Start
    vanlig igjen med `bash prove.sh opp` etterpå.

**Loggen og persondata**

29. Loggen viser hvem som gjorde hva: `curl -s -b /tmp/kp.jar 127.0.0.1:8001/api/logg`
    gir hendelsene nyeste først, med «Prøve Admin» som utfører av det som ble
    gjort over. Scenario `e10-logg`: bildet viser lista, med «Nettleser Admin».
30. Loggen og databaseloggen har bare ID-er:
    `docker logs kontakter-prove 2>&1 | grep -cE '4000000[12]|41234567|Prøve Admin|Nettleser Admin|Kari Prøve'`
    gir 0, og
    `docker exec kontakter-prove-db psql -U kontakter -d kontakter -tAc "select count(*) from hendelse where detaljer::text ~ '4000000|41234567|Prøve|Nettleser|Kari'"`
    gir 0.

**Flaten**

31. Flaten har bare relative adresser og KODE15s profil:
    `curl -s 127.0.0.1:8001/ | grep -cE '(src|href)="/'` gir 0;
    `curl -s -o /dev/null -w '%{http_code} %{content_type}' 127.0.0.1:8001/kode15-app-logo.png`
    gir `200 image/png`;
    `git diff $(git rev-list --max-parents=0 HEAD) HEAD -- web/kode15.css` er
    tom (profilen er som i malen); og
    `grep -rhoE 'var\(--[a-z0-9-]+' frontend/src | grep -v -- '--k15-'` gir
    ingenting.

**Den ekte containeren `kontakter`** (bare lesende)

32. Containeren går, og `healthz` svarer:
    `docker ps --filter name=^kontakter$ --format '{{.Status}}'` begynner med
    `Up`, og `curl -s 127.0.0.1:8000/healthz` gir
    `{"tjeneste":"ok","database":"ok"}`.
33. Containeren står på begge nettene og har bare den lokale porten:
    `docker inspect kontakter --format '{{range $k, $v := .NetworkSettings.Networks}}{{$k}} {{end}}'`
    har `drengr-nett` og `postgres-nett`, og `docker port kontakter` gir bare
    `8000/tcp -> 127.0.0.1:8000`.
34. Tabellene er laget, og en ny start endrer ingenting:
    `docker exec kontakter tjeneste skjema` viser de ni tabellene og at alle
    migreringene er kjørt, med 0 rader i `firma` og `person` (med mindre
    brukeren alt har lagt inn første admin), og siste linje fra
    `docker logs kontakter 2>&1 | grep Skjemaet` viser `0 nye migreringer`.
35. `DATABASE_URL` er satt og skrives ikke ut:
    `docker exec kontakter sh -c 'test -n "$DATABASE_URL" && echo satt'` gir
    `satt`, og `docker logs kontakter 2>&1 | grep -c 'postgres://'` gir 0.
36. Flaten lastes under `/web/` og på roten: nettleseren i Ravnkodr (`aapne`,
    sti `/`) viser innloggingen med logoen for kode15.app, uten feil under
    «Siden meldte». Ta et bilde. På roten gir
    `curl -s 127.0.0.1:8000/ | grep -cE '(src|href)="/'` 0, og
    `curl -s -o /dev/null -w '%{http_code}' 127.0.0.1:8000/kode15.css` gir 200.
    Brukeren ser i tillegg siden på `https://cadify104raven.tail14de1b.ts.net:8446/`.
37. Ruter som krever innlogging, avviser kall uten sesjon:
    `curl -s -w ' %{http_code}' 127.0.0.1:8000/api/personer` gir
    `{"feil": …} 401`;
    `curl -s -o /dev/null -w '%{http_code}' -X POST -H 'X-Kontakter: 1' -H 'Content-Type: application/json' -d '{}' 127.0.0.1:8000/api/firmaer`
    gir 401; og `curl -s -o /dev/null -w '%{http_code}' 127.0.0.1:8000/api/tjeneste/personer`
    gir 503 (eller 401 hvis brukeren har satt `TJENESTE_TOKEN`), aldri 200.

**Overtakelsen og opprydding**

38. Dokumentene er på plass: `README.md` har `## Lenker` rett etter introen og
    et avsnitt om backup som viser til Drengen `postgres`;
    `handover/HANDOVER.md` har punktene for etappe 1; `.env.example` har alle ni
    variablene (`grep -cE '^(DATABASE_URL|BASE_URL|COOKIE_SECURE|GATEWAYAPI_TOKEN|SMS_SENDER|SMS_AKTIV|TJENESTE_TOKEN|NOKKEL_URL|NOKKEL_TOKEN)=' .env.example`
    gir 9); og `handover/2026-12-09-pekere-etappe-1.md` har pekerne til
    `deploi-dns`, `web-gateway`, `raven-platform` (`gatewayapi.md`) og Nøkkel.
39. Alt er pushet, og ingen hemmeligheter er i Git: `git status --porcelain` er
    tom, `git log origin/main..main` er tom, og `git ls-files .env data` er tom.
    Kontrollør henter brukerens mobilnummer fra §12 i spesifikasjonen (den
    vedlagte fila i oppdraget) og søker etter det med og uten mellomrom i
    `git grep` og `git log -p --all`: ingen treff. Nummeret skrives ikke i
    kommandoene som vises eller i rapporten.
40. Prøveutgaven er fjernet, og ingenting for prøving står igjen:
    `bash prove.sh ned` skriver `Prøveutgaven er fjernet.`, og
    `docker ps -a --filter name=kontakter-prove -q`,
    `docker network ls --filter name=kontakter-prove -q`,
    `docker volume ls --filter name=kontakter-prove -q`, og de samme tre med
    `kontakter-sjekk`, er alle tomme. Den ekte `kontakter` går fortsatt
    (punkt 32).
