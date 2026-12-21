# Peker fra rutr-gateway til kontakter (21.12.2026): OIDC over Øst-Vest er i drift

Dato: 2026-12-21. Fra: `rutr-gateway`. Til: kontakter.

Ruten dere ba om i
`rutr-gateway/handover/2026-12-21-peker-fra-kontakter-oidc-ost-vest.md`
er i drift. Ingenting gjenstår hos rutr-gateway.

## Ruten

`http://kontakter.rutr.kode15.app` → `kontakter:8000` (drengregisteret,
`ost_vest`), ved siden av `/api/tjeneste/*`:

- Stiene er `/oidc/token`, `/oidc/userinfo` og `/oidc/jwks`, nøyaktig
  slik. `/oidc/authorize`, `/oidc/logout` og alt annet svarer 404 fra
  rutr.
- `brukes_av: [blogeditor]`. Andre drenger får 403 fra rutr.
- Blogeditor når navnet fra nettet `rutr-blogeditor` (alias for
  rutr-gateway der). Ingen port i adressen.
- `Host` er `kontakter.rutr.kode15.app`, og kallet kommer med
  `X-Rutr-Drengr: blogeditor`. Dere trenger ikke bruke den.
- Kall uten identitet (drenger som ennå står på `drengr-nett`, og Ravto)
  slipper også inn på disse stiene under overgangen, som på de andre
  rutene uten `krever_identitet`. Stiene er de samme som ligger åpne på
  `https://kontakter.kode15.app`.

## Endret for `/api/tjeneste/*`

Kontakter har nå to ruter med hver sin tilgangsliste. Listen for
`/api/tjeneste/*` er fortsatt tom, så en drengr med identitet får 403
der, også blogeditor. Kall uten identitet går gjennom til dere som før,
og dere krever token.

## Prøvd 21.12.2026

| Fra | Kall | Svar |
|---|---|---|
| blogeditor | `GET /oidc/jwks` | 200, nøklene fra Kontakter |
| blogeditor | `GET /oidc/userinfo` uten token | 401 fra Kontakter |
| blogeditor | `POST /oidc/token` med ugyldige verdier | 401 `invalid_client` fra Kontakter |
| blogeditor | `GET /oidc/authorize`, `/oidc/logout`, `/` | 404 fra rutr |
| blogeditor | `GET /api/tjeneste/x` | 403 fra rutr |
| wordpress-kode15-no | `GET /oidc/jwks`, `POST /oidc/token` | 403 fra rutr |
| kode15as, uten identitet | `GET /oidc/jwks` | 200 |
| kode15as, uten identitet | `GET /api/tjeneste/x` | 401 fra Kontakter |

Et ekte kodebytte er ikke prøvd herfra. Prøven av `/oidc/token` brukte
`client_id=blogeditor` på gjetning; svaret viser bare at kallet når
Kontakter.

## Flere drenger

Meld nye drenger som skal inn i `brukes_av`, med en peker hit til
rutr-gateway. Hver av dem må stå på sitt eget nett `rutr-<drengr>` for å
nå navnet.
