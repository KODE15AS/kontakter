import { expect, test } from '@playwright/test'
import { samle_feil, toast } from './hjelp'

// Super admin: ny rolle med sluttid, gruppene og rettighetene Drengene har
// meldt inn.
test('e13-tilgang', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Prøverolle ${Date.now()}`

  await page.goto('./#/tilgang')
  await expect(page.getByRole('heading', { name: 'Tilgangsstyring' })).toBeVisible()
  await expect(page.getByRole('tab', { name: /Roller/ })).toHaveAttribute('aria-selected', 'true')
  await page.getByRole('button', { name: 'Ny rolle' }).click()
  await page.getByLabel('Navn', { exact: true }).fill(navn)
  await page.getByLabel('Krever sluttid').check()
  await page.getByRole('button', { name: 'Lagre' }).click()
  await expect(toast(page)).toContainText(`Rollen ${navn} er laget`)
  const rad = page.locator('tr', { hasText: navn })
  await expect(rad).toContainText('sluttid')
  await page.screenshot({ path: '/prove-bilder/e13-roller.png', fullPage: true })

  await page.getByRole('tab', { name: /Grupper/ }).click()
  await expect(page.getByRole('heading', { name: 'KODE15', exact: true })).toBeVisible()
  await page.screenshot({ path: '/prove-bilder/e13-grupper.png', fullPage: true })

  await page.getByRole('tab', { name: /Rettigheter/ }).click()
  await expect(page.getByText('kontakter:alt')).toBeVisible()
  await page.screenshot({ path: '/prove-bilder/e13-rettigheter.png', fullPage: true })
  expect(feil).toEqual([])
})
