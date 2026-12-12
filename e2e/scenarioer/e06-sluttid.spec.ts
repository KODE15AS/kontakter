import { expect, test } from '@playwright/test'
import { gi, lag_person, samle_feil, skuff, toast } from './hjelp'

// Endre sluttid: egen tid 45 minutter fram, så 4 timer. «Avslutt nå» med
// «Angre» i meldingen, og til slutt avsluttet med utløpte under.
test('e06-sluttid', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Sluttid Ansatt ${Date.now()}`
  const p = await lag_person(page, navn)
  await gi(page, p.id, p.firma_id, 'ansatt', 'uten')

  await page.goto(`./#/personer/${p.id}`)
  const kort = skuff(page, navn)
  const rolle = kort.locator('li.tildeling').first()
  await expect(rolle).toContainText('uten sluttid')
  await expect(rolle.locator('.merke')).toHaveText('Aktiv')

  // Egen dato og klokkeslett, 45 minutter fram (nettleserens egen sone).
  const om45 = await page.evaluate(() => {
    const d = new Date(Date.now() + 45 * 60000)
    const p = (n: number) => String(n).padStart(2, '0')
    return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}`
  })
  await rolle.getByRole('button', { name: 'Endre sluttid' }).click()
  await rolle.getByRole('button', { name: 'Velg dato …' }).click()
  await rolle.getByLabel('Dato og klokkeslett').fill(om45)
  await rolle.getByRole('button', { name: 'Bruk tiden' }).click()
  await expect(rolle).toContainText(/utløper om (44|45) minutter/)

  await rolle.getByRole('button', { name: 'Endre sluttid' }).click()
  await rolle.getByRole('button', { name: '4 timer' }).click()
  await expect(rolle).toContainText(/utløper \d{2}\.\d{2}\. kl\. \d{2}\.\d{2}/)
  await page.screenshot({ path: '/prove-bilder/e06-sluttid-endret.png', fullPage: true })

  // Avslutt nå, og angre: rollen er tilbake.
  await rolle.getByRole('button', { name: 'Avslutt nå' }).click()
  await expect(kort.getByText('Ingen roller nå.')).toBeVisible()
  await toast(page).getByRole('button', { name: 'Angre' }).click()
  await expect(rolle).toContainText(/utløper \d{2}\.\d{2}\. kl\. \d{2}\.\d{2}/)

  // Avslutt igjen: utløpte vises bak en lenke.
  await rolle.getByRole('button', { name: 'Avslutt nå' }).click()
  await expect(kort.getByText('Ingen roller nå.')).toBeVisible()
  await kort.getByRole('button', { name: 'Vis utløpte (1)' }).click()
  await expect(kort.locator('.utlopte')).toContainText('Ansatt')
  await page.screenshot({ path: '/prove-bilder/e06-sluttid.png', fullPage: true })
  expect(feil).toEqual([])
})
