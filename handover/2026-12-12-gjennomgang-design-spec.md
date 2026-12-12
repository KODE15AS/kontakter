# Gjennomgang av design spec Rev 1 — kontakter

Dato: 2026-12-12. Jørn og agenten gikk gjennom de 13 kapitlene i
«2026 12 08 Design Spec og Stack for kode15 app KONTAKTER Rev 1», som ble
skrevet før Bitvordr og felles innlogging var besluttet. Vurderingene følger
norm «mythbusters». Beslutningene under er Jørns og er grunnlaget for planen
for etappe 2. Ingenting er bygget ennå.

## Kort

Spesifikasjonen var sterk som byggeoppdrag (kapittel 4, 5, 9 og 10) og svak
der den møtte tjenestene rundt: hemmeligheter, eksponering, Nøkkel og
innlogging. Beslutningene her endrer Kontakter fra et register med faste
roller og adgangsgrupper til fasit for roller og rettigheter for hele
KODE15, synkronisert med Fiken.

| Kapittel | Vurdering |
|---|---|
| 1 Hva Kontakter er | Plausible |
| 2 Minstekrav | Plausible |
| 3 Ikke i etappe 1 | Confirmed |
| 4 Datamodell | Plausible |
| 5 Adgang med sluttid | Confirmed |
| 6 Innlogging | Busted på sikt |
| 7 Adminflaten | Confirmed |
| 8 Nøkkelinvitasjon | Plausible |
| 9 API for tjenester | Plausible |
| 10 Stack | Confirmed |
| 11 Eksponering, hemmeligheter og drift | Busted for hemmelighetene |
| 12 Grenser for agenten | Plausible |
| 13 Ferdig når | Plausible |

## Beslutninger

### Kontakter og Fiken (kapittel 1)

- Kontakter er fasit for personer, roller og adgang. Fiken er fasit for
  regnskapet.
- Firma og tilknytningen mellom person og firma får feltene for kontakt-ID
  og kontaktperson-ID i Fiken.
- Kontakter og Fiken synkroniseres begge veier, gjennom Regnskapssjefen.
  Kontakter snakker aldri med Fiken direkte.
- **Fiken eier** firmanavn, organisasjonsnummer og fakturaadresse.
  **Kontakter eier** roller, adgang, mobil og e-post.
- Fra Fiken til Kontakter: alle kunder og leverandører med kontaktpersoner.
  Fra Kontakter til Fiken: bare personer med roller som berører regnskapet
  (leietager, ansatt, student, leverandør). Aldri gjest.
- Når en person lagres i Kontakter, sjekkes Fiken. Finnes den ikke, opprettes
  den i Fiken uten godkjenning. Et firma opprettes bare i Fiken når det har
  organisasjonsnummer.
- Oppslaget gjøres på mobil eller e-post for personer og på
  organisasjonsnummer for firmaer. Treff på navn alene regnes ikke som treff.
- Sletting i Fiken gjør ingen inaktiv i Kontakter. Det blir et varsel til
  admin.
- Personene som ligger i Fiken for Nøkkel i dag, overføres én gang når
  Nøkkel bygges om. Deretter er Kontakter fasit.
- Konsekvens: Regnskapssjefen kan i dag ikke opprette kontakter i Fiken, og
  skriving går som bestilling Jørn godkjenner. Å opprette uten godkjenning
  krever et nytt mandat for Regnskapssjefen (norm «organisasjon»).

### Firmaer og personer (kapittel 2)

- En person kan høre til flere firmaer, med roller per firma.
- Legges en person inn med mobil eller e-post som alt finnes i et annet
  firma, spør Kontakter: «Skal personen høre til både firma A og firma B?»
- Firma-admin logger inn og forvalter personene i sitt eget firma etter
  rollelisten.

### Roller, grupper og rettigheter (kapittel 4)

- Adgangsgrupper fjernes. Adgang blir rettigheter i roller.
- Rollelisten (ACL) er fri: nye roller kan opprettes etter behov.
- Fire lag:
  - **Drengr** melder inn sine rettigheter (for eksempel «åpne porten»).
  - **Roller** er samlinger av rettigheter. «Super admin» og «firma-admin»
    er roller.
  - **Grupper** bestemmer hvilke roller et firma kan gi. Både firmaer og
    Drengr kan høre til en gruppe. Et leietagerfirma i gruppen
    «Leietagere» kan registrere egne kontakter og gi dem rollene gruppen
    har, for eksempel «gjest».
  - **Tildeling:** en person får en rolle i et bestemt firma, med sluttid.
- Regler: bare super admin oppretter roller. Ingen kan gi en rettighet de
  ikke har selv. Firma-admin gir bare roller som er merket for sitt firma.
- Kravet om sluttid for gjest og leverandør blir en egenskap på rollen
  («krever sluttid»).
- Inaktive personer beholdes med navn, mobil og e-post, som i dag.

### Sluttid (kapittel 5)

- «Forleng» blir «Endre». Admin setter en ny sluttid, tidligere eller
  senere. I dag kan «Forleng» forkorte en adgang uten at det synes, fordi
  sluttiden regnes fra nå (`src/adgang.rs`).

### Innlogging (kapittel 6)

- Innloggingen flyttes til Nøkkel (felles innlogging). Koder skal kunne
  sendes på e-post som alternativ til SMS, så oppsettet av kanal låses ikke
  nå.
- Krav til den nye innloggingen: koden skrives aldri i loggen utenfor
  prøveutgaven, uansett kanal. I dag skriver Kontakter koden i loggen også
  når `SMS_AKTIV` mangler i `.env`.

### Adminflaten (kapittel 7)

- Visninger for roller og grupper erstatter adgangsgruppene. Bare super
  admin ser dem.
- Personkortet viser alle firmaene personen hører til, med roller og
  sluttid per firma, og om personen er koblet til Fiken.
- Firma-admin bruker samme flate, men ser bare sitt eget firma, også i
  loggen. Det håndheves i serveren.

### Nøkkel (kapittel 8)

- Invitasjonen sendes når admin trykker på knappen. Admin velger SMS,
  e-post eller begge.
- «Endret» sendes på nytt til Nøkkel har svart.
- Kommer «endret» ikke frem, varsles den som ga rollen (super admin eller
  firma-admin) på e-post eller SMS. Varselet sendes én gang etter en tid,
  ikke ved hvert forsøk.
- Når Kontakter er nede, bruker Nøkkel siste svar til Kontakter er oppe
  igjen. Svaret har med sluttiden, så en adgang som løper ut, stenger også
  mens Kontakter er nede.

### API for tjenester (kapittel 9)

- Roller og rettigheter forvaltes bare i Kontakter. De andre tjenestene har
  ingen egne tabeller for roller.
- Tjenestene spør om én person og én rettighet og får ja eller nei med
  sluttid. Nøkkel kan i tillegg hente listen over sine egne rettigheter.
- Ett felles tjenestetoken under `shared` i Bitvordr. Konsekvens: Kontakter
  kan ikke se hvilken Drengr som spør, og alle med tokenet kan spørre om
  alt. Det er akseptabelt fordi `api/tjeneste/` bare nås fra `drengr-nett`
  og er stengt utenfra.

### Drift og neste spesifikasjon (kapittel 11 til 13)

- Hemmelighetene leveres av Bitvordr. `.env.example` viser bare de åpne
  innstillingene.
- Oppdraget sier hvem som eier hvert steg helt til den offentlige adressen
  svarer.
- Listen «Ferdig når» deles i «agenten er ferdig» og «tjenesten er i
  drift».

## Åpne punkter

- Ingen har prøvd å lese tilbake en backup av databasen `kontakter`.
- Alt som sendes på e-post, venter på e-posttjenesten.
