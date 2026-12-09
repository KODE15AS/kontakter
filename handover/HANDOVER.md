# HANDOVER — kontakter

Levende spesifikasjon (norm «handover»). Hvert punkt hukes av når det er
levert og prøvd. Grunnlaget er spesifikasjonen «2026 12 08 Design Spec og
Stack for kode15 app KONTAKTER Rev 1» og planen
`../docs/planer-fremover/2026-12-09-kontakter-etappe-1.md`.

## Hva dette er

Kontakter er KODE15s register over firmaer og personer. Det er fasit for
hvem en person er, hvilke roller den har, og hvilken adgang den har til
lokaler og tjenester. Andre tjenester leser registeret gjennom et API.

Målet for etappe 1: en admin logger inn på kontakter.kode15.app, legger inn
firmaer og personer, gir roller og adgang med sluttid, og sender en
nøkkelinvitasjon med Drengen Nøkkel (nokkel.kode15.app).

## Punkter for etappe 1

Levert og prøvd i kode, sjekk og prøveutgave (09.12.2026):

- [x] Kontakter er fasit for personer, i PostgreSQL i Drengen `postgres`
      (databasen `kontakter`). Skjemaet lages ved oppstart.
- [x] Steg 1, grunnmuren: axum, skjema, Svelte-flate, sjekk og prøveutgave.
- [x] Steg 2, innlogging: engangskode på SMS, sesjon, første admin fra
      kommandolinjen.
- [x] Steg 3, registeret: firmaer, personer (mobil og e-post som unike ID-er,
      alle hører til ett firma, «Privatperson»), roller, adgangsgrupper, logg.
- [x] Steg 4, adgang med sluttid: hurtigvalg, forleng, avslutt, utløpt.
- [x] Steg 5, integrasjonene: API for tjenester med token, nøkkelinvitasjon,
      `endret` til Nøkkel, liksom-Nøkkel i prøveutgaven.
- [x] Steg 6, overtakelsen: README, HANDOVER, `.env.example` og pekerne i
      `2026-12-09-pekere-etappe-1.md` er skrevet.

Står igjen til brukeren:

- [x] Eget GatewayAPI-token i `GATEWAYAPI_TOKEN`, `SMS_SENDER` og
      `SMS_AKTIV=true` i `.env` (09.12.2026).
- [x] `TJENESTE_TOKEN` i `.env` (09.12.2026). Prøvd innenfra, 401 uten og
      200 med token, gatewayen gir 404 utenfra.
- [x] Ny start av containeren med SMS-innstillingene (09.12.2026).
- [x] Første admin lagt inn av brukeren (09.12.2026).
- [x] Innlogging med SMS prøvd av brukeren (09.12.2026).
- [x] Pekerne til `deploi-dns` og `web-gateway` sendt av brukeren, og
      `kontakter.kode15.app` er ute (09.12.2026).
- [ ] Pekerne til `raven-platform` (`gatewayapi.md`) og Nøkkel er ikke sendt.
- [ ] `NOKKEL_URL` og `NOKKEL_TOKEN` i `.env` når Nøkkel er klar.

## Grenser

- Kontakter er bare bruker av databasen sin. Containeren `postgres`, nettet
  `postgres-nett` og volumet `postgres-data` røres ikke.
- Ingen egen backup og ingen data i containeren: Drengen `postgres` tar
  backupen hver natt.
- `.env` er ikke i Git. `DATABASE_URL` skrives aldri ut.
- Loggen og Git har bare ID-er. Prøvedata er oppdiktet.
- Kontakter varsler ikke når en adgang løper ut: den som leser registeret,
  får sluttiden og håndhever den selv.
- Nøkkelinvitasjonen prøves ikke på nytt i bakgrunnen.

## Ikke i etappe 1

- Innlogging og invitasjon på e-post. E-post lagres fra start, men sendes
  ikke, fordi e-posttjenesten ikke er helt klar.
