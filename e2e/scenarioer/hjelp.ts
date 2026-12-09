import type { Page } from '@playwright/test'

/** Et oppdiktet nummer som er nytt for hver kjøring: 4001xxxx. */
export function nytt_nummer(): string {
  return '4001' + String(Math.floor(Math.random() * 1e8)).padStart(8, '0').slice(-4) + ''
}

export function samle_feil(page: Page): string[] {
  const feil: string[] = []
  page.on('pageerror', (e) => feil.push(e.message))
  page.on('console', (m) => {
    // 400 er forventet i scenarioer som prøver feil; resten er ikke det.
    if (m.type() === 'error' && !m.text().includes('400')) feil.push(m.text())
  })
  return feil
}

/** Et kall mot API-et med sesjonen fra innloggingen. Gir svaret som JSON. */
export async function api_post(page: Page, sti: string, kropp: unknown): Promise<any> {
  const svar = await page.request.post(sti, {
    headers: { 'X-Kontakter': '1', 'Content-Type': 'application/json' },
    data: kropp,
  })
  return { status: svar.status(), json: await svar.json().catch(() => null) }
}

/** Sørger for adgangsgruppen `port`. Finnes den alt, er det greit. */
export async function sorg_for_gruppe(page: Page): Promise<void> {
  await api_post(page, 'api/adgangsgrupper', { slug: 'port', navn: 'Port' })
}

/** Lager en person med oppdiktet nummer, og gir id. */
export async function lag_person(page: Page, navn: string, roller: string[]): Promise<number> {
  for (let i = 0; i < 10; i++) {
    const r = await api_post(page, 'api/personer', {
      navn,
      mobil: nytt_nummer(),
      privatperson: true,
      roller,
    })
    if (r.status === 200) return r.json.id
  }
  throw new Error('Fikk ikke laget personen')
}
