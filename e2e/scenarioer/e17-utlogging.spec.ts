import { expect, test } from '@playwright/test'
import { logg_inn_med_sms, samle_feil, toast } from './hjelp'

// Innstillingen for hvor ofte tjenestene spør, og «Logg ut alle enheter».
// Egen admin, så utloggingen ikke tar sesjonen de andre scenarioene bruker.
test.use({ storageState: { cookies: [], origins: [] } })

test('e17-utlogging', async ({ page }) => {
  const feil = samle_feil(page)
  await page.goto('./')
  await logg_inn_med_sms(page, '40000006')
  await expect(page.getByRole('button', { name: 'Logg ut' })).toBeVisible()

  await page.goto('./#/tilgang/innstillinger')
  const minutter = page.getByLabel('Minutter (1–60)')
  await expect(minutter).toHaveValue('5')
  await minutter.fill('3')
  await page.getByRole('button', { name: 'Lagre' }).click()
  await expect(toast(page)).toContainText('Innstillingen er lagret')
  await page.screenshot({ path: '/prove-bilder/e17-innstillinger.png', fullPage: true })
  await minutter.fill('5')
  await page.getByRole('button', { name: 'Lagre' }).click()

  await page.getByRole('button', { name: /Utlogging Admin/ }).click()
  const min = page.getByRole('dialog', { name: 'Min innlogging' })
  await min.getByRole('button', { name: 'Logg ut alle enheter' }).click()
  await page.screenshot({ path: '/prove-bilder/e17-logg-ut-alle.png', fullPage: true })
  await min.getByRole('button', { name: 'Ja, logg ut overalt' }).click()
  await expect(page.getByRole('heading', { name: 'Logg inn' })).toBeVisible()
  const meg = await (await page.request.get('api/meg')).json()
  expect(meg.innlogget).toBe(false)
  expect(feil).toEqual([])
})
