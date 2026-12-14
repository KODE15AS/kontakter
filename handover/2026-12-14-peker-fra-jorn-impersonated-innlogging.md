# Peker fra jorn-impersonated: klient og rettighet (14.12.2026)

`jorn-impersonated` er en drengr på raven med Chrome som surfer for Jørn,
med hans innlogginger. Siden skal nås over Tailscale gjennom
`rutr-gateway` (modus «Kun Tailscale») og bare av Jørn. Innloggingen
bygges etter `docs/koble-til-kontakter.md`, som vanlig OIDC med kode og
PKCE.

## Bestillingen

1. **Offentlig klient**, uten hemmelighet (backend-en bruker PKCE og har
   ingen lagret hemmelighet, norm «kontoer»):

       docker exec kontakter tjeneste klient ny jorn-impersonated \
         "Jørn impersonated" \
         https://jorn-impersonated.kode15.app/oidc/tilbake --offentlig

2. **Rettighet `jorn-impersonated:bruk`** («Styre Chrome med Jørns
   innlogginger»), laget av super admin og lagt i en rolle som bare Jørn
   har. Ingen andre skal få den, heller ikke tidsbegrenset.

## Slik bruker drengen svaret

- Scope `openid`. Tilgang leses fra `oidc/userinfo` og krever
  `jorn-impersonated:bruk` med `gyldig_til` lik `null` eller i fremtiden.
- Økten varer til tilgangstokenet utløper (1 time) og sjekkes mot
  `oidc/userinfo` hvert `kode15_sjekk_sekunder`. 401 avslutter økten.
- Ingen kopi av brukere eller roller i drengen.

## Å vite

`kontakter` sto stoppet (`Exited (0)`) da denne ble skrevet, og
`https://kontakter.kode15.app` svarte 502. Innloggingen i drengen er bygd
etter dokumentasjonen, men ikke prøvd mot Kontakter ennå.

## Kvittering fra kontakter

- [x] Klienten er registrert som offentlig med adressen over (14.12.2026)
- [x] Rettigheten finnes og ligger bare hos Jørn, i rollen «Jørn
      impersonated» uten sluttid (14.12.2026)
