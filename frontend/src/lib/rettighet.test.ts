import { describe, expect, it } from 'vitest'
import { del_feil, drengr_feil, fullt_navn } from './rettighet'

describe('rettighet', () => {
  it('setter sammen drengr og type', () => {
    expect(fullt_navn('blogeditor', 'redigere')).toBe('blogeditor:redigere')
    expect(fullt_navn(' Blogeditor ', 'Redigere')).toBe('blogeditor:redigere')
    expect(fullt_navn('deploi-dns', 'godkjenn-2')).toBe('deploi-dns:godkjenn-2')
  })

  it('gir ikke navn før begge delene er gyldige', () => {
    expect(fullt_navn('blogeditor', '')).toBeNull()
    expect(fullt_navn('', 'bruk')).toBeNull()
    expect(fullt_navn('blogeditor', 'skrive og publisere')).toBeNull()
    expect(fullt_navn('blogeditor', 'blogeditor:redigere')).toBeNull()
    expect(fullt_navn('kontakter', 'alt')).toBeNull()
  })

  it('sier hva som er feil, men ikke for et tomt felt', () => {
    expect(del_feil('')).toBeNull()
    expect(del_feil('bruk')).toBeNull()
    expect(del_feil('nøkkel')).toBe('Bare små bokstaver (a–z), tall og bindestrek')
    expect(del_feil('to ord')).toBe('Bare små bokstaver (a–z), tall og bindestrek')
    expect(drengr_feil('kontakter')).toBe('Rettighetene til Kontakter er faste')
  })
})
