import { describe, expect, it } from 'vitest'
import { normaliser, sifre, treff } from './sok'

describe('sok', () => {
  const kari = ['Kari Nordmann', '+4790841486', 'kari@eksempel.no', 'Fjordlys AS']

  it('tomt søk treffer alt', () => {
    expect(treff('', kari)).toBe(true)
    expect(treff('   ', kari)).toBe(true)
  })
  it('hvert ord må finnes, uansett store og små bokstaver', () => {
    expect(treff('kari fjord', kari)).toBe(true)
    expect(treff('KARI', kari)).toBe(true)
    expect(treff('kari hansen', kari)).toBe(false)
  })
  it('finner mobilnummeret med og uten mellomrom og landskode', () => {
    expect(treff('908 41 486', kari)).toBe(true)
    expect(treff('90841', kari)).toBe(true)
    expect(treff('+47 908', kari)).toBe(true)
    expect(treff('123', kari)).toBe(false)
  })
  it('ser bort fra aksenter, men beholder æøå', () => {
    expect(normaliser('René')).toBe('rene')
    expect(treff('rene', ['René Ås'])).toBe(true)
    expect(treff('ås', ['René Ås'])).toBe(true)
    expect(treff('as', ['René Ås'])).toBe(false)
  })
  it('tåler null i tekstene', () => {
    expect(treff('kari', ['Kari', null, undefined])).toBe(true)
  })
  it('sifre tar bort landskoden', () => {
    expect(sifre('+47 908 41 486')).toBe('90841486')
    expect(sifre('0047 90841486')).toBe('90841486')
    expect(sifre('908')).toBe('908')
  })
})
