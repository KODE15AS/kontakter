import type { Page } from '@playwright/test'

/** Et oppdiktet nummer som er nytt for hver kjøring: 4001xxxx. */
export function nytt_nummer(): string {
  return '4001' + String(Date.now()).slice(-4)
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
