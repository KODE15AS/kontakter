import { expect, test, type Page } from '@playwright/test'
import { lag_person, nytt_nummer, samle_feil, sorg_for_gruppe } from './hjelp'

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
  await expect(page.getByRole('heading', { name: 'Firmaer' })).toBeVisible()
  await page.getByLabel('Navn', { exact: true }).fill(navn)
  // Uten organisasjonsnummer: da er det ingenting i databasen som stopper et
  // firma nummer to.
  await page.getByRole('button', { name: 'Nytt firma' }).dblclick()
  await expect(page.getByRole('link', { name: navn })).toBeVisible()
  await page.waitForLoadState('networkidle')

  expect(poster()).toBe(1)
  await expect(page.getByRole('link', { name: navn, exact: true })).toHaveCount(1)
  const liste = await (await page.request.get('api/firmaer')).json()
  expect(liste.filter((f: { navn: string }) => f.navn === navn)).toHaveLength(1)
  await page.screenshot({ path: '/prove-bilder/e11-dobbeltklikk-firma.png', fullPage: true })
  expect(feil).toEqual([])
})

test('e11-dobbeltklikk ny person', async ({ page }) => {
  const feil = samle_feil(page)
  const navn = `Dobbelt Person ${Date.now()}`
  const poster = tell_kall(page, 'POST', /\/api\/personer$/)

  await page.goto('./#/ny-person')
  await page.getByLabel('Navn', { exact: true }).fill(navn)
  await page.getByLabel('Mobil').fill(nytt_nummer())
  await page.getByLabel('Privatperson').check()
  await page.getByRole('button', { name: 'Lagre' }).dblclick()
  await expect(page.getByRole('heading', { name: navn })).toBeVisible()
  await page.waitForLoadState('networkidle')

  expect(poster()).toBe(1)
  const personer = await (await page.request.get(`api/personer?q=${encodeURIComponent(navn)}`)).json()
  expect(personer).toHaveLength(1)
  const firmaer = await (await page.request.get('api/firmaer')).json()
  expect(firmaer.filter((f: { navn: string }) => f.navn === navn)).toHaveLength(1)
  await page.screenshot({ path: '/prove-bilder/e11-dobbeltklikk-person.png', fullPage: true })
  expect(feil).toEqual([])
})

test('e11-dobbeltklikk gi adgang', async ({ page }) => {
  const feil = samle_feil(page)
  await sorg_for_gruppe(page)
  const id = await lag_person(page, `Dobbelt Adgang ${Date.now()}`, ['ansatt'])
  const poster = tell_kall(page, 'POST', /\/api\/personer\/\d+\/adgang$/)

  await page.goto(`./#/personer/${id}`)
  await page.getByRole('button', { name: 'Gi adgang' }).click()
  await page.getByRole('button', { name: '1 time' }).dblclick()
  await expect(page.locator('li.adgang-rad')).toHaveCount(1)
  await page.waitForLoadState('networkidle')

  expect(poster()).toBe(1)
  const kort = await (await page.request.get(`api/personer/${id}`)).json()
  expect(kort.adgang).toHaveLength(1)
  expect(feil).toEqual([])
})
