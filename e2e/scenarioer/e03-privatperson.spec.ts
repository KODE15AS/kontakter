import { expect, test } from '@playwright/test'
import { nytt_nummer, samle_feil } from './hjelp'

// Steg 3: ny person med «Privatperson» avkrysset. Firmaet med personens navn
// står i firmalista.
test('e03-privatperson', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Kari Prøve ${Date.now()}`

  await page.goto('./#/ny-person')
  await page.getByLabel('Navn', { exact: true }).fill(navn)
  await page.getByLabel('Mobil').fill(nytt_nummer())
  await page.getByLabel('Privatperson').check()
  await page.getByRole('button', { name: 'Lagre' }).click()
  await expect(page.getByRole('heading', { name: navn })).toBeVisible()

  await page.getByRole('link', { name: navn, exact: true }).first().click()
  await page.goto('./#/firmaer')
  await expect(page.getByRole('link', { name: navn })).toBeVisible()
  await page.screenshot({ path: '/prove-bilder/e03-privatperson.png', fullPage: true })
  expect(feil).toEqual([])
})
