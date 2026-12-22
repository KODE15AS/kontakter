import { describe, expect, it } from 'vitest'
import { BEKREFT_VALG, dato_kl, er_utlopt, felt_for, kl, siden, tid_igjen, valg_for, varighet, vis_tid } from './tid'

const NA = new Date('2026-12-09T10:00:00Z')

describe('tid_igjen', () => {
  it('viser minutter under en time', () => {
    expect(tid_igjen('2026-12-09T10:42:00Z', NA)).toBe('utløper om 42 minutter')
    expect(tid_igjen('2026-12-09T10:59:00Z', NA)).toBe('utløper om 59 minutter')
  })
  it('bruker entall for ett minutt', () => {
    expect(tid_igjen('2026-12-09T10:01:00Z', NA)).toBe('utløper om 1 minutt')
    expect(tid_igjen('2026-12-09T10:00:20Z', NA)).toBe('utløper om 1 minutt')
  })
  it('viser dato og klokkeslett i norsk tid fra en time', () => {
    // 15:00 UTC i desember er 16.00 i Oslo.
    expect(tid_igjen('2026-12-14T15:00:00Z', NA)).toBe('utløper 14.12. kl. 16.00')
    expect(tid_igjen('2026-12-09T11:00:00Z', NA)).toBe('utløper 09.12. kl. 12.00')
  })
  it('bruker sommertid om sommeren', () => {
    expect(dato_kl('2027-07-01T21:59:00Z')).toBe('01.07. kl. 23.59')
  })
  it('viser uten sluttid for null og utløpt når tiden er ute', () => {
    expect(tid_igjen(null, NA)).toBe('uten sluttid')
    expect(tid_igjen('2026-12-09T09:59:00Z', NA)).toBe('utløpt')
    expect(tid_igjen('2026-12-09T10:00:00Z', NA)).toBe('utløpt')
  })
  it('er_utlopt', () => {
    expect(er_utlopt(null, NA)).toBe(false)
    expect(er_utlopt('2026-12-09T09:00:00Z', NA)).toBe(true)
    expect(er_utlopt('2026-12-09T11:00:00Z', NA)).toBe(false)
  })
  it('kl viser klokkeslettet i norsk tid', () => {
    expect(kl('2026-12-09T22:59:00Z')).toBe('23.59')
  })
})

describe('valg_for', () => {
  it('tar bort «uten sluttid» når rollen krever sluttid', () => {
    expect(valg_for(true).some((v) => v.valg === 'uten')).toBe(false)
    expect(valg_for(false).some((v) => v.valg === 'uten')).toBe(true)
    expect(valg_for(true).map((v) => v.valg)).toEqual(['1t', '4t', 'dag', 'uke', 'mnd'])
  })
})

describe('siden', () => {
  it('viser relativ tid, og dato etter seks timer', () => {
    expect(siden('2026-12-09T09:59:30Z', NA)).toBe('nå nettopp')
    expect(siden('2026-12-09T09:55:00Z', NA)).toBe('for 5 min siden')
    expect(siden('2026-12-09T07:00:00Z', NA)).toBe('for 3 t siden')
    expect(siden('2026-12-08T12:00:00Z', NA)).toBe('08.12. kl. 13.00')
  })
})

describe('felt_for', () => {
  it('knytter meldinger til feltet', () => {
    expect(felt_for('Mobilnummeret er alt registrert på en annen person')).toBe('mobil')
    expect(felt_for('E-postadressen er alt registrert på en annen person')).toBe('epost')
    expect(felt_for('Organisasjonsnummeret må ha ni siffer')).toBe('orgnr')
    expect(felt_for('Personen må høre til et firma')).toBe('firma')
    expect(felt_for('Denne rollen må ha en sluttid')).toBe('rolle')
    expect(felt_for('Tidspunktet må ligge fram i tid')).toBe('tid')
    expect(felt_for('Noe helt annet')).toBe('')
  })
})

describe('vis_tid', () => {
  it('viser norsk tid uavhengig av nettleserens sone', () => {
    // 12:00 UTC i desember er 13:00 i Oslo.
    expect(vis_tid('2026-12-09T12:00:00Z')).toContain('13')
  })
})

describe('varighet', () => {
  it('skriver valgene for bekreftelse i klartekst', () => {
    expect(BEKREFT_VALG.map(varighet)).toEqual(['15 minutter', '1 time', '4 timer', '12 timer'])
  })
})
