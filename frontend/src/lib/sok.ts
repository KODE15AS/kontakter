// Søk i klienten: listene er hentet, så filteret svarer for hvert tastetrykk.

/** Små bokstaver, uten aksenter (é → e), men med æ, ø og å. */
export function normaliser(s: string): string {
  return s
    .toLowerCase()
    .replace(/[éèê]/g, 'e')
    .replace(/[áàâ]/g, 'a')
    .replace(/[óòô]/g, 'o')
    .replace(/ü/g, 'u')
    .trim()
}

/** Bare sifrene, uten +47 og 0047 foran. */
export function sifre(s: string): string {
  const d = s.replace(/\D/g, '')
  if (d.startsWith('0047')) return d.slice(4)
  if (d.startsWith('47') && d.length === 10) return d.slice(2)
  return d
}

/**
 * Treffer når hvert ord i søket finnes i en av tekstene. Ord med bare sifre
 * (minst tre) sammenlignes også med sifrene i tekstene, så «908 41» finner
 * «+4790841486».
 */
export function treff(sok: string, tekster: (string | null | undefined)[]): boolean {
  const ord = normaliser(sok).split(/\s+/).filter(Boolean)
  if (ord.length === 0) return true
  const felt = tekster.filter((t): t is string => !!t).map(normaliser)
  const tall = felt.map(sifre).filter((t) => t.length > 0)
  const sammen = sok.replace(/\s/g, '')
  if (/^\+?\d{3,}$/.test(sammen) && tall.some((t) => t.includes(sifre(sammen)))) return true
  return ord.every((o) => felt.some((f) => f.includes(o)) || (/^\d{3,}$/.test(o) && tall.some((t) => t.includes(o))))
}
