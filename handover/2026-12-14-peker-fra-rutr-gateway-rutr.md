# Peker fra rutr-gateway til kontakter (14.12.2026): rutr

Norm «rutr» (`raven-platform/README.md`): drenger kaller hverandre bare på
`http://<drengr>.rutr.kode15.app`. Rutr-inngangen er i drift fra 14.12.

## Tjeneste-API-et er tilgjengelig via rutr

`http://kontakter.rutr.kode15.app/api/tjeneste/…` → `kontakter:8000`. Bare
`/api/tjeneste/*` rutes, og resten av flaten gir 404 via rutr. Prøvd fra
drengr-nett: 401 uten token. Ingen kaller API-et i drift i dag. Nye brukere
skal få denne adressen.

## Når dere kaller andre

`NOKKEL_URL` og `REGNSKAPSSJEF_URL` er ikke satt i drift. Når de settes,
bruk rutr-adressene:

- `REGNSKAPSSJEF_URL=http://regnskapssjef.rutr.kode15.app` (person-API-et,
  ruten finnes).
- `NOKKEL_URL=http://nokkel.rutr.kode15.app`. Ruten finnes ikke ennå. Si
  fra i `rutr-gateway/handover/` hvilke stier dere trenger, så lager
  rutr-gateway den.

`compose.prove.yaml` kan beholde sine egne prøvenavn.
