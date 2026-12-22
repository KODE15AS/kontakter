import { expect, test } from '@playwright/test'
import { samle_feil, toast } from './hjelp'

// Super admin: ny rolle med sluttid og katalogen over rettigheter, som
// forvaltes i Kontakter. Gruppene er fjernet (21.12.2026).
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

  await expect(page.getByRole('tab', { name: /Grupper/ })).toHaveCount(0)

  await page.getByRole('tab', { name: /Rettigheter/ }).click()
  await expect(page.getByText('kontakter:alt')).toBeVisible()
  const slug = `port-${Date.now()}`
  await page.getByRole('button', { name: 'Ny rettighet', exact: true }).click()
  // Lagre er stengt til Drengr, type og navn er fylt ut, og det fulle navnet vises.
  await expect(page.getByRole('button', { name: 'Lagre' })).toBeDisabled()
  await page.getByLabel('Drengr', { exact: true }).fill('nokkel')
  await page.getByLabel('Type', { exact: true }).fill('To ord')
  await expect(page.getByText('Bare små bokstaver (a–z), tall og bindestrek')).toBeVisible()
  await page.getByLabel('Type', { exact: true }).fill(slug)
  await expect(page.getByText(`Rettigheten blir nokkel:${slug}`)).toBeVisible()
  await page.getByLabel('Navn', { exact: true }).fill('Prøveporten')
  await page.screenshot({ path: '/prove-bilder/e13-ny-rettighet.png', fullPage: true })
  await page.getByRole('button', { name: 'Lagre' }).click()
  await expect(toast(page)).toContainText(`Rettigheten nokkel:${slug} er laget`)
  await expect(page.getByText(`nokkel:${slug}`, { exact: true })).toBeVisible()
  await page.screenshot({ path: '/prove-bilder/e13-rettigheter.png', fullPage: true })

  // En rettighet til på samme Drengr: knappen fyller ut Drengr'en, og et navn
  // som finnes, stenger Lagre.
  await page.getByRole('button', { name: 'Ny rettighet for nokkel' }).click()
  await expect(page.getByLabel('Drengr', { exact: true })).toHaveValue('nokkel')
  await page.getByLabel('Type', { exact: true }).fill(slug)
  await page.getByLabel('Navn', { exact: true }).fill('En gang til')
  await expect(page.getByText(`Rettigheten nokkel:${slug} finnes alt.`)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Lagre' })).toBeDisabled()
  expect(feil).toEqual([])
})
