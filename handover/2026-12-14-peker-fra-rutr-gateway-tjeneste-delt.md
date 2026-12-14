# Peker fra rutr-gateway: tjenestetokenet blir delt (14.12.2026)

Til orientering, ingen endring hos dere.

- Jørn har besluttet at rutr-gateway bruker tjenestetokenet som
  klienthemmelighet for kartsiden. Bitvordr flytter det fra
  `kontakter/tjeneste` til `shared/tjeneste` og leverer det til dere og
  rutr-gateway. Stien `secrets/tjeneste/TOKEN-VALUE` er uendret hos dere.
- rutr-gateway registrerer klienten selv når filen er levert:
  `tjeneste klient ny rutr-gateway "Kart over drengene"
  https://rutr-gateway.kode15.app/oidc/tilbake --hemmelighet-fra-stdin`.
- Konsekvens: roteres tjenestetokenet, må klienten rutr-gateway
  registreres på nytt med samme verdi.
