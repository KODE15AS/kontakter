import { expect, test } from '@playwright/test'
import { gi, lag_person, samle_feil, skuff, toast } from './hjelp'

const LIKSOM = 'http://kontakter-prove-nokkel:8100'

// Liksom-Nøkkel i modus «ok» gir «Sendt», i modus «feil» feilmeldingen og
// et rødt merke.
test('e09-invitasjon', async ({ page, request }) => {
  const feil = samle_feil(page)
  const navn = `Invitert Ansatt ${Date.now()}`
  const p = await lag_person(page, navn)
  await gi(page, p.id, p.firma_id, 'ansatt', 'uten')

  await request.put(`${LIKSOM}/liksom/modus`, { data: 'ok' })
  await page.goto(`./#/personer/${p.id}`)
  const kort = skuff(page, navn)
  const nokkel = kort.locator('section', { has: page.getByRole('heading', { name: 'Nøkkel' }) })
  await nokkel.getByRole('button', { name: 'Send nøkkelinvitasjon' }).click()
  await expect(toast(page)).toContainText('Nøkkelinvitasjonen er sendt')
  await expect(nokkel.locator('li')).toHaveCount(1)
  await expect(nokkel.locator('li .merke')).toHaveText('Sendt')
  await page.screenshot({ path: '/prove-bilder/e09-invitasjon-sendt.png', fullPage: true })

  await request.put(`${LIKSOM}/liksom/modus`, { data: 'feil' })
  await nokkel.getByRole('button', { name: 'Send nøkkelinvitasjon' }).click()
  await expect(toast(page)).toContainText('Liksom-feil: nøkkelen ble ikke sendt')
  await expect(nokkel.locator('li')).toHaveCount(2)
  await expect(nokkel.locator('li').first().locator('.merke')).toHaveText('Feilet')
  await expect(nokkel.locator('li').first().locator('.merke')).toHaveClass(/rod/)
  await page.screenshot({ path: '/prove-bilder/e09-invitasjon.png', fullPage: true })

  await request.put(`${LIKSOM}/liksom/modus`, { data: 'ok' })
  expect(feil).toEqual([])
})
