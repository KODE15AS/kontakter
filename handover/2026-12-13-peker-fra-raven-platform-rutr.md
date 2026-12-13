# Peker fra raven-platform til kontakter (13.12.2026): norm «rutr»

Jørn besluttet 13.12.2026 norm «rutr» (`raven-platform/README.md`): all
trafikk mellom drengene (Øst-Vest) går via `rutr-gateway` på
`http://<drengr>.rutr.kode15.app`, ikke på containernavn over
`drengr-nett`.

Det som berører kontakter:

- Tjeneste-API-et (`api/tjeneste/*`) nås i dag som `kontakter:8000` på
  `drengr-nett`. Det skal nås som `http://kontakter.rutr.kode15.app`.
  Gatewayen gir fortsatt 404 på `api/tjeneste/*` Nord-Sør.
- README og designspesifikasjon oppdateres når rutr-inngangen er bygget
  (`rutr-gateway/handover/HANDOVER.md`).
