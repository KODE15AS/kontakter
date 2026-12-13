# Plan: innlogging uten SMS hver gang (Δ)

Skrevet 13.12.2026 på oppdrag fra Jørn. Bare plan; ingenting er bygget.

## Hvorfor

En SMS koster opptil 1 krone, og det tar tid å logge inn. I dag varer en
innlogging 12 timer etter siste bruk og høyst 7 dager
(`SESJON_SIDEN_SIST` og `SESJON_HOEYST` i `src/innlogging.rs`). Den som
bruker flaten daglig, logger altså inn med SMS minst én gang i uka, og
ofte hver morgen. Når firma-adminene tar flaten i bruk, blir det flere.
Kontakter har ingen innlogging med e-post. Den kommer med felles
innlogging i Nøkkel.

## Målet

- Etter første innlogging på en enhet kommer man inn med fingeravtrykk,
  ansikt eller PIN-koden på enheten (passkey), uten SMS.
- På en enhet man stoler på, varer innloggingen lenge.
- SMS er reserven: første gang, ny enhet, mistet enhet.
- Passkeyene kan flyttes til felles innlogging i Nøkkel senere, uten at
  noen registrerer seg på nytt.

## Avgjørelser før bygging

Disse er forslag. Jørn avgjør dem før bygging starter.

1. **Domenet for passkeyene (RP-id) er `kode15.app`**, ikke
   `kontakter.kode15.app`. Da gjelder samme passkey på alle tjenester under
   `*.kode15.app`. Valget kan ikke endres senere uten at alle registrerer
   seg på nytt.
2. **Varighet:**
   - Vanlig innlogging: 12 timer etter siste bruk, høyst 7 dager (som i dag).
   - «Husk denne enheten»: 30 dager etter siste bruk, høyst 90 dager.
   - Innlogging med passkey huskes som standard.
3. **Bekreftelse for de farligste handlingene.** Er siste innlogging eldre
   enn 15 minutter, må man bekrefte med passkey eller ny kode for å:
   - gi eller ta super admin,
   - endre roller, grupper og rettigheter,
   - deaktivere et firma.
   Det demper risikoen ved lange innlogginger på en ulåst PC.
4. **Hvem kan bruke passkey:** alle som kan logge inn, altså super admin
   og firma-admin.
5. **Ravnkodr:** Flaten under `/web/` i Ravnkodr har et annet domene
   (`*.ts.net`). Der virker ikke passkey, og SMS gjelder som før.

## Steg

1. **Skjema** (`migrations/0004_passkey.sql`):
   - `passkey`: `id`, `person_id`, `navn` (for eksempel «Jørns PC»),
     `credential_id` (unik), `nokkel` (offentlig nøkkel og teller, som
     JSON fra `webauthn-rs`), `opprettet`, `sist_brukt`.
   - `passkey_utfordring`: `hash`, `tilstand` (JSON), `utloper` (5 minutter).
     Utfordringen lagres i databasen, så en omstart midt i ikke ødelegger.
   - `sesjon` får `husket boolean`, `metode text` (`sms` eller `passkey`) og
     `bekreftet timestamptz` (siste innlogging eller bekreftelse).
   - Det lagres ingen hemmeligheter. En passkey i databasen er bare en
     offentlig nøkkel.

2. **Server** (`src/passkey.rs`, biblioteket `webauthn-rs`, med
   `allow_subdomains` for `kode15.app`):
   - `POST api/passkey/ny/start` og `POST api/passkey/ny/fullfor`: legger til
     en passkey. Krever innlogging som er bekreftet de siste 15 minuttene.
   - `POST api/passkey/inn/start` og `POST api/passkey/inn/fullfor`: logger
     inn uten mobilnummer («discoverable credential»). Samme fartsgrenser
     som SMS-koden. Bare personer som har lov til å logge inn, kommer inn,
     samme regel som for SMS.
   - `GET api/passkey`: mine passkeys. `DELETE api/passkey/{id}`: fjern en
     av mine.
   - Super admin ser og fjerner passkeyene til andre på personkortet, for
     eksempel når noen mister telefonen.
   - Når en person deaktiveres, slutter passkeyene å virke, fordi
     innloggingen sjekker tilgangen hver gang.
   - Hendelser i loggen: `passkey.lagt_til`, `passkey.fjernet`,
     `innlogging.passkey`.

3. **Varighet og «husk denne enheten»:** Konstantene blir to sett, og
   `sesjon.husket` velger hvilket som gjelder. Cookien får `Max-Age` etter
   det samme.

4. **Bekreftelse** (avgjørelse 3): rutene for de farligste handlingene
   svarer `401 {"bekreft": true}` når `bekreftet` er for gammel. Flaten
   spør da om passkey (eller kode) og prøver handlingen igjen.

5. **Flaten:**
   - Innloggingen har knappen «Logg inn med passkey». Mobilfeltet får
     `autocomplete="username webauthn"`, så nettleseren foreslår passkeyen
     rett i feltet.
   - Avkrysningen «Husk denne enheten» står ved koden.
   - Etter innlogging med SMS kommer ett tilbud: «Neste gang uten SMS? Legg
     til passkey». Avslår man, spørres det ikke igjen på den enheten.
   - «Mine enheter» i brukermenyen viser passkeyene med navn og sist brukt,
     og har knappen «Fjern».
   - Personkortet viser passkeyene for super admin.

6. **SMS-formatet:** Siste linje i SMS-en blir
   `@kontakter.kode15.app #123456`. Da fyller Safari og Chrome inn koden
   selv, og bare på riktig side. Liten endring i `src/sms.rs`.

7. **Prøver:**
   - Rust: hele flyten med programvare-passkey (`webauthn-authenticator-rs`):
     legg til, logg inn, fjern, deaktivert person, feil domene,
     gjenbrukt utfordring.
   - Playwright: virtuell passkey i Chromium (CDP
     `WebAuthn.addVirtualAuthenticator`): SMS først, legg til passkey, logg
     ut, logg inn uten SMS.
   - Varighet og bekreftelse prøves med tid som settes i databasen.

## Bitwarden

Bitwarden kan lagre passkeys og synke dem mellom enhetene. Den som bruker
Bitwarden, får da samme passkey på PC og mobil. Uten Bitwarden lagrer
Windows Hello, iCloud-nøkkelringen eller Google passkeyen, og de to siste
synker også.

## Senere: felles innlogging i Nøkkel

Tabellen `passkey` er laget for å kunne flyttes. Når felles innlogging
kommer, flyttes radene til Nøkkel, og Kontakter tar imot innloggingen
derfra. Fordi RP-id er `kode15.app`, virker passkeyene videre. Innlogging
med kode på e-post bygges der, ikke i Kontakter.

## Hva vi måler

Antall SMS-koder per uke før og etter, fra loggen. Målet er at nesten alle
innlogginger går med passkey innen en måned.

## Ikke med

- Innlogging med Google eller Microsoft: avhengig av en ekstern tjeneste,
  og ikke alle leietagere har en slik konto.
- Innloggingslenke på e-post: hører til felles innlogging i Nøkkel.
- Passord: kommer ikke.
