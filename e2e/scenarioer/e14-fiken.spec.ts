import { expect, test } from '@playwright/test'
import { samle_feil, toast } from './hjelp'

// Synk med liksom-Regnskapssjef: kontaktene fra Fiken blir firmaer og
// personer i Kontakter, og firmaene merkes «I Fiken».
test('e14-fiken', async ({ page }) => {
  const feil = samle_feil(page)

  await page.goto('./#/varsler')
  await expect(page.getByRole('heading', { name: 'Varsler' })).toBeVisible()
  await page.getByRole('button', { name: 'Synk med Fiken nå' }).click()
  await expect(toast(page)).toContainText('Synket med Fiken')
  await page.screenshot({ path: '/prove-bilder/e14-varsler.png', fullPage: true })

  await page.goto('./#/firmaer')
  const rad = page.locator('tr', { hasText: 'Fjordlys Design AS' })
  await expect(rad.locator('.merke')).toHaveText('I Fiken')
  await page.goto('./#/personer')
  await page.getByLabel('Søk i personer').fill('Kari Fjord')
  await expect(page.locator('tbody tr', { hasText: 'Kari Fjord' })).toHaveCount(1)
  await page.screenshot({ path: '/prove-bilder/e14-fiken.png', fullPage: true })
  expect(feil).toEqual([])
})
