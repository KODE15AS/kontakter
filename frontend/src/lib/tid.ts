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
