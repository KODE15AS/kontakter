# kontakter

Kontakt database og struktur for registrering av admin av lokaler og tjenester i KODE15 as

## Lenker

| Hva | Tilgang | URL |
|---|---|---|
| GitHub-repo | 🔒 | https://github.com/KODE15AS/kontakter |
| Web-UI | 🔒 | Vises i Ravnkodr, til høyre for samtalen. Ikke eksponert ellers: containeren svarer på port 8000 på sitt eget Docker-nett. |

## Hva dette er

En Drengr: ett repo, én container (`kontakter`). Prosjektet er opprettet
i Ravnkodr 08.12.2026. Det ligger på raven i `~/dev/kontakter`.

## Kjøre og sjekke

```sh
docker compose up -d --build   # bygg og start containeren
bash sjekk.sh                  # sjekken: bygger og kjører prøvene
```

## Lokale filer og backup

`data/` og `.env` ligger utenfor Git. Samtalene fra Ravnkodr ligger hos
Ravnkodr, ikke her. Prosjektet har ingen backup av `data/` ennå.
