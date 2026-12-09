import { expect, test } from '@playwright/test'

// Steg 1: innloggingsvisningen vises, med logoen for kode15.app.
test('e01-innlogging', async ({ page }) => {
  const feil: string[] = []
  page.on('pageerror', (e) => feil.push(e.message))
  page.on('console', (m) => {
    if (m.type() === 'error') feil.push(m.text())
  })

  await page.goto('./')
  await expect(page.getByRole('heading', { name: 'Kontakter' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Logg inn' })).toBeVisible()

  const logo = page.locator('img.logo')
  await expect(logo).toBeVisible()
  expect(await logo.evaluate((i: HTMLImageElement) => i.naturalWidth)).toBeGreaterThan(0)
  expect(await logo.getAttribute('src')).toBe('kode15-app-logo.png')

  await page.screenshot({ path: '/prove-bilder/e01-innlogging.png', fullPage: true })
  expect(feil).toEqual([])
})
