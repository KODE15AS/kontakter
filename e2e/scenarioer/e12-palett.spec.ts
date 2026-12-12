import { expect, test } from '@playwright/test'
import { lag_person, samle_feil, skuff } from './hjelp'

// Ctrl+K: søk etter en person og trykk Enter. Personkortet åpner seg.
test('e12-palett', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Palett Person ${Date.now()}`
  const p = await lag_person(page, navn)

  await page.goto('./#/')
  await expect(page.getByRole('heading', { name: /, Nettleser$/ })).toBeVisible()
  await page.keyboard.press('Control+k')
  const palett = page.getByRole('dialog', { name: 'Søk og gå til' })
  await expect(palett).toBeVisible()
  await palett.getByLabel('Søk', { exact: true }).fill(navn)
  await expect(palett.getByRole('option').first()).toContainText(navn)
  await page.screenshot({ path: '/prove-bilder/e12-palett.png', fullPage: true })
  await page.keyboard.press('Enter')

  await expect(skuff(page, navn)).toBeVisible()
  await expect(page).toHaveURL(new RegExp(`#/personer/${p.id}$`))

  // Mobilnummeret finner også personen, med mellomrom.
  await page.keyboard.press('Escape')
  await page.keyboard.press('Control+k')
  await palett.getByLabel('Søk', { exact: true }).fill(`${p.mobil.slice(0, 3)} ${p.mobil.slice(3)}`)
  await expect(palett.getByRole('option', { name: new RegExp(navn) })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(palett).toHaveCount(0)
  expect(feil).toEqual([])
})
