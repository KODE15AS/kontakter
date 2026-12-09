import { expect, test } from '@playwright/test'
import { api_post, lag_person, samle_feil, sorg_for_gruppe } from './hjelp'

const LIKSOM = 'http://kontakter-prove-nokkel:8100'

// Steg 5: liksom-Nøkkel i modus «ok» gir «sendt», i modus «feil» feilmeldingen.
test('e09-invitasjon', async ({ page, request }) => {
  const feil = samle_feil(page)
  await sorg_for_gruppe(page)
  const id = await lag_person(page, `Invitert Ansatt ${Date.now()}`, ['ansatt'])
  const adgang = await api_post(page, `api/personer/${id}/adgang`, { adgangsgruppe: 'port', valg: 'uten' })
  expect(adgang.status).toBe(200)

  await request.put(`${LIKSOM}/liksom/modus`, { data: 'ok' })
  await page.goto(`./#/personer/${id}`)
  await page.getByRole('button', { name: 'Send nøkkelinvitasjon' }).click()
  await expect(page.getByText('Nøkkelinvitasjonen er sendt')).toBeVisible()
  await expect(page.locator('li.invitasjon-rad')).toHaveCount(1)
  await page.screenshot({ path: '/prove-bilder/e09-invitasjon-sendt.png', fullPage: true })

  await request.put(`${LIKSOM}/liksom/modus`, { data: 'feil' })
  await page.getByRole('button', { name: 'Send nøkkelinvitasjon' }).click()
  await expect(page.getByRole('alert').filter({ hasText: 'Liksom-feil: nøkkelen ble ikke sendt' })).toBeVisible()
  await expect(page.locator('li.invitasjon-rad')).toHaveCount(2)
  await expect(page.locator('li.invitasjon-rad').first()).toContainText('feilet')
  await page.screenshot({ path: '/prove-bilder/e09-invitasjon.png', fullPage: true })

  await request.put(`${LIKSOM}/liksom/modus`, { data: 'ok' })
  expect(feil).toEqual([])
})
