---
title: "2026 12 12 Design Spec og Stack for kode15 app KONTAKTER Rev 2"
---

**Etappe 2: roller og rettigheter for KODE15, synkronisert med Fiken**

Erstatter Rev 1 (08.12.2026). Etappe 1 er levert og i drift på
kontakter.kode15.app. Beslutningene bak endringene står i
`handover/2026-12-12-gjennomgang-design-spec.md`.

# 1. Hva Kontakter er

Kontakter er KODE15s fasit for firmaer, personer, roller og rettigheter.
Ingen annen Drengr forvalter roller; de spør Kontakter. Fiken er fasit for
regnskapet, og de to registrene synkroniseres gjennom Regnskapssjefen.
Innloggingen eies av Nøkkel (felles innlogging).

Målet for etappe 2: super admin setter opp roller og grupper, firma-admin
forvalter personene i sitt eget firma, tjenestene spør Kontakter om
rettigheter, og Kontakter og Fiken holder hverandre oppdatert.

Etappen avhenger av tre leveranser utenfor Kontakter: nytt mandat og API hos
Regnskapssjefen for å opprette kontakter i Fiken, ombyggingen av Nøkkel, og
e-posttjenesten. Det som avhenger av dem, bygges mot liksom-tjenester og
kobles på når de er klare.

# 2. Firmaer og personer

En person kan høre til flere firmaer og har roller per firma. Mobil og
e-post er unike ID-er, og minst én av dem må være satt. Legges en person inn
med mobil eller e-post som alt finnes i et annet firma, spør Kontakter:
«Skal personen høre til både firma A og firma B?»

En privatperson får et firma med sitt eget navn. Studenter legges under
skolen sin. Personer og firmaer deaktiveres og slettes aldri.

# 3. Roller, grupper og rettigheter

Adgangsgruppene fra etappe 1 erstattes av en fri rolleliste (ACL) i fire
lag:

- **Rettighet:** noe en Drengr lar en person gjøre, for eksempel
  `nokkel:port` eller `bitvordr:skriv`. Hver Drengr melder inn sine egne.
  Kontakter har sine: `kontakter:alt` og `kontakter:eget-firma`.
- **Rolle:** en navngitt samling rettigheter. Rollen kan kreve sluttid.
  «Super admin» og «firma-admin» er roller som alle andre.
- **Gruppe:** bestemmer hvilke roller et firma kan gi, og hvilke Drengr
  rollene kan hente rettigheter fra. Et firma kan høre til flere grupper.
- **Tildeling:** en person får en rolle i ett firma, med sluttid.

Bare super admin oppretter roller og grupper. Ingen kan gi en rettighet de
ikke har selv. Firma-admin gir bare roller fra gruppene til sitt eget firma,
og bare til personer i det firmaet.

Rollene og adgangsgruppene fra etappe 1 overføres ved oppstart: hver gammel
rolle blir en rolle, hver adgangsgruppe en rettighet under `nokkel`, og
`admin` i KODE15 AS blir super admin.

# 4. Sluttid

Å gi en rolle skal ta to trykk. Hurtigvalgene er de samme som i etappe 1:
1 time, 4 timer, ut dagen, 1 uke, 1 måned, uten sluttid, og egen dato og
klokkeslett. «Uten sluttid» kan ikke velges for roller som krever sluttid.

«Endre» setter en ny sluttid, tidligere eller senere. «Avslutt nå» setter
den til nå. Gjenstående tid vises i klartekst, utløpte tildelinger står
igjen gråtonet, og personlista viser det som løper ut i dag.

# 5. Synk med Fiken

Kontakter snakker aldri med Fiken direkte, bare med API-et til
Regnskapssjefen. Firma og tilknytningen mellom person og firma lagrer
kontakt-ID og kontaktperson-ID fra Fiken.

Fiken eier firmanavn, organisasjonsnummer og fakturaadresse. Kontakter eier
roller, rettigheter, mobil og e-post.

Fra Fiken hentes alle kunder og leverandører med kontaktpersoner, jevnlig,
fordi Fiken ikke varsler om endringer. Når en person lagres i Kontakter,
slås den opp i Fiken på mobil eller e-post. Finnes den ikke, og har den en
rolle som berører regnskapet (leietager, ansatt, student eller leverandør),
opprettes den i Fiken uten godkjenning. Et firma opprettes bare i Fiken når
det har organisasjonsnummer, og slås opp på det. Treff på navn alene regnes
aldri som treff. Gjester legges aldri i Fiken.

Forsvinner en kontakt fra Fiken, blir personen ikke inaktiv i Kontakter.
Admin får et varsel.

Personene Nøkkel i dag henter fra Fiken, overføres én gang når Nøkkel
bygges om. Deretter er Kontakter fasit.

# 6. Innlogging

Nøkkel eier innloggingen. Den sender en engangskode på SMS eller e-post,
sender personen tilbake med en kortlivet, signert billett, og Kontakter
setter sin egen sesjonscookie.

Til Nøkkel er klar, beholdes innloggingen med SMS-kode fra etappe 1, men den
åpnes for alle med `kontakter:alt` eller `kontakter:eget-firma`.

Koden skrives aldri i loggen utenfor prøveutgaven, uansett kanal. Første
super admin opprettes fra kommandolinjen:
`docker exec kontakter tjeneste superadmin "<navn>" <mobil>`.

# 7. Adminflaten

Flaten følger KODE15s web-profil. Den viktigste brukeren er firma-admin som
gir en gjest adgang fra mobilen i døra; det skal ta under 20 sekunder.
«Gi adgang» kan derfor startes fra alle sider.

| Side | Innhold |
|---|---|
| Startside | «I dag» (utløper i dag, varsler, «Gi adgang») over nummererte ruter til områdene |
| Gi adgang | panel: hvem (søk eller nytt nummer), rolle, sluttid; spørsmålet om flere firmaer kommer her |
| Personer | liste med søk og filter; personkort med fanene Roller og sluttid, Firmaer, Nøkkel og Logg |
| Firmaer | liste; firmakort med fanene Personer, Grupper og roller, Fiken og Logg; nytt firma starter med organisasjonsnummer |
| Tilgangsstyring | roller, grupper og rettigheter; bare super admin |
| Varsler | avvik fra Fiken og meldinger til Nøkkel som ikke kom frem, hver med én handling som løser dem |
| Logg | hvem gjorde hva, med filter på person, firma og type |

Firma-admin ser de samme sidene, bortsett fra Tilgangsstyring, men bare for
sitt eget firma. Serveren håndhever det; flaten skjuler bare.

Personer og firmaer åpnes i et sidepanel ved siden av listen, som fyller
skjermen på mobil. Listene filtreres i nettleseren mens du skriver.
Endringer vises med en gang og kan angres i noen sekunder; å gi en rolle
vises likevel først når serveren har godkjent den. Bare «Avslutt nå» på en
annens adgang og deaktivering ber om bekreftelse. Ctrl+K åpner ett søk for
personer, firmaer og handlinger. Brødsmuler står på alle sider under
startsiden, og sluttid vises alltid i klartekst.

Komponentene flaten trenger utover dagens web-profil, skal inn i
`webprofil-kode15` før de brukes (peker til `raven-platform` i
`handover/`).

# 8. Nøkkel

«Send en nøkkelinvitasjon» kaller Nøkkel som i etappe 1. Admin velger SMS,
e-post eller begge. Invitasjonen prøves ikke på nytt i bakgrunnen.

Når roller, sluttid, mobil, e-post eller aktiv-merke endres, sender
Kontakter `POST {NOKKEL_URL}/api/kontakter/endret` med `{"person_id": 12}`.
Meldingen ligger i kø og sendes på nytt til Nøkkel har svart. Har den ikke
kommet frem etter 15 minutter, får den som ga rollen ett varsel på e-post
eller SMS.

Nøkkel kan beholde siste svar fra Kontakter og bruke det når Kontakter er
nede, til Kontakter er oppe igjen. Svaret har med sluttiden, så en adgang
som løper ut, stenger også mens Kontakter er nede.

# 9. API for tjenester

Alle kall har `Authorization: Bearer {TJENESTE_TOKEN}`, ett felles token
levert av Bitvordr fra `shared`. API-et nås bare fra `drengr-nett`;
web-gateway svarer 404 utenfra. Feil er JSON `{"feil": "…"}`.

| Kall | Svar |
|---|---|
| `PUT /api/tjeneste/rettigheter/{drengr}` med `[{"slug", "navn"}]` | melder inn Drengens rettigheter |
| `GET /api/tjeneste/sjekk?person=12&rettighet=nokkel:port` | `{"tillatt": true, "gyldig_til": "…"}` |
| `GET /api/tjeneste/rettigheter/{drengr}` | personene med rettigheter hos Drengen, med mobil, e-post og sluttid |
| `GET /api/tjeneste/personer/{id}` | personen med firmaer og roller |
| `GET /healthz` | uten token: at tjenesten lever |

`gyldig_til` er `null` når tildelingen er uten sluttid. Utløpte tildelinger
er ikke med i svarene.

# 10. Datamodell

| Tabell | Innhold |
|---|---|
| firma | som i etappe 1, pluss `fiken_kontakt_id` |
| person | som i etappe 1, uten `firma_id` |
| tilknytning | person, firma, `fiken_kontaktperson_id` |
| rettighet | drengr, slug, navn |
| rolle, rolle_rettighet | navn, krever sluttid; rettighetene i rollen |
| gruppe, gruppe_firma, gruppe_drengr, gruppe_rolle | gruppen, medlemmene og rollene den gir |
| tildeling | person, firma, rolle, `gyldig_til`, gitt av, gitt |
| utgaende | meldinger til Nøkkel som venter, med forsøk og varslet |
| invitasjon | som i etappe 1, pluss kanal |
| hendelse | som i etappe 1: bare ID-er |

`person_rolle`, `adgangsgruppe` og `person_adgang` fjernes etter
overføringen i kapittel 3.

# 11. Stack og drift

Som i etappe 1 (norm «stack»): Rust med axum og sqlx, Svelte 5, PostgreSQL i
Drengen `postgres`, relative adresser, skjemaet kjøres ved oppstart.

Hemmelighetene leveres som filer av Bitvordr og monteres som
Compose-secrets: `kontakter/postgres`, `kontakter/gatewayapi`,
`shared/tjeneste` og `kontakter/nokkel`. `.env` og `.env.example` har bare
åpne innstillinger.

Backup tas av Drengen `postgres`. En tilbakelesing av databasen `kontakter`
prøves én gang i etappen.

# 12. Grenser for agenten

Agenten arbeider bare i repoet `kontakter`. Behov hos Regnskapssjefen,
Nøkkel, Bitvordr og web-gateway skrives som pekere i `handover/`; Jørn
avgjør når de sendes, og agenten følger hver peker til den er utført.

Containeren `postgres`, nettet `postgres-nett` og volumet `postgres-data`
røres ikke. Filene i `secrets/` og `DATABASE_URL` leses eller skrives aldri
ut. Logg og Git har bare ID-er, og prøvedata er oppdiktet.

# 13. Ferdig når

**Agenten er ferdig når:**

- `bash sjekk.sh` er grønn, og sjekken etterlater ingen containere, nett
  eller volumer.
- Etappe 1-data er overført til roller og tildelinger uten tap.
- En firma-admin kan bare se og endre sitt eget firma, prøvd mot serveren.
- Ingen kan gi en rettighet de ikke har selv.
- «Endre» kan både korte ned og forlenge en tildeling.
- En person kan høre til to firmaer, og spørsmålet om begge firmaene vises.
- `sjekk` gir riktig svar før og etter at sluttiden er ute.
- Synken mot liksom-Regnskapssjefen oppretter, kobler og varsler som
  beskrevet, og legger aldri en gjest i Fiken.
- `endret` sendes på nytt og varsler én gang, prøvd mot liksom-Nøkkel.
- Ingen kode skrives i loggen når prøveutgaven ikke kjører.
- README, `HANDOVER.md`, `.env.example` og pekerne er oppdatert.

**Tjenesten er i drift når:**

- Kontakter svarer på kontakter.kode15.app med den nye flaten.
- Jørn er super admin og har satt opp rollene og gruppene for KODE15 og
  leietagerne.
- En firma-admin hos en leietager har logget inn og gitt en gjest adgang.
- Synken mot Fiken går mot den ekte Regnskapssjefen.
- Nøkkel spør Kontakter, og personene fra Fiken er overført.
- En backup av databasen `kontakter` er lest tilbake.
