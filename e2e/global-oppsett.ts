import { readFileSync, writeFileSync } from 'node:fs'
import { createServer, connect } from 'node:net'
import { request, type FullConfig } from '@playwright/test'

const LOGG = '/prove-bilder/kontakter-prove.log'
const TILSTAND = '/tmp/kontakter-innlogget.json'

function koder(): string[] {
  try {
    return readFileSync(LOGG, 'utf8')
      .split('\n')
      .filter((l) => l.includes('Engangskode for person'))
  } catch {
    return []
  }
}

// Passkey krever https eller localhost. http://localhost:8001 i denne
// containeren sendes videre til prøveutgaven (e15-passkey).
function videresend(): Promise<() => Promise<void>> {
  const tjener = createServer((inn) => {
    const ut = connect(8000, 'kontakter-prove')
    inn.pipe(ut).pipe(inn)
    inn.on('error', () => ut.destroy())
    ut.on('error', () => inn.destroy())
  })
  return new Promise((ok) => tjener.listen(8001, '127.0.0.1', () => ok(() => new Promise((f) => tjener.close(() => f())))))
}

// Logger inn én gang (admin 40000003) og lagrer sesjonen til scenarioene.
export default async function oppsett(config: FullConfig) {
  const stopp = await videresend()
  const base = config.projects[0].use.baseURL ?? 'http://kontakter-prove:8000/'
  const ctx = await request.newContext({ baseURL: base, extraHTTPHeaders: { 'X-Kontakter': '1' } })
  const for_ = koder().length
  const kode_svar = await ctx.post('api/kode', { data: { mobil: '40000003' } })
  if (!kode_svar.ok()) throw new Error(`api/kode ga ${kode_svar.status()}`)
  const start = Date.now()
  while (koder().length <= for_) {
    if (Date.now() - start > 15000) throw new Error('Fant ingen kode i loggen')
    await new Promise((r) => setTimeout(r, 200))
  }
  const kode = koder().at(-1)!.split(': ').at(-1)!.trim()
  const svar = await ctx.post('api/innlogging', { data: { mobil: '40000003', kode } })
  if (!svar.ok()) throw new Error(`api/innlogging ga ${svar.status()}`)
  writeFileSync(TILSTAND, JSON.stringify(await ctx.storageState()))
  await ctx.dispose()
  return stopp
}
