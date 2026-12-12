import { afterEach, describe, expect, it, vi } from 'vitest'
import { api, ApiFeil, melding } from './api'

function svar(status: number, kropp: unknown): Response {
  return new Response(JSON.stringify(kropp), {
    status,
    headers: { 'Content-Type': 'application/json' },
  })
}

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('api', () => {
  it('setter X-Kontakter: 1 og Content-Type på POST', async () => {
    const fetchMock = vi.fn().mockResolvedValue(svar(200, { ok: true }))
    vi.stubGlobal('fetch', fetchMock)

    await api.post('api/kode', { mobil: '40000001' })

    const [sti, init] = fetchMock.mock.calls[0] as [string, RequestInit]
    expect(sti).toBe('api/kode')
    expect(init.method).toBe('POST')
    const headere = init.headers as Record<string, string>
    expect(headere['X-Kontakter']).toBe('1')
    expect(headere['Content-Type']).toBe('application/json')
    expect(init.body).toBe('{"mobil":"40000001"}')
  })

  it('setter ikke X-Kontakter på GET', async () => {
    const fetchMock = vi.fn().mockResolvedValue(svar(200, []))
    vi.stubGlobal('fetch', fetchMock)

    await api.hent('api/personer')

    const [, init] = fetchMock.mock.calls[0] as [string, RequestInit]
    expect(init.headers).toBeUndefined()
  })

  it('gjør {"feil"} om til meldingen', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(svar(400, { feil: 'Personen må høre til et firma' })))

    const lovnad = api.post('api/personer', {})
    await expect(lovnad).rejects.toBeInstanceOf(ApiFeil)
    await expect(lovnad).rejects.toMatchObject({ message: 'Personen må høre til et firma', status: 400 })
  })

  it('tar med hele svaret ved 409, så flaten kan spørre', async () => {
    const finnes = { id: 4, navn: 'Kari', firmaer: ['A AS'] }
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(svar(409, { feil: 'Mobilnummeret er alt registrert i et annet firma', finnes })))
    const x = (await api.post('api/personer', {}).catch((e) => e)) as ApiFeil
    expect(x).toBeInstanceOf(ApiFeil)
    expect(x.status).toBe(409)
    expect((x.data as { finnes: unknown }).finnes).toEqual(finnes)
    expect(melding(x)).toBe('Mobilnummeret er alt registrert i et annet firma')
    expect(melding(new Error('x'))).toBe('Noe gikk galt')
  })

  it('gir en lesbar melding når tjenesten ikke svarer', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new TypeError('nett')))
    await expect(api.hent('api/meg')).rejects.toMatchObject({ message: 'Tjenesten svarer ikke' })
  })
})
