import { describe, expect, it } from 'vitest'
import { lag_hash, les_rute } from './rute'

describe('rute', () => {
  it('leser seksjonen, og starten ellers', () => {
    expect(les_rute('#/').seksjon).toBe('start')
    expect(les_rute('').seksjon).toBe('start')
    expect(les_rute('#/personer').seksjon).toBe('personer')
    expect(les_rute('#/finnes-ikke').seksjon).toBe('start')
  })
  it('leser kortet i skuffen', () => {
    expect(les_rute('#/personer/12')).toEqual({ seksjon: 'personer', skuff: { type: 'person', id: 12 }, fane: null })
    expect(les_rute('#/firmaer/3').skuff).toEqual({ type: 'firma', id: 3 })
    expect(les_rute('#/personer/x').skuff).toBeNull()
    expect(les_rute('#/logg/4').skuff).toBeNull()
  })
  it('leser fanen i tilgangsstyringen', () => {
    expect(les_rute('#/tilgang/rettigheter')).toEqual({ seksjon: 'tilgang', skuff: null, fane: 'rettigheter' })
    expect(les_rute('#/tilgang').fane).toBeNull()
  })
  it('lager adressene', () => {
    expect(lag_hash('start')).toBe('#/')
    expect(lag_hash('varsler')).toBe('#/varsler')
    expect(lag_hash('personer', { type: 'person', id: 5 })).toBe('#/personer/5')
    expect(lag_hash('firmaer', { type: 'firma', id: 7 })).toBe('#/firmaer/7')
  })
})
