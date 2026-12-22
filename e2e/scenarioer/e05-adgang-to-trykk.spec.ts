import { expect, test } from '@playwright/test'
import { lag_person, samle_feil, skuff, toast } from './hjelp'

// Fra personkortet: «Redigere» i boksen «Roller», rolle og «1 time». Personen
// og firmaet er valgt fra før. Rollen vises med «utløper om 59 minutter» og et gult merke.
test('e05-adgang-to-trykk', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Tretrykk ${Date.now()}`
  const p = await lag_person(page, navn)

  await page.goto(`./#/personer/${p.id}`)
  const kort = skuff(page, navn)
  await kort.locator('section', { hasText: 'Roller' }).getByRole('button', { name: 'Redigere' }).click()
  const gi = skuff(page, 'Ny rolle')
  await expect(gi.getByText(navn, { exact: true })).toBeVisible()
  await gi.getByRole('radio', { name: 'Gjest' }).click()
  await gi.getByRole('button', { name: '1 time' }).click()

  await expect(toast(page)).toContainText(`Gjest gitt til ${navn}`)
  const rolle = kort.locator('li.tildeling').first()
  await expect(rolle).toContainText(/utløper om (59|60) minutter/)
  await expect(rolle.locator('.merke')).toHaveText('Utløper snart')
  await expect(rolle.locator('.merke')).toHaveClass(/gul/)
  await page.screenshot({ path: '/prove-bilder/e05-adgang-to-trykk.png', fullPage: true })
  expect(feil).toEqual([])
})
