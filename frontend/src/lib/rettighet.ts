// Navnet på en rettighet: `<drengr>:<type>`, for eksempel `blogeditor:redigere`.
// Super admin skriver begge delene selv. Samme regel som i serveren
// (`normaliser::slug_gyldig`): små bokstaver, tall og bindestrek.

const FORM = /^[a-z0-9-]+$/

/** Det som sendes: uten mellomrom rundt og med små bokstaver. */
export function del(tekst: string): string {
  return tekst.trim().toLowerCase()
}

/** Feilen i én del (Drengr eller type), eller `null`. En tom del er ikke en feil ennå. */
export function del_feil(tekst: string): string | null {
  const d = del(tekst)
  if (d === '' || FORM.test(d)) return null
  return 'Bare små bokstaver (a–z), tall og bindestrek'
}

/** Feilen i Drengr'en. Rettighetene til Kontakter er faste. */
export function drengr_feil(tekst: string): string | null {
  if (del(tekst) === 'kontakter') return 'Rettighetene til Kontakter er faste'
  return del_feil(tekst)
}

/** Det fulle navnet når begge delene er gyldige, ellers `null`. */
export function fullt_navn(drengr: string, type: string): string | null {
  const d = del(drengr)
  const t = del(type)
  if (d === '' || t === '' || drengr_feil(drengr) || del_feil(type)) return null
  return `${d}:${t}`
}
