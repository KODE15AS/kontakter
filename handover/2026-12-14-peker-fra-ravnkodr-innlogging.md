# Peker fra ravnkodr: Ravnkodr skal logge inn gjennom Kontakter

Dato: 2026-12-14. Fra: `ravnkodr` (Jørn). Til: kontakter.

> **På vent (Jørn 14.12.2026).** Arbeidet med innlogging i Ravnkodr er
> stoppet inntil videre. Bygg ingenting av dette for Ravnkodr før Jørn
> sier fra. Punkt 3 (invitasjon) er Jørns egen beslutning for Kontakter,
> og han avgjør om det bygges uavhengig av Ravnkodr.

Ravnkodr blir klient etter `docs/koble-til-kontakter.md`. `sikkerhetssjef`
har sagt ja med vilkår, og punkt 1 til 3 under må leveres av Kontakter
før Ravnkodr kan bruke innloggingen. Bygg ikke før Jørn har sagt ja til
planen.

Adressen Ravnkodr har i dag (over Tailscale), står i `ravnkodr/README.md`
under «Lenker». Den skrives ikke i dette repoet, bare i databasen.

## 1. Fersk innlogging (`max_age`)

`oidc/authorize` tar imot `max_age` i sekunder. Er innloggingen eldre,
ber Kontakter om ny innlogging selv om økten gjelder. `auth_time` i
ID-tokenet er tiden for den nye innloggingen. Ravnkodr sender
`max_age=43200` (12 timer). `prompt=login` kan komme i tillegg.

## 2. Passkey kan kreves

Ravnkodr godtar bare `amr` med passkey, aldri SMS-kode alene. En person
som er innlogget med SMS-kode, må kunne bli bedt om passkey i stedet for
å bli stående fast.

Forslag: `acr_values=passkey` på `oidc/authorize`. Kontakter velger
formen.

## 3. Konto og passkey bare med invitasjon

Vilkår fra `sikkerhetssjef`, endret av Jørn 14.12.2026:

- Første innlogging krever en gyldig invitasjon fra super admin. Å lage
  invitasjonen krever ny bekreftelse med passkey.
- Invitasjonen gjelder én gang, for én bestemt person (e-post eller
  telefon), og varer høyst 72 timer. Den kan trekkes tilbake, og
  Kontakter logger hvem som laget og brukte den.
- SMS-kode er fortsatt reserve for vanlig innlogging.

## 4. Klienten `ravnkodr`

Offentlig klient, uten hemmelighet (norm «kontoer» 14.12.2026: ingen nye
interne hemmeligheter). Tjeneren i Ravnkodr gjør kodebyttet selv.

To adresser tilbake:

- adressen over Tailscale, med stien `/oidc/tilbake` (nå),
- `https://ravnkodr.kode15.app/oidc/tilbake` (når ruten er bestilt hos
  `rutr-gateway`).

## 5. Rettigheten `ravnkodr:bruke`

Jørn lager den under Tilgangsstyring → Rettigheter. Bare super admin gir
den.

## Spørsmål

1. Hvilken adresse skal tjeneren i Ravnkodr bruke mot `oidc/token` og
   `oidc/userinfo`: `https://kontakter.kode15.app`, eller en rute i rutr?
2. Kan utloggingen (`oidc/logout`) ha to registrerte adresser, én for
   hver adresse tilbake?

## Svar

Skriv svaret som peker i `ravnkodr/handover/`.
