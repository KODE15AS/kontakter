# Overlevering 0 til 1 — kontakter

Skrevet 9.12.2026 i Cursor, fra chatten i `ravnkodr`, på bestilling fra
Jørn. Chat 1 går i Cursor, i `~/dev/kontakter`. Målbildet står i
`HANDOVER.md`, som foreløpig bare har punktene fra malen.

Denne fila er til chatten i Cursor. Agentene i Ravnkodr bygger etter
spesifikasjonen Jørn gir dem, ikke etter denne.

## Oppdraget for chat 1

1. **Gå gjennom spesifikasjonen med Jørn én gang til.** Jørn kaller den
   Dokument 1. Han eier den og retter den selv. Foreslå endringer som
   tekst han kan lime inn, punkt for punkt. Det blir antagelig en ny
   revisjon.
2. **Følg med når Ravnkodr bygger.** Jørn åpner Prosjektet `kontakter` i
   Ravnkodr og laster opp spesifikasjonen. Se «Slik følger du med».
3. **Feil i Ravnkodr selv** rettes ikke herfra. De hører til chatten i
   `~/dev/ravnkodr`. Skriv ned hva som skjedde, og si det til Jørn.

## Tilstanden, sett 9.12.2026

- **Repoet er bare malen fra Ravnkodr:** `README.md`, `AGENTS.md`,
  `handover/HANDOVER.md`, `compose.yaml`, `Dockerfile`, `sjekk.sh`,
  `src/main.rs` og `web/`. To commits.
- **`README.md` og `HANDOVER.md` sier ingenting om PostgreSQL, Nøkkel
  eller SMS.** README sier «Prosjektet har ingen backup av `data/`
  ennå». Det er fra malen, og stemmer ikke med spesifikasjonen. Da
  `postgres` ble bygget, stoppet Ravnkodr og spurte fordi README og
  HANDOVER sa ulike ting. Spesifikasjonen bør derfor si at den gjelder
  foran begge, og at agenten skal oppdatere dem.
- **`.env` har bare `DATABASE_URL`.** Fila er utenfor Git og bare lesbar
  for Jørn. Innlogging prøvd 9.12.2026: brukeren `kontakter`, databasen
  `kontakter`, ingen tabeller. Verdien skal aldri skrives ut. De andre
  verdiene legger Jørn inn.
- **Drengen `postgres` kjører:** PostgreSQL 18.7 i containeren
  `postgres`, på nettet `postgres-nett`, som ikke har noen vei ut.
  Backupen går hver natt kl. 02.35. Dumpen fra 9.12.2026 lot seg
  dekryptere og lese.
- **Nettene `drengr-nett` og `postgres-nett` finnes.** Port 8000 er
  ledig på raven.
- **Containeren `nokkel` kjører.**
- **Containeren `kontakter` er stoppet.** Prosjektet åpnes derfor ikke
  som «i drift» i Ravnkodr: agentene kan bygge uten å spørre, og
  agentene når websiden med nettleseren sin.
- **Websiden** vises under `/web/` i Ravnkodr, og på roten på
  `https://cadify104raven.tail14de1b.ts.net:8446/`.

## Spesifikasjonen

Dokument 1 ligger hos Jørn, ikke i repoet. Den ble skrevet for SQLite.
Disse endringene til PostgreSQL ble avtalt 8.12.2026. Se etter at de er
med i revisjonen Jørn kommer med:

- **Beslutning:** databasen er PostgreSQL i Drengen `postgres`, etter
  norm «stack». Kontakter har ingen egen databasefil.
- **Forutsetning, som er oppfylt:** databasen `kontakter` og brukeren
  `kontakter` er opprettet, og `DATABASE_URL` ligger i `.env`.
- **Datamodell:** tjenesten kobler til med `DATABASE_URL`. Tidspunkter
  lagres som `timestamptz` og vises i norsk tid.
- **Stack:** sqlx for PostgreSQL. Skjemaet ligger i `migrations/` og
  kjøres ved oppstart, så tjenesten starter mot en tom database og
  lager tabellene selv.
- **Ingen database under bygging.** `docker build` når ikke databasen.
  sqlx-makroene som sjekker spørringene ved kompilering (`query!`),
  brukes ikke, eller brukes med lagrede metadata (`sqlx prepare`).
- **Prøver:** `sjekk.sh` starter en midlertidig PostgreSQL 18 med eget
  navn og eget nett, kjører prøvene mot den, og fjerner alt etterpå,
  også volumet, og også når en prøve feiler. Prøvene kjøres aldri mot
  containeren `postgres`.
- **Compose:** nettene `drengr-nett` og `postgres-nett`, begge
  eksterne, og port 8000 bare på localhost. Ikke noe volum for data.
  SMS til GatewayAPI går over `drengr-nett`.
- **`.env`:** `.env.example` viser formen, med `DATABASE_URL` først.
  `DATABASE_URL` skal ikke endres, og verdien skal aldri skrives ut i
  terminalen, i samtalen eller i loggen.
- **Backup:** tas av Drengen `postgres`. Kontakter har ikke egen
  backup, og README viser dit.
- **Grenser for agenten:** rør ikke containeren `postgres`, nettet
  `postgres-nett` eller volumet `postgres-data`. Les ikke `.env` inn i
  samtalen.
- **Ferdig når:** tjenesten starter mot en tom database og lager
  skjemaet selv, og en ny start endrer ingenting. Containeren står på
  begge nettene og når databasen. Sjekken legger ikke igjen containere,
  nett eller volumer, og har ikke rørt `postgres`. Flaten virker under
  `/web/` i Ravnkodr og på roten.

## Det som er nytt i Ravnkodr

Ravnkodr fikk fem regler for arbeid med agenter 8.12.2026 (etappe 13 i
`~/dev/ravnkodr/handover/HANDOVER.md`, og
`~/dev/ravnkodr/docs/erfaringsoverforing.md`). Kontakter er den første
hele runden med dem. Dette betyr noe for spesifikasjonen:

- **«Ferdig når» bør være en nummerert liste, med hvordan hvert punkt
  prøves.** Agenten Kontrollør prøver lista mot det som kjører, i
  nettleseren og med kommandoer, på en modell fra en annen leverandør
  enn den som skrev koden.
- **Verktøyet `sjekk` måler Docker før og etter**, og melder
  containere, nett og volumer som står igjen.
- **Når Kontakter er satt i drift**, spør verktøyet `bygg` Jørn i
  stripen før det bygger, og terminalen avviser `docker compose up`,
  `down`, `stop`, `restart`, `rm` og `kill`. Da har Kontrollør heller
  ingen nettleser.

Fire ting er levert som regler, men ikke prøvd. Se etter dem i denne
runden, og si til Jørn hva du så:

1. Skriver Arkitekt «Ferdig når» i planen?
2. Har sluttmeldingene kommandoene, svarene og bildene?
3. Sender Dirigent arbeidet til Kontrollør?
4. Legger Koder en prøve i `sjekk.sh` for det den retter?

## Slik følger du med

- **Samtalene** ligger i
  `~/dev/ravnkodr/data/samtaler/kontakter/tasks/<id>/ui_messages.json`.
  Les dem, men skriv ikke i dem.
- **Tilstanden:** `GET http://127.0.0.1:8500/api/tilstand`, med
  `Tailscale-User-Login` satt til en bruker fra `RAVNKODR_BRUKERE` i
  `~/dev/ravnkodr/.env`.
- **Bildene** agentene tar, ligger i
  `~/dev/ravnkodr/data/bevis/kontakter/`.
- **Ravnkodr og Cursor deler arbeidskopien `~/dev/kontakter`.** Endre
  og commit ingenting her mens en samtale går i Ravnkodr.
- **Et spørsmål fra en agent stopper alt** til noen svarer i Ravnkodr.
  Ingen kommando svarer utenfra.
- **Rør aldri** containeren `postgres`, `postgres-nett` eller
  `postgres-data`.

## Åpent for Jørn

- De andre verdiene i `.env`.
- Historikken til `kontakter` i Ravnkodr har tre samtaler fra
  8.12.2026. Den første er Jørns egen, om å starte Prosjektet. De to
  andre (kl. 14.40) hører til `postgres`, og kan slettes.
