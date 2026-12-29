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

En Drengr: ett repo, én container (`kontakter`). Super admin (KODE15) og
firma-admin (sitt eget firma) logger inn med passkey eller kode på SMS
(se «Passkey»). De legger inn
firmaer og personer, gir roller med sluttid, og sender nøkkelinvitasjoner
gjennom Drengen Nøkkel. Agenten som kobler en tjeneste til innloggingen,
registrerer rettighetene til tjenesten, og tjenestene spør registeret
gjennom et API med token. Kontaktene synkes med Fiken
gjennom Regnskapssjefen.

Tilgangen har tre lag:

- **Rettighet:** det en Drengr kan gi adgang til, for eksempel
  `nokkel:port`. Den registreres av agenten for Drengr'en
  (`tjeneste rettighet ny … --av <drengr>`) eller av super admin i flaten,
  og Kontakter viser når og av hvem.
  Kontakter har to faste: `kontakter:alt` (super admin) og
  `kontakter:eget-firma` (firma-admin). Rollene «Super admin» og
  «Firma-admin» kan i tillegg få rettigheter hos andre Drengir. Det gjør
  super admin i flaten.
- **Rolle:** en samling rettigheter med navn, for eksempel «Gjest». En rolle
  kan kreve sluttid, og kan være merket «Fiken» (kunde eller leverandør).
- **Tildeling:** en person får en rolle i ett firma, med eller uten sluttid.

Super admin kan gi alle roller. En firma-admin kan gi en rolle i sitt firma
når hen har hver rettighet i rollen selv. Roller uten rettigheter kan
derfor gis av alle firma-admin. Én rettighet per Drengr er regelen
(`<drengr>:bruk`, se `AGENTS.md`).

En person kan høre til flere firmaer. Mobil og e-post er unike. Finnes de
alt i et annet firma, spør flaten om personen skal høre til begge.

Flaten har startsiden «I dag» (med flisen «Passkey», som forklarer
innloggingen), «Ny person» på siden «Personer», «Redigere»
for rollene på personkortet, «Gi adgang» på «I dag» og «Firmaer», personkort og
firmakort i et sidepanel, søk som filtrerer mens man skriver, Ctrl+K,
statusmerker i signalfargene og kvittering med «Angre».

Tilgangsstyringen (super admin) har fire faner: Roller, Rettigheter,
Innstillinger og Hemmeligheter. Den siste er veiviseren for
hemmelighetene drengene bruker. Den eies av Bitvordr: nettleseren kaller
`https://bitvordr.kode15.app/api/` direkte, og verdiene går aldri gjennom
Kontakter (`frontend/src/lib/bitvordr.ts`, se `bitvordr/README.md`).

- Backend: Rust (axum, sqlx, reqwest). Flaten: Svelte 5 og TypeScript i
  `frontend/`, bygget med Vite og lagt inn i programmet.
- Databasen er `kontakter` i Drengen `postgres` (nettet `postgres-nett`).
  Tjenesten lager tabellene selv ved oppstart (`migrations/`).
- Containeren står på `drengr-nett` og `postgres-nett`, med porten
  `127.0.0.1:8000`.

## Passkey

Personene logger inn med passkey (WebAuthn): fingeravtrykk, ansikt eller
PIN på enheten, i stedet for kode på SMS. Koden på SMS virker fortsatt.

- Passkeyene er bundet til `kode15.app` (`PASSKEY_RP_ID` i `compose.yaml`)
  og gjelder alle tjenestene som logger inn gjennom Kontakter.
- Den private nøkkelen blir på enheten. Databasen har bare offentlige
  nøkler.
- Hver person legger til sine egne under «Min innlogging», én per enhet.
- Passkey eller kode bekrefter også de farligste handlingene, som å endre
  roller og rettigheter.
- Tjeneren bruker `webauthn-rs` (`src/passkey.rs`). Nettleseren bruker
  `navigator.credentials` direkte (`frontend/src/lib/passkey.ts`).

## Kjøre og sjekke

```sh
docker compose up -d --build   # bygg og start containeren (eller `bygg` i Ravnkodr)
bash sjekk.sh                  # sjekken: bygger og kjører prøvene
```

`sjekk.sh` starter en egen midlertidig PostgreSQL og fjerner alt etterpå.
Den rører aldri `postgres`.

## Prøveutgaven

Et eget Compose-prosjekt (`kontakter-prove`) med egen database,
liksom-Nøkkel og liksom-Regnskapssjef (med noen eksempelkontakter fra
Fiken). Den bruker ikke `.env` og når ikke den ekte databasen.

```sh
bash prove.sh opp               # bygg og start
bash prove.sh opp uten-nokkel   # som over, med NOKKEL_URL tom
bash prove.sh kode              # siste engangskode fra loggen
bash prove.sh nettleser         # Playwright-scenarioene, bilder i prove-bilder/
bash prove.sh ned               # fjern alt
```

Tjenesten går på `127.0.0.1:8001`, og liksom-Nøkkel på `127.0.0.1:8190`.

## Første super admin

```sh
docker exec kontakter tjeneste superadmin "<navn>" <mobil>
```

Kommandoen lager firmaet KODE15 AS hvis det mangler, og personen med rollen
«Super admin» der (`tjeneste admin` virker også). Kode på SMS får bare
aktive personer med en rolle som gir `kontakter:alt` eller
`kontakter:eget-firma`.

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
| `REGNSKAPSSJEF_URL` | adressen til Regnskapssjefen (tomt = ingen synk med Fiken) |
| `REGNSKAPSSJEF_TOKEN` | token mot Regnskapssjefen (fra fil, `REGNSKAPSSJEF_TOKEN_FIL`; tomt = ingen synk) |

Kontraktene mot Regnskapssjefen og Nøkkel står i
`handover/2026-12-12-pekere-etappe-2.md`.

## API for tjenester

Alle kall har `Authorization: Bearer {TJENESTE_TOKEN}`. Uten token
svarer API-et 503, mangler eller feil token gir 401. Kallene trenger ikke
`X-Kontakter`.

`api/tjeneste/*` nås bare innenfra: fra `drengr-nett` (`kontakter:8000`) eller
fra verten (`127.0.0.1:8000`). Gatewayen gir 404 på `api/tjeneste/*` utenfra,
også på `kontakter.kode15.app`.

| Kall | Svar |
|---|---|
| `PUT api/tjeneste/rettigheter/{drengr}` | 405. Rettigheter registreres fra kommandolinjen (`docs/koble-til-kontakter.md`, punkt 2), ikke av Drengr'en mens den kjører |
| `GET api/tjeneste/sjekk?person={id}&rettighet={drengr}:{slug}` | `{"tillatt": true, "gyldig_til": "…"}` (null = uten sluttid) |
| `GET api/tjeneste/rettigheter/{drengr}` | `{"hentet": "…", "personer": [{"id", "navn", "mobil", "epost", "rettigheter": [{"rettighet", "gyldig_til"}]}]}` |
| `GET api/tjeneste/personer/{id}` | `{"hentet": "…", "person": {"id", "navn", "mobil", "epost", "aktiv", "firmaer": [{"id", "navn", "roller": [{"slug", "navn", "gyldig_til"}]}], "endret"}}` |
| `GET healthz` | uten token: at tjenesten lever |

Bare roller og rettigheter som gjelder nå, er med. En rettighet gjelder når
tildelingen ikke er utløpt, personen og firmaet er aktive, og Drengen
fortsatt melder den inn. Tider er UTC. Feil er JSON `{"feil": "…"}`.

## Backup

Kontakter har ikke eget volum og ingen data i containeren. Databasen dumpes
kryptert hver natt av Drengen `postgres` (`~/dev/postgres/backup-db.sh`), og
det er den backupen som gjelder. `.env` ligger utenfor Git.
