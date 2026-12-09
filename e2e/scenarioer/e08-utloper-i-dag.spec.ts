import { expect, test } from '@playwright/test'
import { api_post, lag_person, samle_feil, sorg_for_gruppe } from './hjelp'

// Steg 4: personlista merker personen med adgang som løper ut i dag.
test('e08-utloper-i-dag', async ({ page }) => {
  const feil = samle_feil(page)
  await sorg_for_gruppe(page)
  const navn = `Utloper Idag ${Date.now()}`
  const id = await lag_person(page, navn, ['ansatt'])
  const r = await api_post(page, `api/personer/${id}/adgang`, { adgangsgruppe: 'port', valg: 'dag' })
  expect(r.status).toBe(200)

  await page.goto('./#/personer')
  await page.getByLabel('Utløper i dag').check()
  const rad = page.locator('tr', { hasText: navn })
  await expect(rad).toContainText(/Adgang utløper i dag kl\. \d{2}\.\d{2}/)
  await page.screenshot({ path: '/prove-bilder/e08-utloper-i-dag.png', fullPage: true })
  expect(feil).toEqual([])
})
