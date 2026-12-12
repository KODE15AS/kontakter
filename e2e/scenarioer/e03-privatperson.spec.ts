import { expect, test } from '@playwright/test'
import { nytt_nummer, samle_feil, skuff, toast } from './hjelp'

// «Gi adgang» for en ny privatperson: personen, firmaet i navnet og rollen i
// ett kall. Firmaet står i firmalista under privatpersoner.
test('e03-privatperson', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Kari Prøve ${Date.now()}`

  await page.goto('./#/personer')
  await page.getByRole('button', { name: 'Gi adgang' }).click()
  const gi = skuff(page, 'Gi adgang')
  await gi.getByRole('button', { name: '+ Ny person' }).click()
  await gi.getByLabel('Navn', { exact: true }).fill(navn)
  await gi.getByLabel('Mobil').fill(nytt_nummer())
  await gi.getByLabel('Firma').selectOption('privat')
  await gi.getByRole('radio', { name: 'Gjest' }).click()
  await page.screenshot({ path: '/prove-bilder/e03-gi-adgang.png', fullPage: true })
  await gi.getByRole('button', { name: '4 timer' }).click()

  await expect(toast(page)).toContainText(`Gjest gitt til ${navn}`)
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(page.locator('tr', { hasText: navn })).toContainText('Gjest')

  await page.goto('./#/firmaer')
  await page.getByLabel(/Vis privatpersoner/).check()
  await expect(page.getByRole('link', { name: navn })).toBeVisible()
  await page.screenshot({ path: '/prove-bilder/e03-privatperson.png', fullPage: true })
  expect(feil).toEqual([])
})
