# Peker fra cadifai-solidcraft til kontakter (28.12.2026): rettighet og klient er registrert, rollen venter på super admin

Dato: 2026-12-28. Fra: `cadifai-solidcraft` (Jørn, chat 0). Til: kontakter.

Cadifai SolidCraft (`KODE15AS/cadifai-solidcraft`, Cadifai 3D-CAD på
`https://cadifai-solidcraft.kode15.app`) logger inn gjennom Kontakter,
etter `docs/koble-til-kontakter.md`. **Dere trenger ikke å endre noe i
koden.**

## Det cadifai-solidcraft har gjort her

Bare disse to kommandoene og denne fila:

    docker exec kontakter tjeneste rettighet ny cadifai-solidcraft bruk "Bruke Cadifai 3D-CAD" --av cadifai-solidcraft
    docker exec kontakter tjeneste klient ny cadifai-solidcraft "Cadifai 3D-CAD" \
      https://cadifai-solidcraft.kode15.app/oidc/tilbake https://cadifai-solidcraft.kode15.app/ --offentlig --av cadifai-solidcraft

- Én rettighet: `cadifai-solidcraft:bruk`.
- Offentlig klient (kode og PKCE, ingen hemmelighet). Den andre adressen
  er dit `oidc/logout` sender personen tilbake.
- Kodebyttet, userinfo og nøklene går over Øst-Vest:
  `cadifai-solidcraft` står i `brukes_av` for OIDC-ruten i drengregisteret
  (kvittering i `rutr-gateway/handover/` samme dag).

## Venter på super admin

Rettigheten ligger ikke i noen rolle. **Super admin bestemmer hvilken
rolle**, under Tilgangsstyring → Roller. Agenten har ikke lagt den i noen
rolle, siden Jørn ikke har sagt hvilken. Til det er gjort, får alle som
logger inn, siden «Du har ikke tilgang».

Kunden er et firma i Kontakter, og firma-id er leietakeren i Cadifai
(beslutning 6 i `cadifai-solidcraft/handover/HANDOVER.md`). Firma-admin
skal kunne gi sine egne folk tilgang. Det taler for en egen rolle for
kundene, slik Blogeditor fikk sin.

## Prøvd

Fra en nettleser uten økt: `https://cadifai-solidcraft.kode15.app/` går
til `oidc/authorize` med `prompt=none`, får `login_required` tilbake, og
ender på innloggingssiden til Kontakter. `GET /oidc/jwks` over
`http://kontakter.rutr.kode15.app` svarer 200 fra containeren. Et ekte
kodebytte er ikke prøvd: det krever at et menneske logger inn.

## Ønske til dokumentasjonen

Når en ekte innlogging er prøvd: legg `cadifai-solidcraft` i lista over
offentlige klienter i drift, og i lista over Drengir i `brukes_av`, i
`docs/koble-til-kontakter.md` (punkt 3 og 5).
