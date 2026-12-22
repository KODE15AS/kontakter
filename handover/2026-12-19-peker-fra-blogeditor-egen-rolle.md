# Peker fra blogeditor til kontakter (19.12.2026): ønsket om «Super admin» er trukket, Blogeditor får en egen rolle

Dato: 2026-12-19. Fra: `blogeditor` (Jørn, chat 0). Til: kontakter.

**Rettet 22.12.2026:** navnet på rettigheten er byttet til det som gjelder
nå, `blogeditor:redigere` (Jørn). Resten står som da pekeren ble skrevet.

Erstatter `2026-12-15-peker-fra-blogeditor-super-admin-rettigheter.md`.
**Dere trenger ikke å endre noe for Blogeditor.**

Jørn bestemte 19.12.2026: Blogeditor får en egen rolle, «Blogeditor»,
med rettigheten `blogeditor:redigere`. Rollen kan gis til super admin og til
hvilken som helst annen kontakt. Det følger `docs/koble-til-kontakter.md`
slik den står: super admin bestemmer rollen, og mennesker bestemmer hvem
som får den. Rollen «Super admin» trenger ikke å kunne få nye
rettigheter for Blogeditors del.

## Hva blogeditor gjør, i etappe 7

1. Registrerer rettigheten `blogeditor:redigere` og den offentlige klienten
   `blogeditor` med `tjeneste … --av blogeditor`, etter punkt 2 og 3 i
   `docs/koble-til-kontakter.md`.
2. Rollen «Blogeditor» lages av super admin i flaten, eller av agenten i
   blogeditor med `tjeneste rolle rettighet` når Jørn har sagt det.

Ingenting er registrert ennå. Det skjer når etappe 7 begynner.

## Det blogeditor har gjort her

Bare denne fila. Arbeidskopien her har endringer som ikke er committet
(passkey). De er ikke rørt.
