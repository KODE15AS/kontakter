import { readFileSync } from 'node:fs'
import type { Locator, Page } from '@playwright/test'

function koder(): string[] {
  try {
    return readFileSync('/prove-bilder/kontakter-prove.log', 'utf8')
      .split('\n')
      .filter((l) => l.includes('Engangskode for person'))
  } catch {
    return []
  }
}

/** Ber om kode i skjemaet og logger inn med koden fra loggen til prøveutgaven. */
export async function logg_inn_med_sms(page: Page, mobil: string) {
  const for_ = koder().length
  await page.getByLabel('Mobilnummer').fill(mobil)
  await page.getByRole('button', { name: 'Send kode' }).click()
  const start = Date.now()
  while (koder().length <= for_) {
    if (Date.now() - start > 15000) throw new Error('Fant ingen kode i loggen')
    await page.waitForTimeout(200)
  }
  const kode = koder().at(-1)!.split(': ').at(-1)!.trim()
  await page.getByLabel('Kode fra SMS').fill(kode)
  await page.getByRole('button', { name: 'Logg inn', exact: true }).click()
}

/** Et oppdiktet nummer som er nytt for hver kjøring: 4001xxxx. */
export function nytt_nummer(): string {
  return '4001' + String(Math.floor(Math.random() * 1e4)).padStart(4, '0')
}

/** Feil på siden og i konsollen. Statusene i `tillatt` er forventet i scenarioet. */
export function samle_feil(page: Page, tillatt: string[] = ['400']): string[] {
  const feil: string[] = []
  page.on('pageerror', (e) => feil.push(e.message))
  page.on('console', (m) => {
    if (m.type() === 'error' && !tillatt.some((s) => m.text().includes(`status of ${s}`))) feil.push(m.text())
  })
  return feil
}

/** Et kall mot API-et med sesjonen fra innloggingen. Gir status og JSON. */
export async function api_post(page: Page, sti: string, kropp: unknown): Promise<{ status: number; json: any }> {
  const svar = await page.request.post(sti, {
    headers: { 'X-Kontakter': '1', 'Content-Type': 'application/json' },
    data: kropp,
  })
  return { status: svar.status(), json: await svar.json().catch(() => null) }
}

export async function lag_firma(page: Page, navn: string): Promise<number> {
  const r = await api_post(page, 'api/firmaer', { navn })
  if (r.status !== 200) throw new Error(`api/firmaer ga ${r.status}: ${JSON.stringify(r.json)}`)
  return r.json.id
}

/** Lager en person med oppdiktet nummer i firmaet (eller et nytt firma), og gir id. */
export async function lag_person(page: Page, navn: string, firma_id?: number): Promise<{ id: number; firma_id: number; mobil: string }> {
  const firma = firma_id ?? (await lag_firma(page, `Firma for ${navn}`))
  for (let i = 0; i < 10; i++) {
    const mobil = nytt_nummer()
    const r = await api_post(page, 'api/personer', { navn, mobil, firma_id: firma })
    if (r.status === 200) return { id: r.json.id, firma_id: firma, mobil }
  }
  throw new Error('Fikk ikke laget personen')
}

export async function rolle_id(page: Page, slug: string): Promise<number> {
  const roller = await (await page.request.get('api/roller')).json()
  return roller.find((r: { slug: string }) => r.slug === slug).id
}

/** Gir rollen med API-et. */
export async function gi(page: Page, person_id: number, firma_id: number, slug: string, valg: string): Promise<number> {
  const r = await api_post(page, 'api/tildelinger', { person_id, firma_id, rolle_id: await rolle_id(page, slug), valg })
  if (r.status !== 200) throw new Error(`api/tildelinger ga ${r.status}: ${JSON.stringify(r.json)}`)
  return r.json.tildeling.id
}

/** Skuffen med tittelen (personkort, firmakort, «Gi adgang», «Ny person» eller «Ny rolle»). */
export function skuff(page: Page, tittel: string): Locator {
  return page.getByRole('dialog', { name: tittel })
}

/** Den siste meldingen nederst (toast). */
export function toast(page: Page): Locator {
  return page.locator('.toast').last()
}
