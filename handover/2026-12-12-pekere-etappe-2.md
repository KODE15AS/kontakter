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

## Til `nokkel`: invitasjon, endringer og rettigheter

Fra etappe 1 står pekeren om `api/kontakter/invitasjon` og
`api/kontakter/endret` i `2026-12-09-pekere-etappe-1.md`. Etappe 2 endrer
dette:

1. `POST api/kontakter/invitasjon` har nå også `kanal`: `sms`, `epost` eller
   `begge`. Kroppen er `{ "person_id": 12, "kanal": "sms" }`.
2. `POST api/kontakter/endret` (`{ "person_id": 12 }`) går nå gjennom en kø i
   Kontakter. Kommer meldingen ikke fram, prøves den på nytt med økende
   pause. Etter 15 minutter får den som ga rollen én SMS og et varsel.
   Nøkkel bør svare `{ "sendt": true }`.
3. Nytt: Nøkkel melder inn sine rettigheter med
   `PUT api/tjeneste/rettigheter/nokkel` og en liste
   `[{ "slug": "port", "navn": "Hovedporten" }, …]`. En rettighet som ikke er
   med i neste innmelding, blir inaktiv. Adgangsgruppene fra etappe 1 er
   overført som rettighetene `nokkel:<slug>`.
4. Nytt: Nøkkel kan spørre i stedet for å kopiere:
   `GET api/tjeneste/sjekk?person=12&rettighet=nokkel:port` svarer
   `{ "tillatt": true, "gyldig_til": "2026-12-12T20:00:00Z" }`.
   `GET api/tjeneste/rettigheter/nokkel` gir alle personer med en rettighet
   hos Nøkkel, med sluttid.

Alle kall til `api/tjeneste/…` bruker det felles tjenestetokenet
(`Authorization: Bearer`), som skal ligge under `shared` i Bitvordr.

## Til `raven-platform`: web-profilen

Flaten har statusmerker (signalfargene), skuff (sidepanel), kvittering med
«Angre» (toast), kommandopalett og filterbrikker. De er laget lokalt i
`frontend/src/stil.css` med bare `--k15-*`. Når `webprofil-kode15` har
komponenter for disse, byttes de lokale ut. Pekeren fra 12.12.2026
(`2026-12-12-peker-til-raven-platform-webprofil.md`) gjelder fortsatt.
