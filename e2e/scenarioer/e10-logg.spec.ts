import { expect, test } from '@playwright/test'
import { samle_feil } from './hjelp'

// Steg 3 og 5: loggen viser hvem som gjorde hva, nyeste først.
test('e10-logg', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Loggfirma ${Date.now()}`

  await page.goto('./#/firmaer')
  await page.getByLabel('Navn', { exact: true }).fill(navn)
  await page.getByRole('button', { name: 'Nytt firma' }).click()
  await expect(page.getByRole('link', { name: navn })).toBeVisible()

  await page.goto('./#/logg')
  await expect(page.getByRole('heading', { name: 'Logg' })).toBeVisible()
  const forste = page.locator('tbody tr').first()
  await expect(forste).toContainText('Nettleser Admin')
  await expect(forste).toContainText('firma.opprettet')
  await expect(forste).toContainText('firma:')
  // Loggen har ikke firmanavnet.
  await expect(page.locator('tbody')).not.toContainText(navn)
  await page.screenshot({ path: '/prove-bilder/e10-logg.png', fullPage: true })
  expect(feil).toEqual([])
})
