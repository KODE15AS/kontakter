# Pekere etappe 1 — kontakter

Fire pekere, en per repo. De er bare skrevet: ingen er sendt, og ingen andre
repoer er endret. Brukeren avgjør når de sendes.

Bakgrunn: Kontakter (`kontakter`, port 8000, nettene `drengr-nett` og
`postgres-nett`) skal nås på `https://kontakter.kode15.app`.

## 1. `deploi-dns`

**Gjør:** legg inn en A-post for `kontakter.kode15.app`.

**Hvorfor:** den offentlige adressen til Kontakter (norm «eksponering»).

**Legg inn:**

- navn: `kontakter.kode15.app`
- type: A
- verdi: den offentlige adressen (VIP 104), den samme som de andre
  vertsnavnene under `kode15.app`

## 2. `web-gateway`

**Gjør:** legg inn en rute i Caddy for `kontakter.kode15.app`.

**Hvorfor:** flaten og admin-API-et skal nås utenfra. Tjeneste-API-et er
bare for andre Drengr på `drengr-nett`.

**Legg inn:**

- vertsnavn: `kontakter.kode15.app`
- mål: `kontakter:8000` på `drengr-nett`
- ingen rute for `/api/tjeneste/` utenfra: forespørsler til den stien
  skal svares med 404 av gatewayen (ikke sendes videre)
- alt annet (`/`, `/api/…`, `/healthz`) videre til `kontakter:8000`

## 3. `raven-platform`

**Gjør:** før Kontakter opp i `docs/kontoer/gatewayapi.md`.

**Hvorfor:** Kontakter sender SMS med innloggingskoden gjennom GatewayAPI,
og norm «kontoer» krever eget token per Drengr.

**Legg inn:**

- under «Brukes av»: `kontakter` (`src/sms.rs`, `POST /rest/mtsms`,
  engangskode til admin ved innlogging)
- eget token for Kontakter, lagt i dashbordet og i Bitwarden, og i `.env` i
  `kontakter` som `GATEWAYAPI_TOKEN`
- avsender i `SMS_SENDER` (forslag: `KODE15`, som de andre)
- SMS-en har ingen lenke, så ingen URL må hvitelistes

## 4. `nokkel`

**Gjør:** lag to ruter Kontakter kaller, og les registeret fra Kontakter.

**Hvorfor:** Kontakter ber Nøkkel sende en nøkkelinvitasjon, og melder at en
person er endret, så Nøkkel kan hente den nye tilstanden.

**Rutene Nøkkel lager:**

- `POST /api/kontakter/invitasjon`
- `POST /api/kontakter/endret`

Begge:

- header `Authorization: Bearer {NOKKEL_TOKEN}` (feil eller manglende: 401)
- body `{"person_id": 12}` (`Content-Type: application/json`)
- frist: Kontakter venter ti sekunder
- svar: `{"sendt": true}` eller `{"sendt": false, "feil": "…"}`. Alt annet
  (annen status, tidsavbrudd) regnes som feilet

`invitasjon`: send personen en nøkkel på SMS med en gang. Kontakter har alt
kontrollert at personen er aktiv, har mobil, og har en adgang som gjelder
eller rollen admin. Resultatet lagres i Kontakter og vises til admin; det
prøves ikke på nytt i bakgrunnen.

`endret`: sendes én gang etter at roller, adgang, mobil eller aktiv-merke er
endret. Svarer Nøkkel ikke, lagres endringen likevel, og feilen logges i
Kontakter.

**Lese-API-et Nøkkel kan bruke** (over `drengr-nett`, fra
`http://kontakter:8000`), alle med `Authorization: Bearer {TJENESTE_TOKEN}`:

- `GET /api/tjeneste/personer`: `{"hentet": "…", "personer": [person, …]}`
- `GET /api/tjeneste/personer/{id}`: `{"hentet": "…", "person": person}`
- `GET /api/tjeneste/adgangsgrupper`: `{"adgangsgrupper": [{"slug", "navn"}]}`

En person: `{"id", "navn", "mobil", "epost", "aktiv", "roller", "firma":
{"id", "navn"}, "adgang": [{"gruppe", "gyldig_til"}], "endret"}`.
`gyldig_til` er null for adgang uten sluttid. Lista har også inaktive
(`"aktiv": false`). Utløpt adgang er ikke med. Nøkkel håndhever sluttiden
selv: Kontakter varsler ikke når en adgang løper ut. Feil er JSON
`{"feil": "…"}` (400, 401, 404, 503).

**Oppgi tilbake** adressen Kontakter skal bruke som `NOKKEL_URL` og tokenet
som skal være `NOKKEL_TOKEN`. Brukeren legger dem i `.env` i `kontakter`;
og `TJENESTE_TOKEN` fra `.env` i `kontakter` gis til Nøkkel.
