import { readFileSync } from 'node:fs'
import { expect, test } from '@playwright/test'

const LOGG = '/prove-bilder/kontakter-prove.log'

function koder(): string[] {
  try {
    return readFileSync(LOGG, 'utf8')
      .split('\n')
      .filter((l) => l.includes('Engangskode for person'))
  } catch {
    return []
  }
}

// e01 starter uten sesjon og logger inn selv.
test.use({ storageState: { cookies: [], origins: [] } })

// Steg 1 og 2: innloggingen vises med logoen for kode15.app, og admin logger
// inn med mobil og kode (leses fra loggen til prøveutgaven).
test('e01-innlogging', async ({ page }) => {
  const feil: string[] = []
  page.on('pageerror', (e) => feil.push(e.message))
  page.on('console', (m) => {
    // 401 fra api/meg før innlogging er forventet.
    if (m.type() === 'error' && !m.text().includes('401')) feil.push(m.text())
  })

  await page.goto('./')
  await expect(page.getByRole('heading', { name: 'Kontakter' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Logg inn' })).toBeVisible()

  const logo = page.locator('img.logo')
  await expect(logo).toBeVisible()
  expect(await logo.evaluate((i: HTMLImageElement) => i.naturalWidth)).toBeGreaterThan(0)
  expect(await logo.getAttribute('src')).toBe('kode15-app-logo.png')
  await page.screenshot({ path: '/prove-bilder/e01-innlogging-start.png', fullPage: true })

  // Feil kode gir feil i klartekst.
  const for_ = koder().length
  await page.getByLabel('Mobilnummer').fill('400 00 002')
  await page.getByRole('button', { name: 'Send kode' }).click()
  await expect(page.getByLabel('Kode fra SMS')).toBeVisible()
  await expect.poll(() => koder().length, { timeout: 15000 }).toBeGreaterThan(for_)
  const kode = koder().at(-1)!.split(': ').at(-1)!.trim()
  expect(kode).toMatch(/^\d{6}$/)

  const feil_kode = kode === '000000' ? '000001' : '000000'
  await page.getByLabel('Kode fra SMS').fill(feil_kode)
  await page.getByRole('button', { name: 'Logg inn' }).click()
  await expect(page.getByRole('alert')).toHaveText('Koden er feil eller utløpt')

  await page.getByLabel('Kode fra SMS').fill(kode)
  await page.getByRole('button', { name: 'Logg inn' }).click()
  await expect(page.getByRole('heading', { name: 'Personer' })).toBeVisible()
  await expect(page.locator('.bruker')).toHaveText('Nettleser Admin')
  await page.screenshot({ path: '/prove-bilder/e01-innlogging.png', fullPage: true })

  // Logg ut tar oss tilbake til innloggingen.
  await page.getByRole('button', { name: 'Logg ut' }).click()
  await expect(page.getByRole('heading', { name: 'Logg inn' })).toBeVisible()
  expect(feil).toEqual([])
})
