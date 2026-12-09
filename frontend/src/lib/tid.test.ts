import { describe, expect, it } from 'vitest'
import { felt_for, vis_tid } from './tid'

describe('felt_for', () => {
  it('knytter meldinger til feltet', () => {
    expect(felt_for('Mobilnummeret er alt registrert på en annen person')).toBe('mobil')
    expect(felt_for('E-postadressen er alt registrert på en annen person')).toBe('epost')
    expect(felt_for('Organisasjonsnummeret må ha ni siffer')).toBe('orgnr')
    expect(felt_for('Personen må høre til et firma')).toBe('firma')
    expect(felt_for('Noe helt annet')).toBe('')
  })
})

describe('vis_tid', () => {
  it('viser norsk tid uavhengig av nettleserens sone', () => {
    // 12:00 UTC i desember er 13:00 i Oslo.
    expect(vis_tid('2026-12-09T12:00:00Z')).toContain('13')
  })
})
