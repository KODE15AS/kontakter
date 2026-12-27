import { expect, test } from '@playwright/test'
import { samle_feil, skuff } from './hjelp'

// Flisen «Passkey» på «I dag»: pekeren over viser de tre stegene, og et
// trykk åpner skuffen med hele forklaringen og veien til «Min innlogging».
test('e19-passkey-flis', async ({ page }) => {
  const feil = samle_feil(page)
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.goto('./#/')

  const flis = page.getByRole('link', { name: /Passkey/ })
  await expect(flis).toBeVisible()
  await expect(flis).toContainText('05')
  const mer = page.locator('.passkey-flis .mer')
  await expect(mer).toBeHidden()
  await page.screenshot({ path: '/prove-bilder/e19-flis.png' })

  await flis.hover()
  await expect(mer).toBeVisible()
  await expect(mer).toContainText('Enheten din signerer')
  // Midt i runden, mens det signerte svaret er på vei tilbake.
  await page.waitForTimeout(3600)
  await page.screenshot({ path: '/prove-bilder/e19-flis-hover.png' })

  await flis.click()
  const forklaring = skuff(page, 'Slik virker passkey')
  await expect(forklaring.getByRole('img', { name: /signerer en utfordring fra Kontakter/ })).toBeVisible()
  await expect(forklaring.getByRole('heading', { name: 'Mistet enhet' })).toBeVisible()
  await expect(forklaring).toContainText('gjelder en bekreftelse i 15 minutter')
  await page.waitForTimeout(5200)
  await page.screenshot({ path: '/prove-bilder/e19-flis-skuff.png' })

  await forklaring.getByRole('button', { name: 'Åpne Min innlogging' }).click()
  await expect(skuff(page, 'Min innlogging')).toBeVisible()
  await expect(forklaring).toHaveCount(0)
  expect(feil).toEqual([])
})
