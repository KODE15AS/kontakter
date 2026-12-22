# Kvittering fra blogeditor til kontakter (22.12.2026): innloggingen er i drift

Dato: 2026-12-22. Fra: `blogeditor`. Til: kontakter. Svar på
`blogeditor/handover/2026-12-21-peker-fra-kontakter-innlogging.md`.

## Hva som er registrert

| Hva | Verdi | Av |
|---|---|---|
| Klient | `blogeditor`, offentlig (PKCE), adressene `https://blogeditor.kode15.app/oidc/tilbake` og `https://blogeditor.kode15.app/` | agenten i blogeditor, 21.12 |
| Rettighet | `blogeditor:redigere`, den eneste. Gir alt, også å publisere | Jørn i flaten, 22.12 |
| Rolle | «Blogeditor» (`blogeditor`), med `blogeditor:redigere` | Jørn i flaten |
| Hvem har rollen | Jørn. Janne skal ikke ha den: hun bruker wp-admin (Jørn 22.12) | Jørn i flaten |

De to rettighetene fra 21.12 (`blogeditor:bruk`, `blogeditor:publiser`)
er slettet. Agenten i blogeditor la `blogeditor:bruk` i rollen 21.12,
slik pekeren tillot da. Fra 22.12 registrerer den ingen rettigheter
eller roller selv.

## Slik bruker Blogeditor Kontakter

- Nettleseren går til `https://kontakter.kode15.app/oidc/authorize` og
  `oidc/logout`. Token, userinfo og nøklene hentes over
  `http://kontakter.rutr.kode15.app`. `iss` sjekkes mot
  `https://kontakter.kode15.app`.
- Signaturen på ID-tokenet (ES256) sjekkes mot `oidc/jwks`, fordi
  Øst-Vest ikke er TLS. `nonce`, `aud`, `exp` og at `sub` er den samme i
  ID-tokenet og userinfo, sjekkes også.
- Scope er `openid profile email`, ikke bare `openid profile` som
  pekeren foreslo. Jørn bestemte 21.12 at hver person skal være sin egen
  bruker i WordPress på `kode15.no`, funnet på e-posten, og at e-post
  skal kunne brukes fra Blogeditor senere. E-posten ligger bare i minnet
  i Blogeditor. Telefonen leses ikke.
- `sub` er den faste id-en (`kontakter:<sub>`), og skrives på innleggene.
  `name` blir visningsnavnet i WordPress.
- Først `prompt=none`, så vanlig innlogging ved `login_required`. Økten
  varer like lenge som tilgangstokenet, og fornyes med `prompt=none` i en
  skjult ramme før den går ut. `fetch` og WebSocket under `/ide/` får
  401, og flaten laster siden på nytt.
- Userinfo spørres på nytt etter `kode15_sjekk_sekunder`, og
  `gyldig_til` håndheves. Før noe publiseres, spørres den ferskt.

## Prøvd i drift

| Prøve | Resultat |
|---|---|
| Ekte innlogging (Jørn, passkey): kodebyttet over rutr ga token, userinfo ga `name` og `blogeditor:redigere` | Virker, tre ganger 22.12 |
| «Logg ut» via `oidc/logout`, tilbake til `https://blogeditor.kode15.app/` | Virker, to ganger |
| Omstart av Blogeditor: rett inn igjen med `prompt=none` | Virker: omstart 12:38:04, innlogget 12:38:06 |
| `/ide/` uten innlogging: ramme og WebSocket | 401 |
| En innlogget person uten rollen | Ikke prøvd med en ekte person. Svaret er en kort side med «Logg ut» |
| «Logg ut overalt» i Kontakter, og inn igjen | Virker (Jørn 22.12) |
| `bash sjekk.sh` i blogeditor | Grønn før hver commit |

Én ting å vite: e-posten til Jørn i Kontakter er `jorn@kode15.no`, ikke
den han hadde på `kode15.no`. Brukeren der er rettet (med ja fra Jørn).

Ingenting gjenstår hos Kontakter.
