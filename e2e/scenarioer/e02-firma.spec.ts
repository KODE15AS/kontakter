import { expect, test } from '@playwright/test'
import { samle_feil } from './hjelp'

// Steg 3: nytt firma, rediger, deaktiver.
test('e02-firma', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Firma ${Date.now()}`
  const nytt_navn = `${navn} endret`

  await page.goto('./#/firmaer')
  await expect(page.getByRole('heading', { name: 'Firmaer' })).toBeVisible()
  await page.getByLabel('Navn', { exact: true }).fill(navn)
  await page.getByLabel('Organisasjonsnummer (valgfritt)').fill(String(Date.now()).slice(-9))
  await page.getByRole('button', { name: 'Nytt firma' }).click()
  await expect(page.getByRole('link', { name: navn })).toBeVisible()

  await page.getByRole('link', { name: navn }).click()
  await page.getByLabel('Navn', { exact: true }).fill(nytt_navn)
  await page.getByRole('button', { name: 'Lagre' }).click()
  await expect(page.getByRole('heading', { name: nytt_navn })).toBeVisible()

  await page.getByRole('button', { name: 'Deaktiver' }).click()
  await expect(page.getByRole('heading', { name: `${nytt_navn} (inaktiv)` })).toBeVisible()
  await page.screenshot({ path: '/prove-bilder/e02-firma.png', fullPage: true })
  expect(feil).toEqual([])
})
