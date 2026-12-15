import { describe, expect, it } from 'vitest'
import {
  alder,
  bestilte,
  fullt_navn,
  i_bruk,
  innlogging_adresse,
  mottakere,
  par_tekst,
  per_drengr,
  resultat,
  sjekkliste,
  sok,
  status,
  type Fremdrift,
  type Levering,
  type Oversikt,
  type Par,
} from './bitvordr'

const side = (versjoner = 1) => ({ opprettet: '2026-12-01T10:00:00Z', versjoner })
const levert = (til: string, ekstra: Partial<Levering> = {}): Levering => ({ til, tilstand: 'levert', tid: '2026-12-01T10:00:00Z', gjeldende: true, ...ekstra })

function par(consumer: string, service: string, ekstra: Partial<Par> = {}): Par {
  return {
    consumer,
    service,
    lesbar_type: 'TOKEN-NAME',
    hemmelig_type: 'TOKEN-VALUE',
    lesbar: { ...side(), verdi: 'navn' },
    hemmelig: side(),
    leveringer: [levert(consumer)],
    ...ekstra,
  }
}

const sms = { formal: 'Sender innloggingskoder på SMS.', kilde: 'gatewayapi.com', generer: false, av: 'agenten i kontakter' }

const oversikt: Oversikt = {
  utenfor_standard: 0,
  par: [
    par('kontakter', 'gatewayapi', { beskrivelse: sms }),
    par('nokkel', 'hendelser'),
    par('shared', 'opper', { leveringer: [levert('ravnkodr'), levert('cadifai')] }),
    par('epost', 'halv', { hemmelig: null, leveringer: [] }),
  ],
  venter: [
    { consumer: 'epost', service: 'halv', lesbar_type: 'TOKEN-NAME', hemmelig_type: 'TOKEN-VALUE', hva: 'ny', beskrivelse: { ...sms, formal: 'Henter e-post.' } },
    { consumer: 'kontakter', service: 'gatewayapi', lesbar_type: 'TOKEN-NAME', hemmelig_type: 'TOKEN-VALUE', hva: 'bytt', beskrivelse: { ...sms, bytt_grunn: 'Utløper.' } },
  ],
}

describe('de to inngangene', () => {
  it('bestilte saker tar med paret når det finnes', () => {
    const b = bestilte(oversikt)
    expect(b.map((s) => [s.consumer, s.hva, s.inngang])).toEqual([
      ['epost', 'ny', 'bestilt'],
      ['kontakter', 'bytt', 'bestilt'],
    ])
    expect(b[1].par?.lesbar?.verdi).toBe('navn')
    expect(b[1].beskrivelse?.bytt_grunn).toBe('Utløper.')
  })

  it('i bruk er bare hele par', () => {
    const b = i_bruk(oversikt)
    expect(b.map((s) => s.consumer)).toEqual(['kontakter', 'nokkel', 'shared'])
    expect(b[0].beskrivelse?.formal).toBe(sms.formal)
    expect(b[1].beskrivelse).toBeNull()
    expect(b.every((s) => s.inngang === 'bytte' && s.hva === 'bytt')).toBe(true)
  })

  it('søk treffer drengr, tjeneste og formål', () => {
    const b = i_bruk(oversikt)
    expect(sok(b, 'sms').map((s) => s.consumer)).toEqual(['kontakter'])
    expect(sok(b, 'NOKKEL hend').map((s) => s.service)).toEqual(['hendelser'])
    expect(sok(b, '  ')).toHaveLength(3)
    expect(sok(b, 'finnes ikke')).toEqual([])
  })

  it('grupperer per drengr med de delte sist', () => {
    expect(per_drengr(i_bruk(oversikt)).map((g) => g.drengr)).toEqual(['kontakter', 'nokkel', 'shared'])
    const flere = per_drengr([...i_bruk(oversikt), ...bestilte(oversikt)])
    expect(flere.find((g) => g.drengr === 'kontakter')?.saker).toHaveLength(2)
  })

  it('mottakerne er drengen selv, eller alle som har en delt hemmelighet', () => {
    const [kontakter, , delt] = i_bruk(oversikt)
    expect(mottakere(kontakter)).toEqual(['kontakter'])
    expect(mottakere(delt)).toEqual(['cadifai', 'ravnkodr'])
    expect(mottakere({ ...delt, par: null, beskrivelse: { ...sms, til: ['nokkel', 'epost', 'nokkel'] } })).toEqual(['epost', 'nokkel'])
  })
})

describe('tekst', () => {
  it('forklarer typene uten forkortelser', () => {
    expect(par_tekst('USER')).toMatchObject({ navn: 'Brukernavn og passord', lesbar: 'Brukernavn', hemmelig: 'Passord' })
    expect(par_tekst('KEY-NAME').hemmelig).toBe('Innholdet i nøkkelfila')
    expect(par_tekst('NOE-NYTT').navn).toBe('NOE-NYTT')
    expect(fullt_navn({ consumer: 'kontakter', service: 'gatewayapi' }, 'TOKEN-VALUE')).toBe('kontakter/gatewayapi/TOKEN-VALUE')
  })

  it('innloggingen kommer tilbake til fanen', () => {
    expect(innlogging_adresse('https://kontakter.kode15.app/#/tilgang/hemmeligheter')).toBe(
      'https://bitvordr.kode15.app/oidc/logg-inn?til=https%3A%2F%2Fkontakter.kode15.app%2F%23%2Ftilgang%2Fhemmeligheter',
    )
  })

  it('alder i klartekst', () => {
    const na = new Date('2026-12-15T12:00:00Z')
    expect(alder('2026-12-15T08:00:00Z', na)).toBe('i dag')
    expect(alder('2026-12-14T08:00:00Z', na)).toBe('i går')
    expect(alder('2026-12-01T12:00:00Z', na)).toBe('for 14 dager siden')
    expect(alder('2026-06-15T12:00:00Z', na)).toBe('for 6 måneder siden')
    expect(alder('2023-12-15T12:00:00Z', na)).toBe('for 3 år siden')
  })

  it('status for det som ligger i Bitwarden', () => {
    expect(status(par('a', 'b'))).toEqual({ signal: 'gronn', tekst: 'I bruk' })
    expect(status(par('a', 'b', { leveringer: [] })).tekst).toBe('Ikke installert')
    expect(status(par('a', 'b', { leveringer: [levert('a', { gjeldende: false })] })).tekst).toBe('Ny verdi ikke installert')
    expect(status(par('a', 'b', { leveringer: [levert('a'), levert('c', { tilstand: 'feilet', gjeldende: false })] })).signal).toBe('rod')
    expect(status(par('a', 'b', { leveringer: [levert('a', { tilstand: 'i_ko' })] })).tekst).toBe('Installeres')
    expect(status(par('a', 'b', { leveringer: [levert('a', { helse: 'syk' })] })).tekst).toBe('Drengen er ikke frisk')
    expect(status(par('a', 'b', { leveringer: [levert('a', { helse: 'rullet_tilbake' })] })).tekst).toBe('I bruk')
  })
})

describe('steg 3', () => {
  const tilstander = (omstart: boolean, lagret: 'venter' | 'gar' | 'ok' | 'feil', f: Fremdrift | null) =>
    sjekkliste('kontakter', omstart, lagret, f).map((p) => p.tilstand)

  it('går punkt for punkt', () => {
    expect(tilstander(true, 'gar', null)).toEqual(['gar', 'venter', 'venter', 'venter'])
    expect(tilstander(true, 'ok', { steg: 'ko' })).toEqual(['ok', 'gar', 'venter', 'venter'])
    expect(tilstander(true, 'ok', { steg: 'omstart', containere: ['kontakter'] })).toEqual(['ok', 'ok', 'ok', 'gar'])
    expect(tilstander(false, 'ok', { steg: 'skriver' })).toEqual(['ok', 'gar'])
    expect(tilstander(true, 'feil', null)).toEqual(['feil', 'hoppet', 'hoppet', 'hoppet'])
  })

  it('frisk, uten helsesjekk og uten lesere', () => {
    const ferdig = (helse: 'frisk' | 'kjorer' | 'ingen'): Fremdrift => ({
      steg: 'ferdig',
      containere: helse === 'ingen' ? [] : ['kontakter'],
      utfall: { ok: true, omstart: { containere: helse === 'ingen' ? [] : ['kontakter'], helse } },
    })
    expect(tilstander(true, 'ok', ferdig('frisk'))).toEqual(['ok', 'ok', 'ok', 'ok'])
    expect(sjekkliste('kontakter', true, 'ok', ferdig('kjorer'))[3].tekst).toBe('kontakter går (har ingen helsesjekk)')
    expect(tilstander(true, 'ok', ferdig('ingen'))).toEqual(['ok', 'ok', 'hoppet', 'hoppet'])
    expect(resultat('kontakter', true, ferdig('frisk').utfall!)).toMatchObject({ signal: 'gronn', tittel: 'I bruk' })
    expect(resultat('kontakter', true, ferdig('ingen').utfall!).signal).toBe('gul')
    expect(resultat('kontakter', false, { ok: true }).tekst).toContain('neste gang drengen startes')
  })

  it('tilbakerulling vises som et eget punkt', () => {
    const under: Fremdrift = { steg: 'tilbake', containere: ['kontakter'] }
    expect(sjekkliste('kontakter', true, 'ok', under).map((p) => [p.tekst, p.tilstand]).slice(3)).toEqual([
      ['Sjekke at kontakter er frisk', 'feil'],
      ['Sette tilbake den forrige verdien', 'gar'],
    ])
    const u = { ok: false, melding: 'kontakter ble ikke frisk med den nye verdien. Den forrige verdien er satt tilbake og gjelder igjen.', omstart: { containere: ['kontakter'], helse: 'rullet_tilbake' as const } }
    const etter = sjekkliste('kontakter', true, 'ok', { steg: 'ferdig', containere: ['kontakter'], utfall: u })
    expect(etter.map((p) => p.tilstand)).toEqual(['ok', 'ok', 'ok', 'feil', 'ok'])
    expect(etter[3].tekst).toBe('kontakter ble ikke frisk')
    expect(resultat('kontakter', true, u)).toEqual({ signal: 'gul', tittel: 'Byttet ble angret', tekst: u.melding })
  })

  it('filer som ikke ble skrevet, og drengr som ikke ble frisk første gang', () => {
    const feil = { ok: false, melding: 'Secrets/ er ikke utelatt fra Git i kontakter.' }
    expect(tilstander(true, 'ok', { steg: 'ferdig', utfall: feil })).toEqual(['ok', 'feil', 'hoppet', 'hoppet'])
    expect(resultat('kontakter', true, feil)).toMatchObject({ signal: 'rod', tittel: 'Ikke installert' })
    const syk = { ok: true, melding: 'kontakter ble ikke frisk etter omstart.', omstart: { containere: ['kontakter'], helse: 'syk' as const } }
    expect(resultat('kontakter', true, syk).signal).toBe('rod')
    expect(resultat('kontakter', true, syk).tekst).toContain('ingen tidligere verdi')
    const usikker = { ok: true, omstart: { containere: ['kontakter'], helse: 'usikker' as const } }
    expect(resultat('kontakter', true, usikker).signal).toBe('gul')
  })
})
