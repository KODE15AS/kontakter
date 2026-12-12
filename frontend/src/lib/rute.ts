// Adressene i flaten (hash). En seksjon, og eventuelt et kort i skuffen:
// `#/personer/12` er personlista med personkortet til 12 åpent.

export type Seksjon = 'start' | 'personer' | 'firmaer' | 'tilgang' | 'varsler' | 'logg'

export type Skuff = { type: 'person'; id: number } | { type: 'firma'; id: number }

export type Rute = { seksjon: Seksjon; skuff: Skuff | null; fane: string | null }

export const SEKSJONER: { seksjon: Seksjon; tekst: string; super_admin?: boolean }[] = [
  { seksjon: 'start', tekst: 'I dag' },
  { seksjon: 'personer', tekst: 'Personer' },
  { seksjon: 'firmaer', tekst: 'Firmaer' },
  { seksjon: 'varsler', tekst: 'Varsler' },
  { seksjon: 'tilgang', tekst: 'Tilgangsstyring', super_admin: true },
  { seksjon: 'logg', tekst: 'Logg' },
]

export function les_rute(hash: string): Rute {
  const deler = hash.replace(/^#\/?/, '').split('/').filter(Boolean)
  const s = deler[0] ?? ''
  const id = Number(deler[1])
  const seksjon: Seksjon = (SEKSJONER.some((x) => x.seksjon === s) ? s : 'start') as Seksjon
  let skuff: Skuff | null = null
  if (Number.isInteger(id) && id > 0) {
    if (seksjon === 'personer') skuff = { type: 'person', id }
    if (seksjon === 'firmaer') skuff = { type: 'firma', id }
  }
  const fane = seksjon === 'tilgang' ? (deler[1] ?? null) : null
  return { seksjon, skuff, fane }
}

export function lag_hash(seksjon: Seksjon, skuff: Skuff | null = null): string {
  if (skuff?.type === 'person') return `#/personer/${skuff.id}`
  if (skuff?.type === 'firma') return `#/firmaer/${skuff.id}`
  return seksjon === 'start' ? '#/' : `#/${seksjon}`
}

export function seksjon_tekst(seksjon: Seksjon): string {
  return SEKSJONER.find((s) => s.seksjon === seksjon)?.tekst ?? ''
}
