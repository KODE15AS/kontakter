// Det ene stedet som kaller fetch. Adressene er relative uten skråstrek foran
// (`api/personer`), så de virker både på roten og under /web/.

export class ApiFeil extends Error {
  status: number

  constructor(melding: string, status: number) {
    super(melding)
    this.name = 'ApiFeil'
    this.status = status
  }
}

type Metode = 'GET' | 'POST' | 'PUT'

async function kall<T>(metode: Metode, sti: string, kropp?: unknown): Promise<T> {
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

  if (!svar.ok) {
    const feil = (data as { feil?: unknown } | null)?.feil
    const melding = typeof feil === 'string' ? feil : `Noe gikk galt (${svar.status})`
    throw new ApiFeil(melding, svar.status)
  }
  return data as T
}

export const api = {
  hent: <T>(sti: string) => kall<T>('GET', sti),
  post: <T>(sti: string, kropp?: unknown) => kall<T>('POST', sti, kropp),
  put: <T>(sti: string, kropp?: unknown) => kall<T>('PUT', sti, kropp),
}
