# Koble en Drengr til Kontakter

Fasit for alle Drengir som har personer som brukere. Den som endrer
innloggingen, rollene eller tjeneste-API-et i Kontakter, oppdaterer denne
fila i samme commit.

## 1. Hva Kontakter eier

Kontakter er identitetstilbyderen for KODE15 og fasiten for tilgang:
personer, firmaer, roller, rettigheter og innloggingen (passkey og kode på
SMS). Jørn besluttet dette 13.12.2026.

- En Drengr har ingen egne brukere og ingen kopi av hvem som har tilgang.
- Kontakter sender aldri tilgang ut. Drengr'en spør når den trenger svaret.
- En person som er logget inn i Kontakter, kommer inn i alle Drengir og
  kan gjøre det rollene hens tillater, uten ny innlogging.

Utenfor Kontakter: det trådløse nettet (Omada-passord) og kall mellom
maskiner uten person (de bruker tjenestetokenet, punkt 5).

## 2. Rettigheter

En rettighet heter `<drengr>:<slug>`, for eksempel `nokkel:port`.

**Én rettighet per Drengr er regelen** (Jørn 21.12.2026): `<drengr>:bruk`,
som gir hele Drengr'en. Del bare opp når Jørn har sagt at noen skal kunne
mindre enn andre i dag. Registrer ikke rettigheter for senere bruk.

Tilgangen har tre begreper: rettighet, rolle og tildeling (en person får
en rolle i ett firma, med eller uten sluttid). Grupper finnes ikke lenger
(21.12.2026).

**Agenten som kobler en Drengr til innloggingen, registrerer rettighetene
i Kontakter selv** (Jørn 15.12.2026), på raven:

    docker exec kontakter tjeneste rettighet ny <drengr> <slug> "<Navn>" --av <drengr>

`--av` er Drengr'en agenten arbeider i, altså chatten den sitter i, for
eksempel `--av rutr-gateway`. Den må være med. Kontakter viser den under
Tilgangsstyring → Rettigheter og i loggen, sammen med tidspunktet
(«15.12. kl. 11.05 av agenten i rutr-gateway»). Kontakter kan ikke
kontrollere opplysningen: alle som kan kjøre `docker exec` på raven, kan
skrive hva som helst der. Skriv derfor alltid riktig Drengr.

`tjeneste rettighet liste [<drengr>]` viser det som er registrert. Super
admin kan fortsatt lage rettigheter i flaten, og da står personen der.

En rettighet som ble registrert ved en feil, og som ikke ligger i noen
rolle, kan slettes:

    docker exec kontakter tjeneste rettighet slett <drengr>:<slug> --av <drengr>

Ligger den i en rolle, tar super admin den ut i flaten først. Slettingen
står i loggen.

Registreringen gir ingen tilgang. Rettigheten ligger ikke i noen rolle før
**super admin har bestemt hvilken rolle** (for eksempel «gjest»), og hvem
som får rollen, bestemmes av mennesker. Begrensningen ligger i rollen: en
gjest får en kort tildeling med sluttid og bare rettighetene rollen har.

Rollene «Super admin» og «Firma-admin» kan få rettigheter hos andre
Drengir (Jørn 29.12.2026). Det gjør bare super admin selv, i flaten.
Kontakters egne rettigheter i de to rollene er faste. «Firma-admin» gis i
alle firmaer, så en rettighet der går til administratoren i hvert firma.
Super admin har ingen rettighet av seg selv: ligger rettigheten ikke i en
rolle personen har, svarer Kontakter nei.

Super admin legger rettigheten i rollen under Tilgangsstyring → Roller.
Har super admin sagt til agenten hvilken rolle det skal være, kan agenten
gjøre det:

    docker exec kontakter tjeneste rolle liste
    docker exec kontakter tjeneste rolle rettighet <rolle> <drengr>:<slug> --av <drengr>

Alle som har rollen, får rettigheten med det samme, så agenten gjør dette
bare på beskjed fra super admin, og skriver i handoveren hvem som bestemte
det. Agenten kan bare legge til, og ikke i rollene «Super admin» og
«Firma-admin». Å ta en rettighet ut av en rolle, og å gi de to rollene en
rettighet, gjør super admin i flaten.

Drengr'en melder ikke inn rettigheter mens den kjører:
`PUT api/tjeneste/rettigheter/<drengr>` svarer 405. Bruk heller ikke
Kontakters egne rettigheter (`kontakter:alt`, `kontakter:eget-firma`) som
tilgang til en annen Drengr.

Katalogen for Drengr'en kan leses med
`GET api/tjeneste/rettigheter/<drengr>`:

```json
{ "rettigheter": [ { "slug": "nokkel:port", "navn": "Hovedporten", "aktiv": true } ] }
```

## 3. Innlogging (OpenID Connect)

Vanlig OIDC med kode og PKCE (S256). Et ferdig OIDC-bibliotek kan brukes
uten tilpasning.

- Oppsett: `https://kontakter.kode15.app/.well-known/openid-configuration`
- Utsteder (`iss`): `https://kontakter.kode15.app`
- ID-tokenet er signert med ES256. Nøklene ligger på `oidc/jwks`, og
  Drengr'en velger nøkkel etter `kid`, så nøkkelen kan byttes uten at noen
  Drengr endres.
- Scope: `openid`, og eventuelt `profile`, `email` og `phone`. `sub` er
  person-ID-en i Kontakter.
- ID-tokenet sier hvem personen er, aldri hva hen har tilgang til. Tilgangen
  hentes fra `oidc/userinfo` med tilgangstokenet (gyldig i 1 time):

```json
{ "sub": "12", "name": "Kari Fjord", "phone_number": "+4740000101",
  "firmaer": [ { "id": 3, "navn": "Fjordlys Design AS",
                 "roller": [ { "slug": "gjest", "navn": "Gjest", "gyldig_til": "2026-12-14T16:00:00Z" } ] } ],
  "rettigheter": [ { "rettighet": "nokkel:port", "gyldig_til": "2026-12-14T16:00:00Z" } ] }
```

`gyldig_til` er `null` når tildelingen ikke har sluttid. Drengr'en
håndhever sluttiden selv.

Drengr'en blir klient slik, på raven. Agenten registrerer den, og `--av`
(Drengr'en agenten arbeider i, se punkt 2) må være med:

    docker exec -i kontakter tjeneste klient ny <drengr> "<Navn>" \
      https://<drengr>.kode15.app/oidc/tilbake --hemmelighet-fra-stdin --av <drengr>

Hemmeligheten (minst 32 tegn) leses fra stdin og legges i Bitvordr hos
Drengr'en. `tjeneste klient liste` viser klientene, og
`tjeneste klient av <id> --av <drengr>` slår en av. Tjenestene står under
Tilgangsstyring → Rettigheter, hver under sin Drengr, med når de sist ble
registrert og av hvem.

### Offentlige klienter (side i nettleseren)

En side som kjører i nettleseren, for eksempel kartet i `rutr-gateway`,
kan ikke holde på en hemmelighet. Den registreres som offentlig klient
(OAuth 2.1), uten hemmelighet:

    docker exec kontakter tjeneste klient ny <drengr> "<Navn>" \
      https://<drengr>.kode15.app/oidc/tilbake --offentlig --av <drengr>

- Kodebyttet på `oidc/token` sender bare `client_id` i skjemaet, sammen
  med `code`, `redirect_uri` og `code_verifier`
  (`token_endpoint_auth_methods_supported` har `none`).
- Sender en offentlig klient en hemmelighet likevel (Basic eller
  `client_secret`, også tom), svarer Kontakter `invalid_client`. En klient
  med hemmelighet kan ikke utelate den.
- PKCE (S256), riktig `redirect_uri` og at koden er utstedt til klienten,
  kreves for begge typene. Koden gjelder i 60 sekunder og brukes én gang.
- Klienten er enten offentlig eller har en hemmelighet, aldri begge. Det
  håndheves i databasen. `tjeneste klient ny` med den andre typen bytter
  type og fjerner den gamle hemmeligheten.
- Kontakter har ikke CORS. Kodebyttet må gå gjennom Drengr'ens egen
  adresse, som `rutr-gateway` gjør med `/auth/token` til `oidc/token`.

Offentlige klienter i drift: `rutr-gateway` (14.12.2026),
`jorn-impersonated` (14.12.2026), `deploi-dns` (15.12.2026), `bitvordr`
(15.12.2026) og `blogeditor` (22.12.2026, kodebyttet over Øst-Vest).

Trenger en Drengr å vite at personen logget inn med passkey og ikke kode
på SMS, står det i `amr` i ID-tokenet: `["hwk", "user"]` for passkey,
`["sms"]` for kode. `bitvordr` krever passkey for å lagre og levere.

## 4. Hvor lenge et svar gjelder, og utlogging

- **Spør igjen.** En Drengr kan stole på et svar fra Kontakter (egen økt
  eller hurtigbuffer) i så mange sekunder som `kode15_sjekk_sekunder` i
  OIDC-oppsettet, eller `sjekk_sekunder` i `api/tjeneste/innstillinger`.
  Standard er 5 minutter. Super admin endrer det under
  Tilgangsstyring → Innstillinger, og det gjelder alle Drengir. Etter det
  spør Drengr'en igjen (`oidc/userinfo` eller `api/tjeneste/sjekk`). Slik
  faller en sperret person ut innen den tiden.
- **Logg ut.** Hver Drengr har en «Logg ut»-knapp, og den går alltid via
  Kontakter:
  `https://kontakter.kode15.app/oidc/logout?client_id=<drengr>&post_logout_redirect_uri=<registrert adresse>`.
  Avslutter Drengr'en bare sin egen økt, er personen fortsatt logget inn i
  Kontakter og kommer rett inn igjen.
- **Logg ut overalt.** Personen kan logge ut alle enhetene sine under
  «Min innlogging», og super admin kan gjøre det fra personkortet. Da
  slutter øktene i Kontakter og tilgangstokenene til Drengr'ene med en
  gang. Drengr'ens egen økt faller ut ved neste spørsmål.
- **Når Kontakter ikke svarer:** bruk det siste svaret høyst
  `sjekk_sekunder`, og avvis etter det. Er en Drengr nødt til å virke uten
  Kontakter, for eksempel en dør, beslutter Jørn regelen for den Drengr'en.

## 5. Kall uten innlogget person (tjenestetokenet)

Med det felles tjenestetokenet (`Authorization: Bearer`, under `shared` i
Bitvordr):

- `GET api/tjeneste/sjekk?person=12&rettighet=nokkel:port` gir
  `{ "tillatt": true, "gyldig_til": "2026-12-14T16:00:00Z" }`.
- `GET api/tjeneste/personer/{id}` gir `{ "hentet": "…", "person": {…} }`,
  med samme firmaer, roller og rettigheter som `oidc/userinfo`.
- `GET api/tjeneste/rettigheter/<drengr>` gir katalogen (punkt 2).
- `GET api/tjeneste/innstillinger` gir
  `{ "sjekk_minutter": 5, "sjekk_sekunder": 300 }`.

Øst-Vest (norm «rutr»): kallene går til `http://kontakter.rutr.kode15.app`
når rutr-inngangen er bygget. Til da `http://kontakter:8000` på
`drengr-nett`.

### OIDC fra tjeneren over Øst-Vest

Kodebyttet, userinfo og nøklene går fra tjeneren til Drengr'en over
`http://kontakter.rutr.kode15.app` (i drift 21.12.2026):

- Bare `/oidc/token`, `/oidc/userinfo` og `/oidc/jwks`. Resten svarer 404
  fra rutr. Nettleseren går alltid til `https://kontakter.kode15.app`
  (`oidc/authorize` og `oidc/logout`).
- `iss` er fortsatt `https://kontakter.kode15.app`. Les oppsettet, og bytt
  `token_endpoint`, `userinfo_endpoint` og `jwks_uri` til rutr-adressen.
- Drengr'en må stå i `brukes_av` for ruten i drengregisteret i
  `rutr-gateway`, ellers svarer rutr 403. I dag: `blogeditor`. Meld en ny
  Drengr med en peker til `rutr-gateway/handover/`.

## 6. Sjekkliste for en ny Drengr

1. Registrer rettigheten `<drengr>:bruk` med `tjeneste rettighet ny` og
   `--av` (én, se punkt 2), og be super admin legge den i en rolle.
2. Registrer klienten med `tjeneste klient ny` og `--av`, og legg
   hemmeligheten i Bitvordr.
3. Logg inn med OIDC (kode og PKCE), og hent tilgangen fra `oidc/userinfo`.
4. Spør igjen etter `sjekk_sekunder`, og håndhev `gyldig_til`.
5. «Logg ut» går til `oidc/logout`.
6. Ingen egne brukere, passord eller kopier av tilgang.
