# Pekere fra Kontakter etappe 2

Kontakter etappe 2 er bygget og prøvd mot liksom-tjenester i prøveutgaven
(12.12.2026). Den ekte koblingen krever arbeid i to andre repoer. Pekerne
under er forslag til kontrakt, slik Kontakter kaller i dag. Mottakeren kan
endre formen; da endres Kontakter etter.

## Til `regnskapssjef`: kontaktene i Fiken

Kontakter snakker aldri med Fiken selv, bare gjennom Regnskapssjefen. Fiken
eier firmanavn og organisasjonsnummer. Kontakter eier personene, mobil,
e-post og rollene.

Alle kall har `Authorization: Bearer <token>`. Tokenet ligger i Bitvordr
(forslag: `kontakter/regnskapssjef`), og Kontakter leser det fra
`REGNSKAPSSJEF_TOKEN_FIL`. Adressen står i `REGNSKAPSSJEF_URL`.

1. `GET api/kontakter/fiken?fersk=1`: alle kontakter, uten mellomlager.

   ```json
   { "kontakter": [
       { "contactId": 1001, "navn": "Fjordlys Design AS", "orgnr": "912345678",
         "epost": "post@fjordlys.example", "mobil": null,
         "kunde": true, "leverandor": false, "inaktiv": false,
         "kontaktpersoner": [
           { "contactPersonId": 2001, "navn": "Kari Fjord",
             "epost": "kari@fjordlys.example", "mobil": "40000101" } ] } ] }
   ```

2. `POST api/kontakter/fiken` med `navn`, `orgnr` (for firmaer), `mobil` og
   `epost` (for privatpersoner), `kunde` og `leverandor`. Svar:
   `{ "contactId": 9000001 }`.
3. `POST api/kontakter/fiken/{contactId}/kontaktpersoner` med `navn`,
   `mobil` og `epost`. Svar: `{ "contactPersonId": 9000002 }`.

Feil svares med HTTP-status og `{ "feil": "…" }`. Kontakter synker hvert
10. minutt, rett etter at en rolle med «Fiken» er gitt, og når super admin
trykker «Synk med Fiken nå». Liksom-Regnskapssjefen i
`src/liksom_regnskapssjef.rs` viser kontrakten i kode.

## Til `nokkel` og andre tjenester: Kontakter er identitetstilbyderen

Endret 13.12.2026 etter beslutning fra Jørn. Kontakter er fasiten for hvem
som er hvem og hvem som har tilgang til hva. Kontakter sender ingenting ut
når tilgang endres. Tjenestene spør Kontakter når de trenger svaret.

Det som er tatt bort fra etappe 1 og 2:

- `POST api/kontakter/endret` til Nøkkel, køen med nye forsøk og SMS-varselet
  etter 15 minutter. Ingen kopi av tilgang skal ligge hos Nøkkel.
- `PUT api/tjeneste/rettigheter/{drengr}`. Tjenestene melder ikke inn
  rettighetene sine. Super admin lager dem i Kontakter under
  Tilgangsstyring → Rettigheter, som `<drengr>:<slug>`. Adgangsgruppene fra
  etappe 1 finnes alt som `nokkel:<slug>`.

Dette står igjen:

1. `POST api/kontakter/invitasjon` til Nøkkel, med `kanal` (`sms`, `epost`
   eller `begge`): `{ "person_id": 12, "kanal": "sms" }`.

### Innlogging (OpenID Connect)

En tjeneste som vil ha innlogging for KODE15, sender brukeren til Kontakter
og får en kode tilbake. Det er vanlig OpenID Connect med kode og PKCE (S256).
Et ferdig OIDC-bibliotek kan brukes uten tilpasning.

- Oppsett: `https://kontakter.kode15.app/.well-known/openid-configuration`.
- Utsteder (`iss`): `https://kontakter.kode15.app`. ID-tokenet er signert med
  ES256, og nøklene ligger på `oidc/jwks`.
- Scope: `openid` og eventuelt `profile`, `email` og `phone`. `sub` er
  person-ID-en i Kontakter.
- `oidc/userinfo` med tilgangstokenet gir firmaer, roller og rettigheter,
  hentet fra databasen i det kallet gjøres. ID-tokenet har bare navnet og
  hvem personen er, ikke rettighetene.
- `oidc/logout?client_id=…&post_logout_redirect_uri=…` logger ut av Kontakter.
- Brukeren logger inn med passkey (bundet til `kode15.app`, så den virker
  for alle tjenestene) eller med SMS-kode. Er brukeren alt innlogget, går
  hen rett tilbake.

En tjeneste blir klient slik (på raven, i containeren `kontakter`):

    docker exec -i kontakter tjeneste klient ny nokkel "Nøkkel" \
      https://nokkel.kode15.app/oidc/tilbake --hemmelighet-fra-stdin

Hemmeligheten leses fra stdin og legges i Bitvordr hos tjenesten
(forslag: `nokkel/oidc_klient`). `tjeneste klient liste` viser klientene, og
`tjeneste klient av <id>` slår en av.

### Tilgang fra tjenestene (uten innlogget bruker)

Med det felles tjenestetokenet (`Authorization: Bearer`, under `shared` i
Bitvordr):

- `GET api/tjeneste/sjekk?person=12&rettighet=nokkel:port` svarer
  `{ "tillatt": true, "gyldig_til": "2026-12-12T20:00:00Z" }`. Svaret er
  levende og skal ikke lagres lenger enn kallet varer.
- `GET api/tjeneste/rettigheter/nokkel` gir rettighetene som finnes for
  Nøkkel (katalogen), uten personer.
- `GET api/tjeneste/personer/{id}` gir personen med firmaer og rettigheter.

Nøkkel må altså spørre Kontakter når en dør skal åpnes, eller ha en kort
hurtigbuffer. Sluttiden (`gyldig_til`) håndheves av den som spør.

## Til `raven-platform`: web-profilen

Flaten har statusmerker (signalfargene), skuff (sidepanel), kvittering med
«Angre» (toast), kommandopalett og filterbrikker. De er laget lokalt i
`frontend/src/stil.css` med bare `--k15-*`. Når `webprofil-kode15` har
komponenter for disse, byttes de lokale ut. Pekeren fra 12.12.2026
(`2026-12-12-peker-til-raven-platform-webprofil.md`) gjelder fortsatt.
