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
- [x] Pekerne til `deploi-dns` og `web-gateway` utført, og
      `kontakter.kode15.app` er ute (09.12.2026).
- [x] Pekeren til `raven-platform` utført: Kontakter står i
      `docs/kontoer/gatewayapi.md` (`edb121a`, 09.12.2026).
- [x] Hemmelighetene flyttet fra `.env` til filer levert av Bitvordr:
      `kontakter/postgres`, `kontakter/gatewayapi` og `kontakter/tjeneste`
      (`e2b298e`, 11.12.2026). `.env` har bare åpne innstillinger.
- [ ] Pekeren til Nøkkel er ikke sendt. Den hører til ombyggingen av
      Nøkkel (se under).
- [ ] `NOKKEL_URL` i `.env` og `NOKKEL_TOKEN` som hemmelighet i Bitvordr
      (`kontakter/nokkel`), når Nøkkel er klar.

## Etter etappe 1 (12.12.2026)

Utviklingen sto på pause fra 09.12.2026 til hemmelighetene hadde en fast
ordning (Σ 0 og Σ 1). Bitvordr er nå i drift, så den betingelsen er
oppfylt. Resten venter på Nøkkel og på normen «innlogging».

- **Etappe 2:** gjennomgangen av design spec Rev 1 (12.12.2026) står i
  `handover/2026-12-12-gjennomgang-design-spec.md`. Den har Jørns
  beslutninger om synk med Fiken, personer i flere firmaer, roller med
  grupper og rettigheter i stedet for adgangsgrupper, og et API som svarer
  på spørsmål. Spesifikasjonen for etappe 2 er
  `handover/2026-12-12-design-spec-kontakter-rev-2.md` (Rev 2). Arkitekt
  skriver planen fra den.

- **Hemmeligheter:** masterkopi i Bitwarden Secrets Manager, levert av
  Bitvordr til `secrets/` og montert som Compose-secrets (se README).
  En ny eller byttet verdi legges inn i Bitvordr, installeres på raven,
  og Kontakter startes på nytt. Ingen hemmeligheter i `.env`.
- **Tjenestetokenet** for `api/tjeneste/…` blir ett felles token under
  `shared` i Bitvordr, levert til Kontakter og til hver tjeneste som
  leser registeret (Jørn 12.12.2026). I dag ligger det som
  `kontakter/tjeneste`. Flyttingen gjøres når den første leseren
  (Nøkkel) kobles på: nytt par under `shared`, levert til begge, og
  stien i `compose.yaml` endres.
- **Felles innlogging** (Jørn 11.12.2026, pekere fra `bitvordr` til
  `raven-platform` og `nokkel`): `nokkel` eier innloggingen, Kontakter
  eier personer og roller. Når normen «innlogging» er vedtatt og i drift:
  - [ ] Rollen «super admin» i Kontakter. Tildeling logges og varsles til
        Sikkerhetssjefen. Første bruker er Bitvordr.
  - [ ] Nøkkel henter personer og roller fra Kontakter i stedet for fra
        Fiken gjennom Regnskapssjefen.
  - [ ] Innloggingen med SMS-kode i Kontakter pensjoneres.
- [ ] Planen `docs/planer-fremover/2026-12-09-kontakter-etappe-1.md`
      slettes av brukeren i Ravnkodr.
- [ ] Det delte GatewayAPI-tokenet til `nokkel` og `kodelader`
      (`shared/gatewayapi`) ble vist i en samtale 09.12.2026 og skal
      byttes i Bitvordr. Nøklene i den første Dropbox-fila fra
      09.12.2026 ble også vist; er en av dem `kontakter/gatewayapi`, byttes
      den på samme måte.

## Grenser

- Kontakter er bare bruker av databasen sin. Containeren `postgres`, nettet
  `postgres-nett` og volumet `postgres-data` røres ikke.
- Ingen egen backup og ingen data i containeren: Drengen `postgres` tar
  backupen hver natt.
- `.env` og `secrets/` er ikke i Git. Filene i `secrets/` leses aldri ut,
  og `DATABASE_URL` skrives aldri ut.
- Loggen og Git har bare ID-er. Prøvedata er oppdiktet.
- Kontakter varsler ikke når en adgang løper ut: den som leser registeret,
  får sluttiden og håndhever den selv.
- Nøkkelinvitasjonen prøves ikke på nytt i bakgrunnen.

## Ikke i etappe 1

- Innlogging og invitasjon på e-post. E-post lagres fra start, men sendes
  ikke, fordi e-posttjenesten ikke er helt klar.
