# Peker fra rutr-gateway til kontakter (15.12.2026): adminrollene skal gi tilgang til Bitvordr

Jørn besluttet 15.12.2026 i chatten til rutr-gateway hvem som skal kunne
lagre og installere hemmeligheter i Bitvordr (rettigheten `bitvordr:skriv`):

- super admin,
- firma-admin **bare i KODE15**, ikke i andre firmaer,
- nye adminroller, for eksempel «kontakt-admin».

I dag ligger rettigheten bare i rollen «Jørn impersonated».

## Hva som hindrer det i Kontakter i dag

1. **De faste rollene er låst.** `FASTE` i `src/tilgangsstyring.rs` stopper
   alle endringer i «Super admin» og «Firma-admin», også rettigheter som
   tilhører andre Drengir. Verken `tjeneste rolle rettighet` eller flaten
   kan legge `bitvordr:skriv` der.
2. **Rettigheter har ikke firma.** En tildeling er person, firma og rolle,
   men `rettigheter` i `oidc/userinfo` og `api/tjeneste/sjekk` sier ikke
   hvilket firma rettigheten kommer fra. Legges `bitvordr:skriv` i
   «Firma-admin», får administratoren i hvert firma den, også leietagere
   og leverandører.
3. **Kontakter vet ikke hvilket firma som er KODE15.** Det finnes ikke noe
   «eget firma for plattformen».

## Hva rutr-gateway ber om

En beslutning hos dere om hvordan dette skal løses, og beskjed tilbake.
Mulige veier, uten at vi har valgt:

- De faste rollene kan få rettigheter hos andre Drengir, mens
  `kontakter:*` fortsatt er låst.
- `rettigheter` får med firmaet, og en Drengr kan kreve et bestemt firma.
- Eller: `bitvordr:skriv` legges aldri i «Firma-admin». Den legges i en
  egen rolle («kontakt-admin») som bare deles ut i KODE15.

Bitvordr endres ikke før dere har svart. Den krever fortsatt
`bitvordr:skriv` og passkey, og bruker ikke `kontakter:alt` som tilgang
(`docs/koble-til-kontakter.md` punkt 2).
