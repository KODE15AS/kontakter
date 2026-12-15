import { readFileSync } from 'node:fs'
import { expect, test, type ConsoleMessage, type Response } from '@playwright/test'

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
//
// Ingen feil i nettleseren: hver konsollfeil og hvert svar med status 4xx/5xx
// feiler scenarioet. Det eneste unntaket er den bevisst feile koden: ett
// svar 401 fra api/innlogging, og konsollmeldingen nettleseren skriver om det.
test('e01-innlogging', async ({ page }) => {
  let venter_feil_kode = false
  let feil_kode_svar = 0
  const feil: string[] = []

  const er_innlogging = (url: string) => new URL(url).pathname.endsWith('/api/innlogging')

  page.on('pageerror', (e) => feil.push(`Feil på siden: ${e.message}`))
  page.on('response', (r: Response) => {
    if (r.status() < 400) return
    if (venter_feil_kode && r.status() === 401 && r.request().method() === 'POST' && er_innlogging(r.url())) {
      feil_kode_svar++
      return
    }
    feil.push(`Svar ${r.status()}: ${r.request().method()} ${r.url()}`)
  })
  page.on('console', (m: ConsoleMessage) => {
    if (m.type() !== 'error') return
    const url = m.location().url ?? ''
    if (venter_feil_kode && m.text().includes('status of 401') && url && er_innlogging(url)) return
    feil.push(`Feil i konsollen: ${m.text()} (${url})`)
  })

  // Flaten spør api/meg før innlogging. Svaret er 200 med innlogget: false.
  const meg = page.waitForResponse((r) => new URL(r.url()).pathname.endsWith('/api/meg'))
  await page.goto('./')
  const meg_svar = await meg
  expect(meg_svar.status()).toBe(200)
  expect(await meg_svar.json()).toMatchObject({ innlogget: false })

  await expect(page.getByRole('heading', { name: 'Kontakter' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Logg inn' })).toBeVisible()

  // To logoer: hovedlogoen til kode15.no og domenelogoen til kode15.app.
  const logoer = page.locator('.topplinje a.logolenke')
  await expect(logoer).toHaveCount(2)
  for (const [i, src, href] of [
    [0, 'kode15-logo.png', 'https://kode15.no'],
    [1, 'kode15-app-logo.png', 'https://kode15.app'],
  ] as const) {
    const logo = logoer.nth(i).locator('img.logo')
    await expect(logo).toBeVisible()
    expect(await logo.evaluate((b: HTMLImageElement) => b.naturalWidth)).toBeGreaterThan(0)
    expect(await logo.getAttribute('src')).toBe(src)
    expect(await logoer.nth(i).getAttribute('href')).toBe(href)
  }
  // Brødsmulene begynner med gaffelen: to veier hit.
  await expect(page.locator('.k15-smuler .gaffel a')).toHaveText(['kode15.no', 'kode15.app'])
  await page.waitForLoadState('networkidle')
  // Innloggingssiden før innlogging: ingen feil.
  expect(feil).toEqual([])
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
  venter_feil_kode = true
  await page.getByRole('button', { name: 'Logg inn' }).click()
  await expect(page.getByRole('alert')).toHaveText('Koden er feil eller utløpt')
  await page.waitForLoadState('networkidle')
  venter_feil_kode = false
  expect(feil_kode_svar).toBe(1)
  expect(feil).toEqual([])

  await page.getByLabel('Kode fra SMS').fill(kode)
  await page.getByRole('button', { name: 'Logg inn' }).click()
  // Startsiden «I dag» med menyen. Super admin ser tilgangsstyringen.
  await expect(page.getByRole('heading', { name: /, Nettleser$/ })).toBeVisible()
  await expect(page.getByRole('navigation', { name: 'Hovedmeny' }).getByRole('link', { name: 'Tilgangsstyring' })).toBeVisible()
  await expect(page.locator('.bruker')).toHaveText('Nettleser Admin · super admin')
  await page.waitForLoadState('networkidle')
  expect(feil).toEqual([])
  await page.screenshot({ path: '/prove-bilder/e01-innlogging.png', fullPage: true })

  // Logg ut tar oss tilbake til innloggingen.
  await page.getByRole('button', { name: 'Logg ut' }).click()
  await expect(page.getByRole('heading', { name: 'Logg inn' })).toBeVisible()

  // En ny lasting etter utloggingen gir heller ingen feil.
  await page.reload()
  await expect(page.getByRole('heading', { name: 'Logg inn' })).toBeVisible()
  await page.waitForLoadState('networkidle')
  expect(feil).toEqual([])
})
