# Plan for Kontakter etappe 2 (Δ)

Grunnlaget er design spec Rev 2 (`handover/2026-12-12-design-spec-kontakter-rev-2.md`)
og beslutningene i `handover/2026-12-12-gjennomgang-design-spec.md`. Planen er
skrevet og bygget av agenten på oppdrag fra Jørn 12.12.2026, i prøveutgaven.
Produksjonen røres ikke før Jørn har sett resultatet.

Etappe 2 er en start. Modellen med rettigheter som Drengene melder inn, roller
og grupper er laget for at flere tjenester for leietagerne (booking, wifi,
lading, skjermer og annet) kan kobles på uten nye tabeller i Kontakter: en ny
tjeneste melder inn sine rettigheter, super admin legger dem i roller, og
gruppene bestemmer hvem som kan gi dem.

## Steg

1. **Skjema og overføring** (`migrations/0003_etappe_2.sql`). Nye tabeller:
   `tilknytning`, `rettighet`, `rolle`, `rolle_rettighet`, `gruppe`,
   `gruppe_firma`, `gruppe_drengr`, `gruppe_rolle`, `tildeling`, `utgaende`,
   `varsel`. Data fra etappe 1 overføres i samme migrering: `admin` i KODE15 AS
   blir super admin, `admin` i andre firmaer blir firma-admin, hver
   adgangsgruppe blir rettigheten `nokkel:<slug>` i en egen rolle, og
   adganger og roller blir tildelinger. `person_rolle`, `adgangsgruppe`,
   `person_adgang` og `person.firma_id` fjernes. Prøve: data fra etappe 1
   overføres uten tap.
2. **Tilgang i serveren.** Den innloggede har rettighetene fra sine
   tildelinger. `kontakter:alt` (super admin) ser alt; `kontakter:eget-firma`
   (firma-admin) ser og endrer bare sine firmaer. Reglene håndheves i hver
   rute. Ingen kan gi en rolle med en rettighet de ikke har selv, og
   firma-admin gir bare roller fra gruppene til firmaet.
3. **Personer i flere firmaer.** Mobil og e-post er unike. Finnes de i et
   annet firma, svarer serveren 409 med personen, og flaten spør om personen
   skal høre til begge.
4. **Tildelinger** erstatter adgang: gi, endre (tidligere eller senere),
   avslutt, og angre de første to minuttene.
5. **Tilgangsstyring** for super admin: roller, grupper og rettigheter.
6. **Tjeneste-API:** `PUT rettigheter/{drengr}`, `GET sjekk`,
   `GET rettigheter/{drengr}`, `GET personer/{id}`.
7. **Nøkkel:** invitasjon med kanal (SMS, e-post, begge). `endret` går i kø
   (`utgaende`), sendes på nytt med økende pause, og etter 15 minutter får
   den som ga rollen ett varsel på SMS og i Varsler.
8. **Fiken gjennom Regnskapssjefen** (liksom-Regnskapssjef i prøvene):
   henter kontakter, kobler og oppretter etter reglene i Rev 2, og varsler
   når en koblet kontakt er borte. Kontrakten er foreslått i en peker.
9. **Flaten** etter Rev 2 kapittel 7: startside med «I dag», «Gi adgang» fra
   alle sider, sidepanel, filtrering i nettleseren, kvittering med «Angre»,
   Ctrl+K, statusmerker og brødsmuler. Komponentene lages lokalt med bare
   `--k15-*` til web-profilen har dem.
10. **Prøver og dokumenter:** Rust-prøvene og Playwright-scenarioene skrives
    om, README og HANDOVER oppdateres, og pekerne til Regnskapssjefen og
    Nøkkel ligger i `handover/`.

## Ikke i denne omgangen

- Felles innlogging gjennom Nøkkel (venter på normen «innlogging»). SMS-koden
  i Kontakter åpnes for firma-admin til da.
- Sending av e-post (venter på e-posttjenesten). Kanalen lagres og sendes til
  Nøkkel, og varsler går på SMS.
- Lagrede visninger og redigering i tabellceller.
