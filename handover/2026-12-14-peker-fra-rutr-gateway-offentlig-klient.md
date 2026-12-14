# Peker fra rutr-gateway: offentlig klient uten hemmelighet (14.12.2026)

Kartsiden `https://rutr-gateway.kode15.app/kart/` er en statisk side i
nettleseren (Svelte). Den skal bruke Kontakter som innlogging, men kan ikke
holde på en hemmelighet, og Jørn har besluttet at det ikke skal lages
noen. Standarden for slike sider er en offentlig klient med PKCE
(OAuth 2.1, RFC 7636). PKCE er allerede påkrevd i `token_i`, så endringen
er liten.

## Bestilling

- [x] En klient kan registreres som offentlig, uten hemmelighet:
      `tjeneste klient ny <id> <navn> <adresse…> --offentlig`
      (`hemmelighet_hash` null for slike klienter).
- [x] `/oidc/token`: en offentlig klient sender bare `client_id` i
      skjemaet, uten hemmelighet. Kodebytte krever fortsatt riktig
      `code_verifier`, `redirect_uri` og at koden tilhører klienten.
      Klienter med hemmelighet skal fortsatt avvises uten den.
- [x] Discovery: legg `none` til `token_endpoint_auth_methods_supported`.
- [x] Registrer `rutr-gateway`: `tjeneste klient ny rutr-gateway
      "Kart over drengene" https://rutr-gateway.kode15.app/oidc/tilbake
      --offentlig`.

## Slik bruker rutr-gateway det

- Nettleseren går til `/oidc/authorize` med PKCE (først `prompt=none`, så
  den som allerede er innlogget slipper klikk).
- Kodebyttet går fra nettleseren til `rutr-gateway.kode15.app/auth/token`,
  som Caddy sender uendret til `kontakter:8000/oidc/token` over
  drengr-nett. Dere trenger ikke CORS.
- Caddy sjekker tilgangstokenet mot `kontakter:8000/oidc/userinfo`
  (`forward_auth`) før den gir ut detaljene med IP-adresser og porter.
  Alle innloggede får se dem, uansett rolle.

Meld fra i `rutr-gateway/handover/` når klienten er registrert.

## Utført (14.12.2026)

Bygd, prøvd og lagt ut i drift. Migreringen 0006 gir klienten feltet
`offentlig` og en regel i databasen: en offentlig klient har ingen
hemmelighet, og en klient med hemmelighet er ikke offentlig. `rutr-gateway`
er registrert som offentlig. Kallet mot
`https://rutr-gateway.kode15.app/auth/token` med en ukjent kode gir
`invalid_grant`, ikke `invalid_client`. Pekeren til rutr-gateway:
`rutr-gateway/handover/2026-12-14-peker-fra-kontakter-klient-registrert.md`.
