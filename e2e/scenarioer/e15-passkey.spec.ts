import { expect, test } from '@playwright/test'
import { logg_inn_med_sms, samle_feil, toast } from './hjelp'

// Passkey krever https eller localhost, så dette scenarioet går gjennom
// videresendingen på http://localhost:8001 (global-oppsett.ts). Chrome får en
// virtuell autentikator i stedet for fingeravtrykk.
test.use({ storageState: { cookies: [], origins: [] }, baseURL: 'http://localhost:8001/' })

test('e15-passkey', async ({ page }) => {
  const feil = samle_feil(page)
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('WebAuthn.enable')
  await cdp.send('WebAuthn.addVirtualAuthenticator', {
    options: {
      protocol: 'ctap2',
      transport: 'internal',
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: true,
      automaticPresenceSimulation: true,
    },
  })

  // Første gang: kode på SMS, og så tilbudet om passkey.
  await page.goto('./')
  await expect(page.getByRole('button', { name: 'Logg inn med passkey' })).toBeVisible()
  await page.screenshot({ path: '/prove-bilder/e15-innlogging.png', fullPage: true })
  await logg_inn_med_sms(page, '40000004')
  const tilbud = page.getByRole('region', { name: 'Logg inn uten SMS' })
  await expect(tilbud).toBeVisible()
  await page.screenshot({ path: '/prove-bilder/e15-tilbud.png', fullPage: true })
  await tilbud.getByRole('button', { name: 'Legg til passkey' }).click()
  await expect(toast(page)).toContainText('Passkey er lagt til')
  await expect(tilbud).toBeHidden()

  // Min innlogging viser passkeyen.
  await page.getByRole('button', { name: /Passkey Admin/ }).click()
  const min = page.getByRole('dialog', { name: 'Min innlogging' })
  await expect(min.locator('li')).toHaveCount(1)
  await page.screenshot({ path: '/prove-bilder/e15-min-innlogging.png', fullPage: true })
  await min.getByRole('button', { name: 'Lukk' }).click()

  // Logg ut, og inn igjen med passkey: ingen SMS.
  await page.getByRole('button', { name: 'Logg ut' }).click()
  await page.getByRole('button', { name: 'Logg inn med passkey' }).click()
  await expect(page.getByRole('button', { name: 'Logg ut' })).toBeVisible()
  await expect(page.getByRole('button', { name: /Passkey Admin/ })).toBeVisible()
  await expect(page.getByRole('region', { name: 'Logg inn uten SMS' })).toBeHidden()
  const meg = await (await page.request.get('api/meg')).json()
  expect(meg.metode).toBe('passkey')
  expect(feil).toEqual([])
})
