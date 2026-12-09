import { expect, test } from '@playwright/test'
import { lag_person, samle_feil, sorg_for_gruppe } from './hjelp'

// Steg 4: «Gi adgang», så «1 time». Raden viser «utløper om 59 minutter».
test('e05-adgang-to-trykk', async ({ page }) => {
  const feil = samle_feil(page)
  await sorg_for_gruppe(page)
  const id = await lag_person(page, `Adgang Ansatt ${Date.now()}`, ['ansatt'])

  await page.goto(`./#/personer/${id}`)
  await page.getByRole('button', { name: 'Gi adgang' }).click() // trykk 1
  await page.getByRole('button', { name: '1 time' }).click() // trykk 2
  await expect(page.locator('li.adgang-rad')).toContainText(/utløper om (59|60) minutter/)
  await page.screenshot({ path: '/prove-bilder/e05-adgang-to-trykk.png', fullPage: true })
  expect(feil).toEqual([])
})
