// Statusmerker i signalfargene fra profilen: grønn, gul (oker), rød (leire)
// og grå. Til komponentene fra raven-platform/webprofil-kode15 er på plass.

import { er_utlopt } from './tid'

export type Signal = 'gronn' | 'gul' | 'rod' | 'gra'

export type Merke = { signal: Signal; tekst: string }

/** Under så lang tid igjen er en rolle «utløper snart». */
const SNART_MS = 24 * 3600 * 1000

/** Statusen til en tildeling (en rolle i et firma). */
export function tildeling_merke(gyldig_til: string | null, na: Date = new Date()): Merke {
  if (gyldig_til === null) return { signal: 'gronn', tekst: 'Aktiv' }
  if (er_utlopt(gyldig_til, na)) return { signal: 'gra', tekst: 'Utløpt' }
  const igjen = new Date(gyldig_til).getTime() - na.getTime()
  if (igjen < SNART_MS) return { signal: 'gul', tekst: 'Utløper snart' }
  return { signal: 'gronn', tekst: 'Aktiv' }
}

/** Statusen til en person i lista. */
export function person_merke(p: { aktiv: boolean; roller: string[]; utloper_i_dag: string | null }): Merke {
  if (!p.aktiv) return { signal: 'gra', tekst: 'Deaktivert' }
  if (p.utloper_i_dag) return { signal: 'gul', tekst: 'Utløper i dag' }
  if (p.roller.length === 0) return { signal: 'gra', tekst: 'Ingen rolle' }
  return { signal: 'gronn', tekst: 'Aktiv' }
}

/** Statusen til en invitasjon. */
export function invitasjon_merke(status: string): Merke {
  if (status === 'sendt') return { signal: 'gronn', tekst: 'Sendt' }
  return { signal: 'rod', tekst: 'Feilet' }
}
