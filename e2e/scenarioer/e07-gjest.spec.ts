import { expect, test } from '@playwright/test'
import { lag_person, samle_feil, sorg_for_gruppe } from './hjelp'

// Steg 4: for en gjest er «Uten sluttid» ikke å velge, og ingen tid er forvalgt.
test('e07-gjest', async ({ page }) => {
  const feil = samle_feil(page)
  await sorg_for_gruppe(page)
  const id = await lag_person(page, `Gjest ${Date.now()}`, ['gjest'])

  await page.goto(`./#/personer/${id}`)
  await page.getByRole('button', { name: 'Gi adgang' }).click()
  await expect(page.getByRole('button', { name: '1 time' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Uten sluttid' })).toHaveCount(0)
  await expect(page.locator('.hurtigvalg .k15-btn-primary')).toHaveCount(0)
  await page.screenshot({ path: '/prove-bilder/e07-gjest.png', fullPage: true })
  expect(feil).toEqual([])
})
