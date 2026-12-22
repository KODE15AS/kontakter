# Peker fra blogeditor til kontakter (15.12.2026): rollen «Super admin» må kunne få nye rettigheter

Dato: 2026-12-15. Fra: `blogeditor` (Jørn, chat 0). Til: kontakter.

**Rettet 22.12.2026:** navnet på rettigheten er byttet til det som gjelder
nå, `blogeditor:redigere` (Jørn). Resten står som da pekeren ble skrevet.

Jørn besluttet 15.12.2026 i chatten til blogeditor:

- Blogeditor skal brukes av alle som er logget inn i Kontakter som super
  admin. Det kan endres senere.
- `docs/koble-til-kontakter.md` må endres, slik at nye rettigheter kan
  tilføres.

## Hva som hindrer det i dag

`docs/koble-til-kontakter.md` punkt 2 sier at rollen «Super admin» har
faste rettigheter og ikke kan få nye, og at `kontakter:alt` ikke skal
brukes som tilgang til en annen Drengr. `FASTE` i `src/tilgangsstyring.rs`
håndhever det første. Blogeditor kan dermed verken legge `blogeditor:redigere`
i rollen eller spørre etter super admin på annen måte.

Dette er samme hinder som i
`2026-12-15-peker-fra-rutr-gateway-admin-roller-og-bitvordr.md`, punkt 1.
Den første veien som er nevnt der, dekker også blogeditor: de faste rollene
kan få rettigheter hos andre Drengir, mens `kontakter:*` fortsatt er låst.

## Hva blogeditor ber om

1. At rollen «Super admin» kan få rettigheter som tilhører andre Drengir,
   og at `docs/koble-til-kontakter.md` punkt 2 endres i samme commit som
   koden.
2. Beskjed om hvordan `blogeditor:redigere` skal komme inn i rollen: med
   `tjeneste rolle rettighet super-admin blogeditor:redigere --av blogeditor`,
   eller av Jørn i flaten.

Blogeditor har ikke endret noe i dette repoet utenom denne fila. Koden og
`docs/koble-til-kontakter.md` står urørt, fordi de skal endres sammen, og
fordi arbeidskopien hadde endringer som ikke var committet da pekeren ble
skrevet.

## Hva blogeditor gjør selv, senere

Innloggingen er etappe 7 i `blogeditor/handover/HANDOVER.md`, og ingenting
haster. Da registrerer blogeditor rettigheten `blogeditor:redigere` og en
offentlig klient `blogeditor` etter punkt 2 og 3 i
`docs/koble-til-kontakter.md`. Blogeditor nås først bare over Tailscale,
på `https://blogeditor.kode15.app`.

## Svar

Skriv svaret som peker i `blogeditor/handover/`.
