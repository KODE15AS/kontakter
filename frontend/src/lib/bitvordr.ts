// Veiviseren for hemmeligheter snakker rett med Bitvordr, fra nettleseren.
// Verdiene går aldri gjennom Kontakter: de sendes fra skjemaet til
// Bitvordr, som lagrer dem i Bitwarden. Bitvordr slipper bare til kall
// fra dette opphavet (FLATER i bitvordr/compose.yaml), og krever sin egen
// innlogging med passkey og rettigheten bitvordr:skriv.

import type { Merke } from './status'

export const BITVORDR = 'https://bitvordr.kode15.app'

export type BvMeg = { innlogget: boolean; navn: string; har_rettighet: boolean; passkey: boolean; kan_skrive: boolean }

export type Modus = { modus: 'web' | 'full'; lager: string; koblet: boolean; kritiske: string[] }

/** Fra registeret i Bitvordr: hva hemmeligheten brukes til, og hvor verdien kommer fra. */
export type Beskrivelse = {
  formal: string
  kilde: string
  generer: boolean
  lesbar?: string
  til?: string[]
  av: string
  dato?: string
  bytt?: string
  bytt_grunn?: string
}

export type Side = { verdi?: string; opprettet: string; versjoner: number }

export type Helse = 'frisk' | 'kjorer' | 'usikker' | 'ingen' | 'syk' | 'rullet_tilbake'

export type Levering = {
  til: string
  tilstand: 'levert' | 'i_ko' | 'feilet'
  tid: string | null
  gjeldende: boolean
  melding?: string
  helse?: Helse
}

export type Par = {
  consumer: string
  service: string
  lesbar_type: string
  hemmelig_type: string
  lesbar: Side | null
  hemmelig: Side | null
  leveringer: Levering[]
  beskrivelse?: Beskrivelse
}

export type Venter = {
  consumer: string
  service: string
  lesbar_type: string
  hemmelig_type: string
  hva: 'ny' | 'bytt'
  beskrivelse: Beskrivelse
}

/**
 * `innsyn` er false når Bitvordr ikke kjenner personen eller rettigheten
 * mangler. Da er kilden tom, og det som venter og ønsker om bytte er utelatt.
 */
export type Oversikt = { par: Par[]; utenfor_standard: number; venter: Venter[]; register_feil?: string[]; innsyn?: boolean }

export type Utfall = { ok: boolean; melding?: string; omstart?: { containere: string[]; helse: Helse } }

export type Fremdrift = {
  steg: 'ko' | 'skriver' | 'omstart' | 'helse' | 'tilbake' | 'ferdig'
  containere?: string[]
  utfall?: Utfall
}

/** Det veiviseren handler om: ett par, og hvilken inngang det kom fra. */
export type Sak = {
  consumer: string
  service: string
  lesbar_type: string
  hemmelig_type: string
  /** `bestilt`: en agent har bedt om den. `bytte`: administratoren valgte den selv. */
  inngang: 'bestilt' | 'bytte'
  /** `ny`: finnes ikke i Bitwarden ennå. `bytt`: en ny verdi erstatter den som er i bruk. */
  hva: 'ny' | 'bytt'
  beskrivelse: Beskrivelse | null
  par: Par | null
}

export class BvFeil extends Error {
  status: number
  /** Bitvordr ber om at omstart av en kritisk drengr bekreftes. */
  kritisk: boolean

  constructor(melding: string, status: number, kritisk = false) {
    super(melding)
    this.name = 'BvFeil'
    this.status = status
    this.kritisk = kritisk
  }
}

export function bv_melding(x: unknown): string {
  return x instanceof BvFeil ? x.message : 'Noe gikk galt'
}

async function kall<T>(metode: 'GET' | 'POST', sti: string, kropp?: unknown): Promise<T> {
  const init: RequestInit = { method: metode, credentials: 'include', cache: 'no-store' }
  if (metode === 'POST') {
    init.headers = { 'X-Bitvordr': '1', 'Content-Type': 'application/json' }
    init.body = JSON.stringify(kropp ?? {})
  }
  let svar: Response
  try {
    svar = await fetch(`${BITVORDR}/${sti}`, init)
  } catch {
    throw new BvFeil('Bitvordr svarer ikke', 0)
  }
  let data: unknown = null
  try {
    data = await svar.json()
  } catch {
    data = null
  }
  if (!svar.ok) {
    const d = data as { feil?: unknown; kritisk?: unknown } | null
    const feil = typeof d?.feil === 'string' ? d.feil.replace(/\.$/, '') : `Noe gikk galt (${svar.status})`
    throw new BvFeil(feil, svar.status, d?.kritisk === true)
  }
  return data as T
}

export const bitvordr = {
  hent: <T>(sti: string) => kall<T>('GET', sti),
  post: <T>(sti: string, kropp?: unknown) => kall<T>('POST', sti, kropp),
}

/** Adressen som logger inn i Bitvordr gjennom Kontakter og sender nettleseren tilbake hit. */
export function innlogging_adresse(tilbake: string): string {
  return `${BITVORDR}/oidc/logg-inn?til=${encodeURIComponent(tilbake)}`
}

// --- Tekst --------------------------------------------------------------------

type ParTekst = { navn: string; lesbar: string; hemmelig: string; hjelp: string }

const PAR_TEKST: Record<string, ParTekst> = {
  USER: { navn: 'Brukernavn og passord', lesbar: 'Brukernavn', hemmelig: 'Passord', hjelp: 'Brukernavnet vises i oversikten. Passordet vises aldri.' },
  'API-KEY': {
    navn: 'API-nøkkel',
    lesbar: 'Nøkkel-ID',
    hemmelig: 'Nøkkelhemmelighet',
    hjelp: 'Nøkkel-ID-en vises i oversikten. Hemmeligheten vises aldri.',
  },
  'TOKEN-NAME': { navn: 'Token', lesbar: 'Navn på tokenet', hemmelig: 'Token', hjelp: 'Navnet er det tokenet heter hos tjenesten. Selve tokenet vises aldri.' },
  'SECRET-NAME': { navn: 'Hemmelighet', lesbar: 'Navn', hemmelig: 'Verdi', hjelp: 'Navnet sier hva verdien er. Verdien vises aldri.' },
  'KEY-NAME': {
    navn: 'Nøkkelfil',
    lesbar: 'Navn på nøkkelen',
    hemmelig: 'Innholdet i nøkkelfila',
    hjelp: 'Navnet vises i oversikten. Innholdet i fila vises aldri.',
  },
}

export function par_tekst(lesbar_type: string): ParTekst {
  return PAR_TEKST[lesbar_type] ?? { navn: lesbar_type, lesbar: 'Navn', hemmelig: 'Verdi', hjelp: '' }
}

export function er_nokkelfil(sak: { lesbar_type: string }): boolean {
  return sak.lesbar_type === 'KEY-NAME'
}

/** Navnet paret har i Bitwarden og som fil hos drengen. */
export function fullt_navn(sak: { consumer: string; service: string }, type: string): string {
  return `${sak.consumer}/${sak.service}/${type}`
}

/** «Kontakter» for `kontakter`, «Delt» for `shared`. */
export function vis_drengr(navn: string): string {
  if (navn === 'shared') return 'Delt mellom flere'
  return navn.charAt(0).toUpperCase() + navn.slice(1)
}

// --- Sakene -------------------------------------------------------------------

function samme(a: { consumer: string; service: string; lesbar_type: string }, b: typeof a): boolean {
  return a.consumer === b.consumer && a.service === b.service && a.lesbar_type === b.lesbar_type
}

function er_hel(p: Par): boolean {
  return p.lesbar !== null && p.hemmelig !== null
}

/** Inngang 1: det en agent har bestilt, og som venter på et menneske. */
export function bestilte(o: Oversikt): Sak[] {
  return o.venter.map((v) => ({
    consumer: v.consumer,
    service: v.service,
    lesbar_type: v.lesbar_type,
    hemmelig_type: v.hemmelig_type,
    inngang: 'bestilt',
    hva: v.hva,
    beskrivelse: v.beskrivelse,
    par: o.par.find((p) => samme(p, v)) ?? null,
  }))
}

/** Inngang 2: hemmelighetene som ligger i Bitwarden, og som kan byttes. */
export function i_bruk(o: Oversikt): Sak[] {
  return o.par.filter(er_hel).map((p) => ({
    consumer: p.consumer,
    service: p.service,
    lesbar_type: p.lesbar_type,
    hemmelig_type: p.hemmelig_type,
    inngang: 'bytte',
    hva: 'bytt',
    beskrivelse: p.beskrivelse ?? null,
    par: p,
  }))
}

export function sok(saker: Sak[], tekst: string): Sak[] {
  const ord = tekst.toLowerCase().split(/\s+/).filter(Boolean)
  if (ord.length === 0) return saker
  return saker.filter((s) => {
    const hoy = `${s.consumer} ${s.service} ${s.beskrivelse?.formal ?? ''} ${par_tekst(s.lesbar_type).navn} ${s.par?.lesbar?.verdi ?? ''}`.toLowerCase()
    return ord.every((o) => hoy.includes(o))
  })
}

export function per_drengr(saker: Sak[]): { drengr: string; saker: Sak[] }[] {
  const ut = new Map<string, Sak[]>()
  for (const s of saker) ut.set(s.consumer, [...(ut.get(s.consumer) ?? []), s])
  return [...ut.entries()]
    .sort(([a], [b]) => (a === 'shared' ? 1 : b === 'shared' ? -1 : a.localeCompare(b, 'nb')))
    .map(([drengr, saker]) => ({ drengr, saker }))
}

/** Drengene som får filene. En delt hemmelighet går til alle som har den, og de registeret nevner. */
export function mottakere(sak: Sak): string[] {
  if (sak.consumer !== 'shared') return [sak.consumer]
  const alle = [...(sak.par?.leveringer.map((l) => l.til) ?? []), ...(sak.beskrivelse?.til ?? [])]
  return [...new Set(alle)].sort((a, b) => a.localeCompare(b, 'nb'))
}

/** Statusen til en hemmelighet som ligger i Bitwarden. */
export function status(par: Par): Merke {
  const l = par.leveringer
  if (l.length === 0) return { signal: 'gra', tekst: 'Ikke installert' }
  if (l.some((x) => x.tilstand === 'feilet')) return { signal: 'rod', tekst: 'Installering feilet' }
  if (l.some((x) => x.tilstand === 'i_ko')) return { signal: 'gul', tekst: 'Installeres' }
  if (l.some((x) => !x.gjeldende)) return { signal: 'gul', tekst: 'Ny verdi ikke installert' }
  if (l.some((x) => x.helse === 'syk')) return { signal: 'rod', tekst: 'Drengen er ikke frisk' }
  return { signal: 'gronn', tekst: 'I bruk' }
}

/** Hvor lenge siden verdien ble lagt inn: «i dag», «for 3 dager siden», «for 4 måneder siden». */
export function alder(iso: string, na: Date = new Date()): string {
  const dager = Math.floor((na.getTime() - new Date(iso).getTime()) / 86_400_000)
  if (dager < 1) return 'i dag'
  if (dager === 1) return 'i går'
  if (dager < 60) return `for ${dager} dager siden`
  const mnd = Math.floor(dager / 30.44)
  if (mnd < 24) return `for ${mnd} måneder siden`
  return `for ${Math.floor(dager / 365.25)} år siden`
}

// --- Steg 3: fremdrift og utfall ---------------------------------------------------

export type Punkt = { tekst: string; tilstand: 'venter' | 'gar' | 'ok' | 'feil' | 'hoppet' }

const REKKE: Fremdrift['steg'][] = ['ko', 'skriver', 'omstart', 'helse', 'tilbake', 'ferdig']

/**
 * Sjekklisten for én mottaker. `lagret` er om verdien ligger i Bitwarden,
 * `f` er det Bitvordr sier om leveringen (null før den er bestilt).
 */
export function sjekkliste(til: string, omstart: boolean, lagret: 'venter' | 'gar' | 'ok' | 'feil', f: Fremdrift | null): Punkt[] {
  const navn = vis_drengr(til)
  const hvem = f?.containere?.length ? f.containere.join(' og ') : navn
  const u = f?.utfall
  const pos = f ? REKKE.indexOf(f.steg) : -1
  const helse = u?.omstart?.helse

  const filer: Punkt['tilstand'] = !f ? 'venter' : u ? (u.ok || helse === 'rullet_tilbake' ? 'ok' : 'feil') : pos <= 1 ? 'gar' : 'ok'
  const punkter: Punkt[] = [
    { tekst: 'Lagre i Bitwarden', tilstand: lagret },
    { tekst: `Skrive filene hos ${navn}`, tilstand: lagret === 'feil' ? 'hoppet' : filer },
  ]
  if (!omstart) return punkter

  let start: Punkt['tilstand'] = 'venter'
  let frisk: Punkt['tilstand'] = 'venter'
  let frisk_tekst = `Sjekke at ${hvem} er frisk`
  if (u) {
    if (!helse) {
      start = frisk = 'hoppet'
    } else if (helse === 'ingen') {
      start = frisk = 'hoppet'
    } else {
      start = 'ok'
      frisk = helse === 'frisk' || helse === 'kjorer' ? 'ok' : 'feil'
      if (helse === 'kjorer') frisk_tekst = `${hvem} går (har ingen helsesjekk)`
      if (helse === 'usikker') frisk_tekst = `Helsesjekken til ${hvem} har ikke svart`
      if (helse === 'syk' || helse === 'rullet_tilbake') frisk_tekst = `${hvem} ble ikke frisk`
    }
  } else if (f && pos >= 2) {
    // Skriptet melder omstart og venter så på helsen, uten et eget steg imellom.
    start = 'ok'
    frisk = 'gar'
    if (f.steg === 'tilbake') frisk = 'feil'
  }
  punkter.push({ tekst: `Starte ${hvem} på nytt`, tilstand: lagret === 'feil' ? 'hoppet' : start })
  punkter.push({ tekst: frisk_tekst, tilstand: lagret === 'feil' ? 'hoppet' : frisk })
  if (f?.steg === 'tilbake' || helse === 'rullet_tilbake') {
    punkter.push({ tekst: 'Sette tilbake den forrige verdien', tilstand: u ? 'ok' : 'gar' })
  }
  return punkter
}

export type Resultat = { signal: 'gronn' | 'gul' | 'rod'; tittel: string; tekst: string }

/** Det som står igjen når en levering er ferdig. */
export function resultat(til: string, omstart: boolean, u: Utfall): Resultat {
  const navn = vis_drengr(til)
  const helse = u.omstart?.helse
  const hvem = u.omstart?.containere.length ? u.omstart.containere.join(' og ') : navn
  if (helse === 'rullet_tilbake') {
    return { signal: 'gul', tittel: 'Byttet ble angret', tekst: u.melding ?? `${hvem} ble ikke frisk med den nye verdien. Den forrige gjelder igjen.` }
  }
  if (!u.ok) {
    return { signal: 'rod', tittel: 'Ikke installert', tekst: u.melding ?? `Filene ble ikke skrevet hos ${navn}.` }
  }
  if (!omstart) {
    return { signal: 'gronn', tittel: 'Installert', tekst: `Filene ligger hos ${navn}. Verdien tas i bruk neste gang drengen startes.` }
  }
  switch (helse) {
    case 'frisk':
      return { signal: 'gronn', tittel: 'I bruk', tekst: `${hvem} er startet på nytt og er frisk.` }
    case 'kjorer':
      return { signal: 'gronn', tittel: 'I bruk', tekst: `${hvem} er startet på nytt og går. Drengen har ingen helsesjekk, så mer kan ikke Bitvordr se.` }
    case 'usikker':
      return { signal: 'gul', tittel: 'Installert, men ikke bekreftet', tekst: u.melding ?? `${hvem} går, men helsesjekken har ikke svart ennå. Se på drengen.` }
    case 'syk':
      return { signal: 'rod', tittel: 'Installert, men ikke frisk', tekst: `${u.melding ?? `${hvem} ble ikke frisk.`} Det fantes ingen tidligere verdi å gå tilbake til.` }
    default:
      return {
        signal: 'gul',
        tittel: 'Installert',
        tekst: `Filene ligger hos ${navn}, men ingen kjørende container leser dem. Ingenting ble startet på nytt.`,
      }
  }
}
