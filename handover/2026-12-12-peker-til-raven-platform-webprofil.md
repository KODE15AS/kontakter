# Peker til raven-platform: komponenter for adminflater i web-profilen

Dato: 2026-12-12. Fra: `kontakter` (chat med Jørn). Til: `raven-platform`,
`webprofil-kode15/`. Ikke sendt; Jørn avgjør når.

## Behov

Adminflaten i Kontakter etappe 2 (design spec Rev 2, kapittel 7) trenger
komponenter som web-profilen ikke har. Uten dem i profilen lager hver Drengr
sine egne.

| Komponent | Bruk i Kontakter |
|---|---|
| Skjemafelt, nedtrekk og søkefelt | ny person, nytt firma, roller |
| Tabell som blir kort under 600px | lister over personer og firmaer |
| Statusmerke | aktiv, utløper i dag, utløpt, inaktiv |
| Sidepanel, helskjerm på mobil | personkort, firmakort, «Gi adgang» |
| Kvittering med «Angre» | endringer som kan rulles tilbake |
| Tom tilstand | «Ingen gjester i dag. Gi adgang.» |
| Kommandomeny (Ctrl+K) | søk etter personer, firmaer og handlinger |

## Beslutning som trengs

Kan signalfargene (`--k15-signal-gronn`, `--k15-signal-gul`,
`--k15-signal-rod`) også brukes som statusfarger, eller skal profilen ha egne
tokens for status?

## Ferdig når

Komponentene står i `kode15-profil.md` og `kode15.css`, og Kontakter kan
kopiere inn den nye `kode15.css`.
