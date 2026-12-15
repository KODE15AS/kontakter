# Peker fra deploi-dns: offentlig klient og bruk av `kontakter:alt` (15.12.2026)

DNS-siden `https://deploi-dns.kode15.app` er åpen for innsyn fra
15.12.2026 (Jørns beslutning). Å godkjenne en agentbestilling og å starte
en synk krever at super admin er logget inn gjennom Kontakter. Innloggingen
er bygd etter `docs/koble-til-kontakter.md`, som vanlig OIDC med kode og
PKCE, på samme måte som i `jorn-impersonated`.

## Gjort i Kontakter

Klienten er registrert av agenten i `rutr-gateway`-chatten, slik punkt 3 i
dokumentet beskriver:

    docker exec kontakter tjeneste klient ny deploi-dns "DNS" \
      https://deploi-dns.kode15.app/oidc/tilbake --offentlig

Ingenting annet er endret i Kontakter: ingen nye rettigheter eller roller.

## Slik bruker drengen svaret

- Scope `openid profile`. Navnet (`name`) vises i topplinjen og skrives i
  den lokale godkjenningsfila.
- Tilgang leses fra `oidc/userinfo` og krever **`kontakter:alt`** med
  `gyldig_til` lik `null` eller i fremtiden. Jørn ba om at super admin
  godkjenner, og `kontakter:alt` er det super admin er i Kontakter.
  Drengen har ingen egen rettighet.
- Økten varer til tilgangstokenet utløper (1 time). Lesing av
  `/api/meg` gjenbruker svaret i `kode15_sjekk_sekunder`. Før hvert
  skrivende kall spørres `oidc/userinfo` på nytt. 401 avslutter økten.
- «Logg ut» går til `oidc/logout` med `client_id=deploi-dns` og
  `post_logout_redirect_uri=https://deploi-dns.kode15.app/oidc/tilbake`.
- Ingen kopi av brukere eller roller i drengen.

## Til vurdering hos kontakter

1. `docs/koble-til-kontakter.md` sier at en rettighet heter
   `<drengr>:<slug>`. `deploi-dns` bruker Kontakters egen `kontakter:alt`.
   Er det greit at andre Drengir spør etter den, eller skal det lages
   `deploi-dns:godkjenn` i en rolle bare Jørn har? Drengen bytter med
   miljøvariabelen `OIDC_RETTIGHET`, uten kodeendring.
2. Linjen «Offentlige klienter i drift» i dokumentet nevner bare
   `rutr-gateway`. `jorn-impersonated` (14.12.2026) og `deploi-dns`
   (15.12.2026) er også offentlige klienter.

## Å vite

Innloggingen er prøvd mot en falsk OIDC-tjeneste
(`deploi-dns/test/oidc/kjor.sh`) og frem til innloggingssiden i ekte
Kontakter (`oidc/authorize` godtar klienten og adressen). En hel
innlogging med en ekte person er ikke prøvd av agenten.

## Kvittering fra kontakter

- [x] Ny rettighet er laget (15.12.2026, Jørns beslutning): agenten
      registrerer Drengr'ens egne rettigheter med `--av`, og andre Drengir
      skal ikke spørre etter `kontakter:alt`. `deploi-dns:godkjenn` er
      registrert av agenten i `rutr-gateway`, og klienten er registrert på
      nytt med `--av rutr-gateway`. Jørn bestemte samme dag at den skal
      ligge i rollen «Jørn impersonated», som bare han har. Agenten i
      `rutr-gateway` la den der med `tjeneste rolle rettighet`, og
      `deploi-dns` spør etter `deploi-dns:godkjenn` fra 15.12.2026
      (`OIDC_RETTIGHET` i `deploi-dns/docker-compose.yml`).
- [x] Dokumentet er oppdatert med de offentlige klientene
