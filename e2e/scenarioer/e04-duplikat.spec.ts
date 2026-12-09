import { expect, test } from '@playwright/test'
import { nytt_nummer, samle_feil } from './hjelp'

// Steg 3: samme mobil på en ny person. Meldingen står ved feltet.
test('e04-duplikat', async ({ page }) => {
  const feil = samle_feil(page)
  const mobil = nytt_nummer()

  for (const navn of ['Første Person', 'Andre Person']) {
    await page.goto('./#/ny-person')
    await page.getByLabel('Navn', { exact: true }).fill(navn)
    await page.getByLabel('Mobil').fill(mobil)
    await page.getByLabel('Privatperson').check()
    await page.getByRole('button', { name: 'Lagre' }).click()
    if (navn === 'Første Person') {
      await expect(page.getByRole('heading', { name: navn })).toBeVisible()
    }
  }

  const melding = page.getByRole('alert')
  await expect(melding).toHaveText('Mobilnummeret er alt registrert på en annen person')
  // Meldingen står rett under mobilfeltet.
  const felt = page.getByLabel('Mobil')
  const under = felt.locator('xpath=following-sibling::*[1]')
  await expect(under).toHaveText('Mobilnummeret er alt registrert på en annen person')
  await page.screenshot({ path: '/prove-bilder/e04-duplikat.png', fullPage: true })
  expect(feil).toEqual([])
})
