import { expect, test } from '@playwright/test'
import { lag_person, samle_feil, skuff } from './hjelp'

// En rolle som krever sluttid (gjest): «Uten sluttid» er ikke å velge, og
// ingen tid er forvalgt. For ansatt er «Uten sluttid» forvalgt.
test('e07-gjest', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Gjest ${Date.now()}`
  const p = await lag_person(page, navn)

  await page.goto(`./#/personer/${p.id}`)
  await skuff(page, navn).getByRole('button', { name: 'Redigere' }).click()
  await expect(skuff(page, navn).getByRole('button', { name: 'Gi adgang' })).toHaveCount(0)
  const gi = skuff(page, 'Ny rolle')
  await gi.getByRole('radio', { name: 'Gjest' }).click()
  await expect(gi.getByRole('button', { name: '1 time' })).toBeVisible()
  await expect(gi.getByRole('button', { name: 'Uten sluttid' })).toHaveCount(0)
  await expect(gi.locator('.hurtigvalg .k15-btn-primary')).toHaveCount(0)
  await expect(gi.getByText('Gjest må ha en sluttid.')).toBeVisible()
  await page.screenshot({ path: '/prove-bilder/e07-gjest.png', fullPage: true })

  await gi.getByRole('radio', { name: 'Ansatt' }).click()
  await expect(gi.locator('.hurtigvalg .k15-btn-primary')).toHaveText('Uten sluttid')
  expect(feil).toEqual([])
})
