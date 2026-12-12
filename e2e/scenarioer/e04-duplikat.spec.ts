import { expect, test } from '@playwright/test'
import { lag_firma, lag_person, samle_feil, skuff, toast } from './hjelp'

// Samme mobil i samme firma: meldingen står ved feltet. I et annet firma:
// flaten spør, og personen kan høre til begge.
test('e04-duplikat', async ({ page }) => {
  const feil = samle_feil(page, ['400', '409'])
  const t = Date.now()
  const a = await lag_firma(page, `Duplikat A ${t}`)
  const b = await lag_firma(page, `Duplikat B ${t}`)
  const kari = await lag_person(page, `Kari Dup ${t}`, a)

  const fyll = async (firma: number) => {
    await page.goto('./#/personer')
    await page.getByRole('button', { name: 'Gi adgang' }).click()
    const gi = skuff(page, 'Gi adgang')
    await gi.getByRole('button', { name: '+ Ny person' }).click()
    await gi.getByLabel('Navn', { exact: true }).fill('Andre Navn')
    await gi.getByLabel('Mobil').fill(kari.mobil)
    await gi.getByLabel('Firma').selectOption(String(firma))
    await gi.getByRole('radio', { name: 'Ansatt' }).click()
    await gi.getByRole('button', { name: 'Uten sluttid' }).click()
    return gi
  }

  // Samme firma: 400 ved mobilfeltet.
  let gi = await fyll(a)
  const under = gi.getByLabel('Mobil').locator('xpath=following-sibling::*[1]')
  await expect(under).toHaveText('Mobilnummeret er alt registrert på en annen person')
  await page.screenshot({ path: '/prove-bilder/e04-duplikat.png', fullPage: true })

  // Esc lukker skuffen. Annet firma: spørsmål med navnet og firmaet, og «Bruk Kari».
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  gi = await fyll(b)
  await expect(gi.locator('.finnes')).toContainText(`Kari Dup ${t}`)
  await expect(gi.locator('.finnes')).toContainText(`Duplikat A ${t}`)
  await page.screenshot({ path: '/prove-bilder/e04-annet-firma.png', fullPage: true })
  await gi.getByRole('button', { name: `Bruk Kari Dup ${t} og legg til firmaet` }).click()
  await expect(toast(page)).toContainText(`Ansatt gitt til Kari Dup ${t} i Duplikat B ${t}`)

  const kort = await (await page.request.get(`api/personer/${kari.id}`)).json()
  expect(kort.firmaer.map((f: { navn: string }) => f.navn)).toEqual([`Duplikat A ${t}`, `Duplikat B ${t}`])
  expect(kort.navn).toBe(`Kari Dup ${t}`)
  expect(feil).toEqual([])
})
