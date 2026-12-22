import { expect, test, type Page } from '@playwright/test'
import { lag_person, samle_feil, skuff, toast } from './hjelp'

/** Teller kallene med metoden til stier som slutter slik. */
function tell_kall(page: Page, metode: string, slutt: RegExp): () => number {
  let n = 0
  page.on('request', (r) => {
    if (r.method() === metode && slutt.test(new URL(r.url()).pathname)) n++
  })
  return () => n
}

// Et dobbeltklikk sender skjemaet bare én gang.
test('e11-dobbeltklikk nytt firma', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Dobbelt Firma ${Date.now()}`
  const poster = tell_kall(page, 'POST', /\/api\/firmaer$/)

  await page.goto('./#/firmaer')
  await page.getByRole('button', { name: 'Nytt firma' }).click()
  // Uten organisasjonsnummer: da er det ingenting i databasen som stopper et
  // firma nummer to.
  await page.getByLabel('Navn', { exact: true }).fill(navn)
  await page.getByRole('button', { name: 'Lag firmaet' }).dblclick()
  await expect(skuff(page, navn)).toBeVisible()
  await page.waitForLoadState('networkidle')

  expect(poster()).toBe(1)
  const liste = await (await page.request.get('api/firmaer')).json()
  expect(liste.filter((f: { navn: string }) => f.navn === navn)).toHaveLength(1)
  await page.screenshot({ path: '/prove-bilder/e11-dobbeltklikk-firma.png', fullPage: true })
  expect(feil).toEqual([])
})

test('e11-dobbeltklikk gi adgang', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Dobbelt Adgang ${Date.now()}`
  const p = await lag_person(page, navn)
  const poster = tell_kall(page, 'POST', /\/api\/tildelinger$/)

  await page.goto(`./#/personer/${p.id}`)
  await skuff(page, navn).getByRole('button', { name: 'Redigere' }).click()
  await expect(skuff(page, navn).getByRole('button', { name: 'Gi adgang' })).toHaveCount(0)
  const gi = skuff(page, 'Ny rolle')
  await gi.getByRole('radio', { name: 'Gjest' }).click()
  await gi.getByRole('button', { name: '1 time' }).dblclick()
  await expect(toast(page)).toContainText(`Gjest gitt til ${navn}`)
  await page.waitForLoadState('networkidle')

  expect(poster()).toBe(1)
  const kort = await (await page.request.get(`api/personer/${p.id}`)).json()
  expect(kort.tildelinger).toHaveLength(1)
  expect(feil).toEqual([])
})
