import { expect, test } from '@playwright/test'
import { gi, lag_person, samle_feil } from './hjelp'

// Rollen som løper ut i dag: startsiden viser den, og personlista har et
// utvalg for den med gult merke.
test('e08-utloper-i-dag', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Utloper Idag ${Date.now()}`
  const p = await lag_person(page, navn)
  await gi(page, p.id, p.firma_id, 'gjest', '1t')

  await page.goto('./#/')
  const i_dag = page.locator('section', { has: page.getByRole('heading', { name: 'Utløper i dag' }) })
  await expect(i_dag).toContainText(navn)
  await page.screenshot({ path: '/prove-bilder/e08-start.png', fullPage: true })

  await page.goto('./#/personer')
  await page.getByRole('button', { name: 'Utløper i dag' }).click()
  const rad = page.locator('tr', { hasText: navn })
  await expect(rad.locator('.merke')).toHaveText('Utløper i dag')
  await expect(rad.locator('.merke')).toHaveClass(/gul/)

  // Søket filtrerer mens man skriver.
  await page.getByLabel('Søk i personer').fill(navn)
  await expect(page.locator('tbody tr')).toHaveCount(1)
  await page.screenshot({ path: '/prove-bilder/e08-utloper-i-dag.png', fullPage: true })

  // På mobil: personkortet fyller skjermen.
  await page.setViewportSize({ width: 390, height: 844 })
  await page.locator('tbody tr', { hasText: navn }).click()
  await expect(page.getByRole('dialog', { name: navn })).toBeVisible()
  await page.screenshot({ path: '/prove-bilder/e08-mobil.png' })
  expect(feil).toEqual([])
})
