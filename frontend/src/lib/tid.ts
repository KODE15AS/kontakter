// Tid vises alltid i norsk tid, uavhengig av tidssonen i nettleseren.

export function vis_tid(iso: string): string {
  return new Date(iso).toLocaleString('nb-NO', {
    timeZone: 'Europe/Oslo',
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  })
}

const OSLO = new Intl.DateTimeFormat('en-GB', {
  timeZone: 'Europe/Oslo',
  day: 'numeric',
  month: 'numeric',
  hour: 'numeric',
  minute: 'numeric',
  hourCycle: 'h23',
})

function deler(iso: string): Record<string, string> {
  const ut: Record<string, string> = {}
  for (const d of OSLO.formatToParts(new Date(iso))) ut[d.type] = d.value.padStart(2, '0')
  return ut
}

/** «14.12. kl. 16.00» i norsk tid. */
export function dato_kl(iso: string): string {
  const d = deler(iso)
  return `${d.day}.${d.month}. kl. ${d.hour}.${d.minute}`
}

/** «16.00» i norsk tid. */
export function kl(iso: string): string {
  const d = deler(iso)
  return `${d.hour}.${d.minute}`
}

/** Tiden som er igjen på en adgang, i klartekst. */
export function tid_igjen(gyldig_til: string | null, na: Date = new Date()): string {
  if (gyldig_til === null) return 'uten sluttid'
  const ms = new Date(gyldig_til).getTime() - na.getTime()
  if (ms <= 0) return 'utløpt'
  const minutter = Math.max(1, Math.floor(ms / 60000))
  if (minutter < 60) return minutter === 1 ? 'utløper om 1 minutt' : `utløper om ${minutter} minutter`
  return `utløper ${dato_kl(gyldig_til)}`
}

/** Er sluttiden ute? `null` (uten sluttid) er aldri utløpt. */
export function er_utlopt(gyldig_til: string | null, na: Date = new Date()): boolean {
  return gyldig_til !== null && new Date(gyldig_til).getTime() <= na.getTime()
}

export type Hurtigvalg = { valg: string; tekst: string }

export const HURTIGVALG: Hurtigvalg[] = [
  { valg: '1t', tekst: '1 time' },
  { valg: '4t', tekst: '4 timer' },
  { valg: 'dag', tekst: 'Ut dagen' },
  { valg: 'uke', tekst: '1 uke' },
  { valg: 'mnd', tekst: '1 måned' },
  { valg: 'uten', tekst: 'Uten sluttid' },
]

/** Hurtigvalgene en person kan få: gjest og leverandør kan ikke få «uten sluttid». */
export function valg_for(roller: string[]): Hurtigvalg[] {
  const krever = roller.includes('gjest') || roller.includes('leverandør')
  return krever ? HURTIGVALG.filter((v) => v.valg !== 'uten') : HURTIGVALG
}

/** Datoen og klokkeslettet i en `datetime-local` (nettleserens sone) som RFC 3339. */
export function lokal_til_iso(lokal: string): string | null {
  const d = new Date(lokal)
  return Number.isNaN(d.getTime()) ? null : d.toISOString()
}

/** Hvilket felt en feilmelding hører til, så den vises ved feltet. */
export function felt_for(melding: string): string {
  const m = melding.toLowerCase()
  if (m.startsWith('mobil')) return 'mobil'
  if (m.startsWith('e-post')) return 'epost'
  if (m.startsWith('organisasjonsnummer')) return 'orgnr'
  if (m.includes('firma')) return 'firma'
  if (m.startsWith('navn')) return 'navn'
  if (m.startsWith('slug')) return 'slug'
  if (m.includes('rolle')) return 'roller'
  return ''
}
