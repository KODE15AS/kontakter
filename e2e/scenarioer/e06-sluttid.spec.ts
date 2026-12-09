import { expect, test } from '@playwright/test'
import { lag_person, samle_feil, sorg_for_gruppe } from './hjelp'

// Steg 4: uten sluttid, egen tid 45 minutter fram, forleng med 4 timer og
// «Avslutt nå» som gir en grå rad med «utløpt».
test('e06-sluttid', async ({ page }) => {
  const feil = samle_feil(page)
  await sorg_for_gruppe(page)
  const id = await lag_person(page, `Sluttid Ansatt ${Date.now()}`, ['ansatt'])
  const rad = page.locator('li.adgang-rad')

  await page.goto(`./#/personer/${id}`)
  await page.getByRole('button', { name: 'Gi adgang' }).click()
  await page.getByRole('button', { name: 'Uten sluttid' }).click()
  await expect(rad).toContainText('uten sluttid')

  // Egen dato og klokkeslett, 45 minutter fram (nettleserens egen sone).
  const om45 = await page.evaluate(() => {
    const d = new Date(Date.now() + 45 * 60000)
    const p = (n: number) => String(n).padStart(2, '0')
    return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}`
  })
  await page.getByRole('button', { name: 'Gi adgang' }).click()
  await page.getByRole('button', { name: 'Velg dato og klokkeslett' }).click()
  await page.getByLabel('Dato og klokkeslett').fill(om45)
  await page.getByRole('button', { name: 'Bruk tiden' }).click()
  await expect(rad).toContainText(/utløper om (44|45) minutter/)

  // Forleng med 4 timer: formen «utløper DD.MM. kl. HH.MM».
  await page.getByRole('button', { name: 'Forleng' }).click()
  await page.getByRole('button', { name: '4 timer' }).click()
  await expect(rad).toContainText(/utløper \d{2}\.\d{2}\. kl\. \d{2}\.\d{2}/)
  await page.screenshot({ path: '/prove-bilder/e06-sluttid-forlenget.png', fullPage: true })

  // Avslutt nå: grå rad med «utløpt».
  await page.getByRole('button', { name: 'Avslutt nå' }).click()
  await expect(rad).toContainText('utløpt')
  await expect(rad).toHaveClass(/utlopt/)
  await page.screenshot({ path: '/prove-bilder/e06-sluttid.png', fullPage: true })
  expect(feil).toEqual([])
})
