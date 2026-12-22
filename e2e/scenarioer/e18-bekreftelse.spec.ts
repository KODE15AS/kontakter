import { expect, test } from '@playwright/test'
import { lag_person, samle_feil, skuff, toast } from './hjelp'

// Super admin velger på personkortet hvor lenge en innlogging eller
// bekreftelse gjelder for personen. Valget står etter at siden er lastet på nytt.
test('e18-bekreftelse', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Bekreftelse ${Date.now()}`
  const p = await lag_person(page, navn)

  await page.goto(`./#/personer/${p.id}`)
  const valg = skuff(page, navn).getByLabel('Bekreft på nytt etter')
  await expect(valg).toHaveValue('15')
  await valg.selectOption({ label: '1 time' })
  await expect(toast(page)).toContainText('Bekreftelsen gjelder nå i 1 time')
  await valg.scrollIntoViewIfNeeded()
  await page.screenshot({ path: '/prove-bilder/e18-bekreftelse.png' })

  await page.reload()
  await expect(skuff(page, navn).getByLabel('Bekreft på nytt etter')).toHaveValue('60')
  expect(feil).toEqual([])
})
