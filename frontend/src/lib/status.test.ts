import { describe, expect, it } from 'vitest'
import { invitasjon_merke, person_merke, tildeling_merke } from './status'

const NA = new Date('2026-12-12T12:00:00Z')

describe('statusmerker', () => {
  it('tildeling: grønn uten sluttid og langt fram, gul under et døgn, grå utløpt', () => {
    expect(tildeling_merke(null, NA)).toEqual({ signal: 'gronn', tekst: 'Aktiv' })
    expect(tildeling_merke('2026-12-20T12:00:00Z', NA).signal).toBe('gronn')
    expect(tildeling_merke('2026-12-12T16:00:00Z', NA)).toEqual({ signal: 'gul', tekst: 'Utløper snart' })
    expect(tildeling_merke('2026-12-12T11:00:00Z', NA)).toEqual({ signal: 'gra', tekst: 'Utløpt' })
  })
  it('person: deaktivert, utløper i dag, ingen rolle, aktiv', () => {
    expect(person_merke({ aktiv: false, roller: ['Gjest'], utloper_i_dag: null }).tekst).toBe('Deaktivert')
    expect(person_merke({ aktiv: true, roller: ['Gjest'], utloper_i_dag: '2026-12-12T16:00:00Z' }).signal).toBe('gul')
    expect(person_merke({ aktiv: true, roller: [], utloper_i_dag: null }).tekst).toBe('Ingen rolle')
    expect(person_merke({ aktiv: true, roller: ['Ansatt'], utloper_i_dag: null }).signal).toBe('gronn')
  })
  it('invitasjon: sendt er grønn, resten rød', () => {
    expect(invitasjon_merke('sendt').signal).toBe('gronn')
    expect(invitasjon_merke('feilet').signal).toBe('rod')
  })
})
