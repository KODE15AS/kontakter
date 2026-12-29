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
- **Felles innlogging:** erstattet 13.12.2026. Jørn besluttet at
  Kontakter er identitetstilbyderen og fasiten for tilgang (se «Passkey
  og identitetstilbyder» under). Planen fra 11.12.2026 om at `nokkel` eier
  innloggingen gjelder ikke lenger. SMS-koden i Kontakter blir værende som
  reserve for passkey. Står igjen:
  - [x] Rollen «super admin» i Kontakter (etappe 2).
  - [ ] Tildeling av super admin varsles til Sikkerhetssjefen, når den
        finnes.
  - [ ] Nøkkel logger inn gjennom Kontakter (OIDC) og spør om tilgang,
        i stedet for å hente personer fra Fiken.
  - [ ] Normen «innlogging» i `raven-platform` skrives etter dette.
- [ ] Planen `docs/planer-fremover/2026-12-09-kontakter-etappe-1.md`
      slettes av brukeren i Ravnkodr.
- [ ] Det delte GatewayAPI-tokenet til `nokkel` og `kodelader`
      (`shared/gatewayapi`) ble vist i en samtale 09.12.2026 og skal
      byttes i Bitvordr. Nøklene i den første Dropbox-fila fra
      09.12.2026 ble også vist; er en av dem `kontakter/gatewayapi`, byttes
      den på samme måte.

## Etappe 2 (12.12.2026)

Planen er `docs/planer-fremover/2026-12-12-kontakter-etappe-2.md`, og
spesifikasjonen er Rev 2. Etappe 2 er en start: nye tjenester for
leietagerne kobles på ved at de melder inn rettighetene sine, uten nye
tabeller i Kontakter.

Levert og prøvd i kode, sjekk og prøveutgave (12.12.2026). Bygd i drift
13.12.2026 med ja fra brukeren. Migreringen 0003 gikk, og Jørn Watvedt er
super admin.

- [x] Skjema og overføring fra etappe 1 (`migrations/0003_etappe_2.sql`):
      admin i KODE15 AS blir super admin, andre admin blir firma-admin,
      adgangsgruppene blir rettigheter `nokkel:<slug>`, og adgang blir
      tildelinger. Prøvd uten tap av data.
- [x] Tilgang i fire lag: rettighet, rolle, gruppe og tildeling
      (gruppene er fjernet 21.12.2026, se «Enkel tilgang»). Super
      admin ser alt; firma-admin ser og endrer bare sine firmaer, og kan
      ikke gi en rettighet hen ikke har selv.
- [x] Personer i flere firmaer, med spørsmål (409) når mobilen eller
      e-posten finnes i et annet firma.
- [x] Tildelinger: gi, endre sluttid (tidligere eller senere), avslutt, og
      angre de første to minuttene.
- [x] Tilgangsstyring for super admin: roller, grupper og rettigheter.
- [x] Tjeneste-API: rettigheter meldes inn, `sjekk`, rettigheter per
      Drengr og personen.
- [x] Nøkkel: invitasjon med kanal, og `endret` i kø med nye forsøk og
      varsel (SMS og Varsler) etter 15 minutter.
- [x] Synk med Fiken gjennom Regnskapssjefen, prøvd mot
      liksom-Regnskapssjef.
- [x] Flaten etter Rev 2 kapittel 7: «I dag», «Gi adgang», sidepanel,
      søk i nettleseren, Ctrl+K, statusmerker (signalfargene), «Angre»,
      brødsmuler og Varsler.
- [x] Prøvene: 67 i Rust, 31 i vitest og 15 i Playwright (14 scenarioer).

Står igjen til brukeren:

- [x] Ja til å bygge i drift (13.12.2026). Natt-backupen fra samme dag
      var fersk.
- [ ] Se over flaten på https://kontakter.kode15.app. Prøveutgaven på
      `127.0.0.1:8001` nås bare fra raven, ikke fra PC-en.
- [ ] Pekerne i `2026-12-12-pekere-etappe-2.md` til `regnskapssjef` og
      `nokkel`.
- [ ] `REGNSKAPSSJEF_URL` i `.env` og tokenet i Bitvordr
      (`kontakter/regnskapssjef`), når Regnskapssjefen har kontrakten.
- [ ] Planen for etappe 2 slettes av brukeren i Ravnkodr når den er tatt i
      bruk.

Ikke i etappe 2: felles innlogging gjennom Nøkkel (SMS-koden er åpnet for
firma-admin til da), sending av e-post (kanalen lagres og sendes til
Nøkkel), lagrede visninger og redigering i tabellceller.

## Passkey og identitetstilbyder (13.12.2026)

Planen er `docs/planer-fremover/2026-12-13-innlogging-uten-sms.md`. Jørn sa
ja til punkt 1 og 3 til 5, og nei til lengre sesjoner (punkt 2) inntil
passkey er prøvd. Samtidig er retningen snudd: Kontakter er
identitetstilbyderen og fasiten for tilgang. Kontakter sender ikke tilgang
ut; tjenestene spør.

Levert og prøvd i kode, sjekk og prøveutgave, og bygd i drift 13.12.2026
(migreringen 0004 gikk).

- [x] Passkey bundet til `kode15.app` (`PASSKEY_RP_ID` i `compose.yaml`).
      Alle aktive personer med en rolle kan logge inn. Tilbud om passkey
      etter innlogging med SMS, og «Min innlogging» for å se og fjerne dem.
- [x] Bekreftelse på nytt (passkey eller SMS-kode) når innloggingen er
      bekreftet for mer enn 15 minutter siden, før super admin gis eller
      tas bort, før roller, grupper eller rettigheter endres, før et firma
      settes inaktivt, og før en ny passkey legges til.
- [x] Domenebundet SMS-kode (`@kontakter.kode15.app #123456`), så telefonen
      kan fylle inn koden selv.
- [x] OpenID Connect: oppsett, JWKS (ES256), authorize med PKCE, token,
      userinfo og logout. Klienter med `tjeneste klient ny|liste|av`
      (`ny` og `av` krever `--av <drengr>` fra 15.12.2026).
- [x] Ingen utsending: `endret`-køen til Nøkkel er borte, og tjenestene
      melder ikke inn rettigheter. Super admin lager rettighetene. Fra
      15.12.2026 registrerer også agenten dem, se «Registrert av agenten».
- [x] Sesjonskapselen gjelder fra roten (`Path=/`, eller `/web/` bak
      Ravnkodr), så den følger med til `oidc/`. Den gamle kapselen på
      `/api` fjernes ved neste innlogging eller utlogging.
- [x] Prøvene: Rust, vitest og 17 i Playwright, med passkey i en virtuell
      autentikator (e15) og innlogging for en tjeneste (e16).

Står igjen til brukeren:

- [x] Passkey prøvd og lagret på PC (Windows, Google Passordlagring),
      13.12.2026. SMS-koden går uten linja `@vert #kode`
      (`SMS_DOMENE` er av), fordi den ikke kom fram med linja.
- [ ] Passkey på telefonen.
- [ ] Norm «rutr» (`2026-12-13-peker-fra-raven-platform-rutr.md`):
      tjenestene når `api/tjeneste/*` på `http://kontakter.rutr.kode15.app`
      når `rutr-gateway` er bygget. Pekeren til Nøkkel oppdateres da.
- [ ] Pekeren til `nokkel` (og andre tjenester) i
      `2026-12-12-pekere-etappe-2.md`: innlogging med OIDC, og `sjekk` i
      stedet for en kopi av tilgangen.
- [ ] Bestem om sesjonene skal vare lenger (punkt 2 i planen), når passkey
      er prøvd.

## Gjennomgangen av veien videre (13.12.2026)

Jørn gikk gjennom forslagene for hva som bygges videre, punkt for punkt.

Innloggingen i Kontakter:

- Ett felles tjenestetoken (`shared` i Bitvordr), ikke ett per Drengr.
- [x] «Logg ut alle enheter» under «Min innlogging», og «Logg ut overalt»
      for super admin på personkortet. Avslutter øktene og tilgangstokenene
      med en gang (`api/utlogging/alle`, `api/personer/{id}/logg-ut`).
- [x] Hvor ofte Drengir spør er en innstilling i Kontakter, satt av super
      admin under Tilgangsstyring → Innstillinger (1–60 minutter, standard
      5). Drengr'ene leser den i OIDC-oppsettet (`kode15_sjekk_sekunder`)
      og i `api/tjeneste/innstillinger` (migreringen 0005).
- [x] «Logg ut» i hver Drengr går alltid via Kontakter (`oidc/logout`).
- Ingen krav til innlogging per rettighet: begrensningen ligger i rollen
  (for eksempel «gjest» med kort sluttid).
- Gjennomgang av tilganger venter til alt annet er på plass.
- Rotering av nøkler diskuteres senere. Grunnlaget er klart: nøklene har
  `kid`, og JWKS kan ha flere samtidig.

Drengir:

- `nokkel` kobles på Kontakter etter `docs/koble-til-kontakter.md`.
- Det trådløse nettet (`fortigate`, `WifiOmada`) holdes utenfor Kontakter.
- `kodelader`, `kontor-ventilasjon`, `epost`, `sikkerhetssjef` og
  `regnskapssjef` er egne utviklingsspor. De leser
  `docs/koble-til-kontakter.md` for å finne ut hvordan de kobler seg på.
- Lokaler, leie, møterom og besøkende blir en ny Drengr, `booking`, med
  eget utviklingsspor.

- [x] `docs/koble-til-kontakter.md` er fasiten for Drengir.
- [ ] Pekeren til `raven-platform` om norm «innlogging»
      (`raven-platform/handover/2026-12-13-peker-fra-kontakter-innlogging.md`).

## Offentlige klienter (14.12.2026)

Bestilt av `rutr-gateway`
(`handover/2026-12-14-peker-fra-rutr-gateway-offentlig-klient.md`), med
rammer fra Jørn: ingen hemmelighet for kartsiden, kodebyttet går gjennom
rutr-gateway uten CORS, og klienter med hemmelighet virker som før.

- [x] Migreringen 0006: feltet `offentlig` og en regel i databasen, så en
      klient enten er offentlig uten hemmelighet eller har en hemmelighet.
- [x] `tjeneste klient ny … --offentlig`. Ingen hemmelighet lages eller
      skrives ut. `klient liste` viser typen.
- [x] `oidc/token`: offentlig klient sender bare `client_id`, og en
      hemmelighet avvises. Klient med hemmelighet kan ikke utelate den.
      PKCE, `redirect_uri` og eierskapet til koden kreves for begge.
- [x] Discovery har `none`.
- [x] Prøvene: 6 nye i `tests/idp.rs`, blant dem `prompt=none`, userinfo
      og logout for den offentlige klienten.
- [x] Bygd i drift, og `rutr-gateway` registrert som offentlig klient med
      `https://rutr-gateway.kode15.app/oidc/tilbake`. Ukjent kode gjennom
      `rutr-gateway.kode15.app/auth/token` gir `invalid_grant`.
- [x] Peker til `rutr-gateway` om at klienten er registrert.

## Registrert av agenten, og to logoer (15.12.2026)

Bestilt av Jørn i `rutr-gateway`-chatten, etter at `deploi-dns` ble koblet
til innloggingen uten å synes under Tilgangsstyring → Rettigheter: den var
bare klient og spurte etter `kontakter:alt`.

- [x] Regelen: agenten som kobler en Drengr til innloggingen, registrerer
      rettighetene og klienten i Kontakter selv, og oppgir hvem den er med
      `--av <drengr>` (Drengr'en agenten arbeider i). Kontakter viser når
      og av hvem. Fasit: `docs/koble-til-kontakter.md`, punkt 2 og 3.
- [x] `tjeneste rettighet ny <drengr> <kortnavn> "<navn>" --av <drengr>` og
      `tjeneste rettighet liste [<drengr>]`. Registreringen legger ikke
      rettigheten i noen rolle. Det gjør super admin.
- [x] `tjeneste klient ny` og `klient av` krever `--av`. Uten den stopper
      kommandoen med en forklaring.
- [x] Migreringen 0007: `hendelse.agent`, `rettighet.endret_av` og
      `endret_agent`, `klient.endret` og `endret_agent`. Det som var
      registrert før, står uten «av hvem».
- [x] `--av` kan ikke kontrolleres: alle som kan kjøre `docker exec` på
      raven, kan skrive hva som helst. Den er en opplysning i loggen, ikke
      en adgangskontroll.
- [x] Tilgangsstyring → Rettigheter viser, per Drengr, tjenesten som
      logger inn gjennom Kontakter (type, adresser, når og av hvem) og
      «Registrert» på hver rettighet. Også Drengir som bare er klient,
      står der. `GET api/klienter` (super admin).
- [x] Loggen viser «agenten i <drengr>» der en agent har gjort endringen.
- [x] Topplinjen har én logo: hovedlogoen, som går til
      `https://kode15.no`. To logoer ved siden av hverandre ble prøvd og
      forkastet samme dag (Jørn: «ble ikke noe fint»). Domenelogoen
      KODE15.app brukes på sidene der folk helst kommer fra kode15.app.
      Tittelen «Kontakter» går til startsiden i Kontakter.
- [x] Brødsmulene begynner med en gaffel: `kode15.no` og `kode15.app` over
      hverandre med streker som løper sammen foran «Kontakter». Jørn
      godkjente den 15.12 («fungerer bra»). Den avviker fra `.k15-smuler`
      i webprofilen, som har ett ledd per nivå, og er meldt dit
      (`raven-platform/handover/2026-12-15-peker-fra-rutr-gateway-gaffel-i-brodsmulene.md`).
- [x] `web/kode15-logo.png` er kopiert fra webprofilen.
      `web/kode15-app-logo.png` er tatt ut.
- [x] `tjeneste rolle liste` og
      `tjeneste rolle rettighet <rolle> <rettighet> --av <drengr>`: agenten
      legger en rettighet i en rolle når super admin har sagt hvilken.
      Bare å legge til, ikke Kontakters egne rettigheter og ikke de faste
      rollene. Kommandolinjen har ingen bekreftelse på nytt, slik flaten
      har; den som kan kjøre `docker exec` på raven, kan fra før lage en
      super admin. Først brukt 15.12: Jørn ba agenten i `rutr-gateway`
      legge `deploi-dns:godkjenn` i rollen «Jørn impersonated».

## Hemmeligheter under Tilgangsstyring (15.12.2026)

Jørn ba 15.12 agenten i `rutr-gateway` bygge veiviseren for hemmeligheter
som femte fane under Tilgangsstyring. Hemmelighetene eies av Bitvordr;
fasit for målbildet og avgjørelsene står i
`bitvordr/handover/HANDOVER.md` («Veiviseren»).

- [x] Fanen Hemmeligheter, `#/tilgang/hemmeligheter`
      (`frontend/src/visninger/tilgang/Hemmeligheter.svelte` og
      `Veiviser.svelte`). To innganger: «Venter på deg» (bestilt av en
      agent) og «I bruk» (administratoren bytter selv). Tre steg: hva og
      hvorfor, verdien, ta i bruk.
- [x] Nettleseren kaller `https://bitvordr.kode15.app/api/` direkte, med
      økten i Bitvordr (`frontend/src/lib/bitvordr.ts`). Verdien går
      aldri gjennom Kontakter, og backenden her er ikke endret. Bitvordr
      slipper bare til opphavet `https://kontakter.kode15.app` (`FLATER`
      i `bitvordr/compose.yaml`), så fanen virker ikke i prøveutgaven
      eller på andre adresser; den sier da fra.
- [x] Tilgangen avgjøres av Bitvordr: `bitvordr:skriv` og passkey, sjekket
      mot Kontakter før hvert skrivende kall. Fanen viser hvorfor når noe
      mangler, og har «Koble til» (`oidc/logg-inn?til=` hos Bitvordr), som
      går av seg selv når personen alt er logget inn her.
- [x] Prøvd ende til ende i nettleser (Playwright) mot Bitvordrs
      prøvelager og en prøvecontainer: ny hemmelighet, bytte med omstart,
      angring, tilbakerulling når containeren ikke ble frisk, og
      bekreftelsen for kritiske drengir.
- [ ] Jørn prøver mot Bitwarden med prøveparet `bitvordr/prove`.
- [ ] Fanen ligger under Tilgangsstyring, som bare super admin ser.
      Firma-admin i KODE15 og nye adminroller får den når spørsmålet i
      `2026-12-15-peker-fra-rutr-gateway-admin-roller-og-bitvordr.md` er
      avgjort.
- Endres API-et i Bitvordr, må `frontend/src/lib/bitvordr.ts` følge med.

## Enkel tilgang: uten grupper (21.12.2026)

Jørn besluttet 21.12.2026 å forenkle tilgangen. Det var for mange ting å
vurdere på kryss og tvers. Tilgangen er nå rettighet, rolle og tildeling.

- [x] Gruppene er fjernet: migreringen 0008 sletter `gruppe`,
      `gruppe_firma`, `gruppe_drengr` og `gruppe_rolle`. Fanen «Grupper»,
      gruppene på firmakortet og i listene, og `api/grupper` er borte.
- [x] Regelen som står igjen: super admin kan gi alle roller. En
      firma-admin kan gi en rolle i sitt firma når hen har hver rettighet
      i rollen selv. Det er nytt at en firma-admin kan gi alle roller uten
      rettigheter (også leietager, leverandør og student), og at hen kan gi
      videre en rolle hen selv har. Ingen var firma-admin da dette ble
      gjort. Trengs en grense senere, er det ett felt på rollen
      («kan gis av firma-admin»), ikke grupper.
- [x] Én rettighet per Drengr er regelen (`<drengr>:bruk`), og oppdeling
      skjer bare på beskjed fra Jørn. Står i `AGENTS.md` og
      `docs/koble-til-kontakter.md`.
- [x] `tjeneste rettighet slett <drengr>:<slug> --av <drengr>` fjerner en
      rettighet som ikke ligger i noen rolle, og fører det i loggen.
      Rettighetene til Blogeditor ble slettet i drift 22.12.2026, etter at
      Jørn hadde tatt dem ut av rollen.
- [x] Blogeditor har én rettighet, `blogeditor:redigere`, som Jørn laget
      i flaten 22.12.2026 og la i rollen «Blogeditor». Blogeditor er stilt
      om til den og satt i drift samme dag, og de gamle navnene er fjernet
      i `blogeditor`, `rutr-gateway`, `wordpress-kode15-no` og her.
- [x] «Ny rettighet» i flaten (22.12.2026): super admin bestemmer selv
      `<drengr>:<type>`. Feltet «Drengr» foreslår alle Drengir med
      rettigheter eller innlogging gjennom Kontakter, og tar imot en ny.
      Det fulle navnet vises mens man skriver, «Lagre» er stengt til
      navnet er gyldig og ledig, og hver lagring lager én rettighet. Hver
      Drengr har «Ny rettighet for …». `POST api/rettigheter` krever
      typen (`slug`); den utledes ikke lenger av navnet.
- [x] Personkortet (22.12.2026): boksen «Roller» har knappen «Redigere»,
      som åpner valget av rolle for personen. Skuffen heter «Ny rolle» når
      den åpnes fra et personkort. «Gi adgang» er slettet fra toppen av
      personkortet og fra siden «Personer», som har «Ny person» i stedet
      (samme skjema, åpnet på ny person). «I dag», «Firmaer», firmakortet
      og Ctrl+K har fortsatt «Gi adgang».
- [x] Tid mellom bekreftelser per person (22.12.2026, migrering 0009):
      super admin velger på personkortet, under «Passkeys», hvor lenge en
      innlogging eller bekreftelse gjelder for personen før de farligste
      handlingene krever en ny: 15 minutter (standard), 1 time, 4 timer
      eller 12 timer. `PUT api/personer/{id}/bekreftelse` krever super
      admin og en innlogging som selv er bekreftet, og føres i loggen.
      Utkastet om passkey på tailnet-adresser fra 14.12 er forkastet
      (Jørn 22.12): tilgangen styres fra Kontakter, ikke tailnettet.
- [x] Flisen «Passkey» på «I dag» (27.12.2026): rute 05 i full bredde,
      med antall passkeys den innloggede har og en illustrasjon. Pekeren
      over flisen viser de tre stegene i en innlogging, og et trykk åpner
      skuffen «Slik virker passkey» med hele forklaringen og veien til
      «Min innlogging». README har seksjonen «Passkey».
- [x] «Super admin» og «Firma-admin» kan få rettigheter hos andre
      Drengir (Jørn 29.12.2026). Rollene var helt låst (`FASTE` i
      `src/tilgangsstyring.rs`, fra etappe 2), også for rettigheter som
      ikke er Kontakters. Nå står bare `kontakter:…` fast i de to, og
      super admin krysser av resten under Tilgangsstyring → Roller.
      `tjeneste rolle rettighet` rører ingen av dem. Super admin får ikke
      rettigheter av seg selv. «Firma-admin» gis i alle firmaer: en
      rettighet der går til administratoren i hvert firma, også hos
      leietagere og leverandører, og hen kan da gi videre roller som har
      den. Skal bare noen firma-admin ha noe, brukes en egen rolle. Dette
      svarer på punkt 1 i pekerne fra blogeditor og rutr-gateway 15.12.
- [ ] Jørn avgjør om agenter fortsatt skal kunne registrere rettigheter
      med `tjeneste rettighet ny`, eller om bare super admin lager dem.
- [x] Ingen Drengr brukte gruppene. De sto ikke i `oidc/userinfo` eller
      `api/tjeneste/…`.
- [x] Prøvene: Rust, vitest og 18 i Playwright. Hendelsene «Gruppe laget»
      og «Gruppe endret» står fortsatt i loggen.
- Spesifikasjonen Rev 2 (kapittel 3) og planen for etappe 2 beskriver
  fortsatt gruppene. De er historiske; dette avsnittet gjelder foran dem.

## Grenser

- Kontakter er bare bruker av databasen sin. Containeren `postgres`, nettet
  `postgres-nett` og volumet `postgres-data` røres ikke.
- Ingen egen backup og ingen data i containeren: Drengen `postgres` tar
  backupen hver natt.
- `.env` og `secrets/` er ikke i Git. Filene i `secrets/` leses aldri ut,
  og `DATABASE_URL` skrives aldri ut.
- Loggen og Git har bare ID-er. Prøvedata er oppdiktet.
- Kontakter varsler ikke når en rolle løper ut: den som leser registeret,
  får sluttiden og håndhever den selv.
- Nøkkelinvitasjonen prøves ikke på nytt i bakgrunnen.
- Kontakter sender ikke tilgang ut. Tjenestene spør (`oidc/userinfo` eller
  `api/tjeneste/sjekk`).
- Kontakter sletter aldri noe fra Fiken. En koblet kontakt som er borte fra
  Fiken, gir et varsel.

## Ikke i etappe 1

- Innlogging og invitasjon på e-post. E-post lagres fra start, men sendes
  ikke, fordi e-posttjenesten ikke er helt klar.
