import { expect, test } from '@playwright/test'
import { api_post, samle_feil, toast } from './hjelp'

// Rollene «Super admin» og «Firma-admin» kan få rettigheter hos andre
// Drengir (Jørn 29.12.2026). Kontakters egne står fast i begge.
test('e20-super-admin-rettigheter', async ({ page }) => {
  const feil = samle_feil(page)
  const slug = `bruk-${Date.now()}`
  const ny = await api_post(page, 'api/rettigheter', { drengr: 'cad', slug, navn: 'Bruke CAD' })
  expect(ny.status).toBe(200)

  await page.goto('./#/tilgang')
  const rad = page.locator('tr.klikk', { hasText: 'super-admin' })
  const skjema = page.locator('form.rolleskjema')
  await rad.click()
  await expect(skjema.getByText('Rettighetene til Kontakter er faste for denne rollen')).toBeVisible()
  const alt = skjema.getByRole('checkbox', { name: /kontakter:alt/ })
  await expect(alt).toBeChecked()
  await expect(alt).toBeDisabled()
  await expect(skjema.getByRole('checkbox', { name: /kontakter:eget-firma/ })).toBeDisabled()

  // En rettighet hos en annen Drengr kan krysses av.
  const cad = skjema.getByRole('checkbox', { name: new RegExp(`cad:${slug}`) })
  await expect(cad).toBeEnabled()
  await cad.check()
  await page.screenshot({ path: '/prove-bilder/e20-super-admin.png', fullPage: true })
  await skjema.getByRole('button', { name: 'Lagre' }).click()
  await expect(toast(page)).toContainText('Rollen er lagret')
  await expect(rad).toContainText(`cad:${slug}`)
  await expect(rad).toContainText('kontakter:alt')
  // Fortsatt super admin: Tilgangsstyring svarer etter en ny lasting.
  await page.reload()
  await expect(rad).toContainText(`cad:${slug}`)

  // «Firma-admin» på samme måte: kontakter:eget-firma står, resten kan krysses av.
  const firma_rad = page.locator('tr.klikk', { hasText: 'firma-admin' })
  await firma_rad.click()
  const eget = skjema.getByRole('checkbox', { name: /kontakter:eget-firma/ })
  await expect(eget).toBeChecked()
  await expect(eget).toBeDisabled()
  await expect(skjema.getByRole('checkbox', { name: /kontakter:alt/ })).toHaveCount(0)
  await skjema.getByRole('checkbox', { name: new RegExp(`cad:${slug}`) }).check()
  await page.screenshot({ path: '/prove-bilder/e20-firma-admin.png', fullPage: true })
  await skjema.getByRole('button', { name: 'Lagre' }).click()
  await expect(skjema).toHaveCount(0)
  await expect(firma_rad).toContainText(`cad:${slug}`)
  await firma_rad.click()
  await skjema.getByRole('checkbox', { name: new RegExp(`cad:${slug}`) }).uncheck()
  await skjema.getByRole('button', { name: 'Lagre' }).click()
  await expect(skjema).toHaveCount(0)
  await expect(firma_rad).not.toContainText(`cad:${slug}`)
  await expect(firma_rad).toContainText('kontakter:eget-firma')

  // Og den tas ut igjen.
  await rad.click()
  await skjema.getByRole('checkbox', { name: new RegExp(`cad:${slug}`) }).uncheck()
  await skjema.getByRole('button', { name: 'Lagre' }).click()
  await expect(skjema).toHaveCount(0)
  await expect(rad).not.toContainText(`cad:${slug}`)
  await expect(rad).toContainText('kontakter:alt')
  expect(feil).toEqual([])
})
