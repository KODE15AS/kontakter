import { expect, test } from '@playwright/test'
import { lag_firma, samle_feil } from './hjelp'

// Loggen viser hvem som gjorde hva, nyeste først, og aldri navnet det gjelder.
test('e10-logg', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Loggfirma ${Date.now()}`
  const id = await lag_firma(page, navn)

  await page.goto('./#/logg')
  await expect(page.getByRole('heading', { name: 'Logg' })).toBeVisible()
  const forste = page.locator('tbody tr').first()
  await expect(forste).toContainText('Nettleser Admin')
  await expect(forste).toContainText('Firma laget')
  await expect(forste.getByRole('link', { name: `firma:${id}` })).toBeVisible()
  await expect(page.locator('tbody')).not.toContainText(navn)

  // Lenken åpner firmakortet.
  await forste.getByRole('link', { name: `firma:${id}` }).click()
  await expect(page.getByRole('dialog', { name: navn })).toBeVisible()
  await page.screenshot({ path: '/prove-bilder/e10-logg.png', fullPage: true })
  expect(feil).toEqual([])
})
