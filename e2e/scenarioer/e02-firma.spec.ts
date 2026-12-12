import { expect, test } from '@playwright/test'
import { samle_feil, skuff, toast } from './hjelp'

// Nytt firma, firmakortet i skuffen, rediger og deaktiver.
test('e02-firma', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Firma ${Date.now()}`
  const nytt_navn = `${navn} endret`

  await page.goto('./#/firmaer')
  await expect(page.getByRole('heading', { name: 'Firmaer' })).toBeVisible()
  await page.getByRole('button', { name: 'Nytt firma' }).click()
  await page.getByLabel('Navn', { exact: true }).fill(navn)
  await page.getByLabel('Organisasjonsnummer (valgfritt)').fill(String(Date.now()).slice(-9))
  await page.getByRole('button', { name: 'Lag firmaet' }).click()
  await expect(toast(page)).toContainText(`${navn} er laget`)

  // Firmakortet åpner seg i skuffen, og lista står bak.
  const kort = skuff(page, navn)
  await expect(kort).toBeVisible()
  await expect(page.getByRole('link', { name: navn })).toBeVisible()
  await expect(page.locator('.k15-smuler')).toContainText('Firmakort')
  await page.screenshot({ path: '/prove-bilder/e02-firmakort.png', fullPage: true })

  await kort.getByRole('button', { name: 'Rediger' }).click()
  await kort.getByLabel('Navn', { exact: true }).fill(nytt_navn)
  await kort.getByRole('button', { name: 'Lagre' }).click()
  await expect(skuff(page, nytt_navn)).toBeVisible()

  await skuff(page, nytt_navn).getByRole('button', { name: 'Deaktiver firmaet' }).click()
  await expect(skuff(page, nytt_navn).locator('.merke').first()).toHaveText('Deaktivert')

  // Esc lukker skuffen.
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(page).toHaveURL(/#\/firmaer$/)
  await page.screenshot({ path: '/prove-bilder/e02-firma.png', fullPage: true })
  expect(feil).toEqual([])
})
