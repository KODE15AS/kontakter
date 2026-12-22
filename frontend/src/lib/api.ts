// Det ene stedet som kaller fetch. Adressene er relative uten skråstrek foran
// (`api/personer`), så de virker både på roten og under /web/.

export class ApiFeil extends Error {
  status: number
  /** Hele svaret, for eksempel `finnes` ved 409. */
  data: unknown

  constructor(melding: string, status: number, data: unknown = null) {
    super(melding)
    this.name = 'ApiFeil'
    this.status = status
    this.data = data
  }
}

/** Meldingen i en feil fra et kall, ellers en generell melding. */
export function melding(x: unknown): string {
  return x instanceof ApiFeil ? x.message : 'Noe gikk galt'
}

type Metode = 'GET' | 'POST' | 'PUT'

// De farligste handlingene svarer 403 med `bekreft: true` når innloggingen er
// eldre enn det som gjelder for personen (15 minutter som standard). Da spør flaten om passkey eller kode, og kallet
// prøves én gang til.
let bekreft: (() => Promise<boolean>) | null = null

export function ved_bekreft(f: (() => Promise<boolean>) | null) {
  bekreft = f
}

async function kall<T>(metode: Metode, sti: string, kropp?: unknown, igjen = false): Promise<T> {
  const init: RequestInit = { method: metode, credentials: 'same-origin' }
  if (metode !== 'GET') {
    init.headers = { 'X-Kontakter': '1', 'Content-Type': 'application/json' }
    init.body = JSON.stringify(kropp ?? {})
  }

  let svar: Response
  try {
    svar = await fetch(sti, init)
  } catch {
    throw new ApiFeil('Tjenesten svarer ikke', 0)
  }

  let data: unknown = null
  try {
    data = await svar.json()
  } catch {
    data = null
  }

  if (svar.status === 403 && !igjen && bekreft && (data as { bekreft?: unknown } | null)?.bekreft === true) {
    if (await bekreft()) return kall<T>(metode, sti, kropp, true)
  }

  if (!svar.ok) {
    const feil = (data as { feil?: unknown } | null)?.feil
    const melding = typeof feil === 'string' ? feil : `Noe gikk galt (${svar.status})`
    throw new ApiFeil(melding, svar.status, data)
  }
  return data as T
}

export const api = {
  hent: <T>(sti: string) => kall<T>('GET', sti),
  post: <T>(sti: string, kropp?: unknown) => kall<T>('POST', sti, kropp),
  put: <T>(sti: string, kropp?: unknown) => kall<T>('PUT', sti, kropp),
}
