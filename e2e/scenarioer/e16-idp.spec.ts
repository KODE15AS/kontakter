import { createHash, randomBytes } from 'node:crypto'
import { expect, test } from '@playwright/test'
import { logg_inn_med_sms, samle_feil } from './hjelp'

// Kontakter som identitetstilbyder: en tjeneste (registrert av prove.sh som
// «prove») sender brukeren hit, brukeren logger inn, og tjenesten får en
// kode den bytter i et ID-token. Rettighetene hentes fra userinfo, ikke fra
// tokenet.
test.use({ storageState: { cookies: [], origins: [] } })

const TILBAKE = 'https://tjeneste.prove/tilbake'
const HEMMELIGHET = 'prove-klient-hemmelighet-0123456789abcdef'

test('e16-idp', async ({ page }) => {
  const feil = samle_feil(page)

  const verifier = randomBytes(32).toString('base64url')
  const challenge = createHash('sha256').update(verifier).digest('base64url')
  const q = new URLSearchParams({
    response_type: 'code',
    client_id: 'prove',
    redirect_uri: TILBAKE,
    scope: 'openid',
    state: 'e16',
    nonce: 'n-e16',
    code_challenge: challenge,
    code_challenge_method: 'S256',
  })
  await page.goto(`oidc/authorize?${q}`)
  await expect(page.getByText('En tjeneste hos KODE15 ber deg logge inn')).toBeVisible()
  await page.screenshot({ path: '/prove-bilder/e16-innlogging.png', fullPage: true })
  // Tjenesten finnes ikke; det holder å se hvor nettleseren sendes.
  const tilbake = page.waitForRequest(/^https:\/\/tjeneste\.prove\/tilbake/)
  await logg_inn_med_sms(page, '40000005')
  const svar = new URL((await tilbake).url())
  expect(svar.searchParams.get('state')).toBe('e16')
  const kode = svar.searchParams.get('code')!

  const token = await page.request.post('oidc/token', {
    form: { grant_type: 'authorization_code', code: kode, redirect_uri: TILBAKE, code_verifier: verifier },
    headers: { Authorization: `Basic ${Buffer.from(`prove:${HEMMELIGHET}`).toString('base64')}` },
  })
  expect(token.status()).toBe(200)
  const t = await token.json()
  const krav = JSON.parse(Buffer.from(t.id_token.split('.')[1], 'base64url').toString())
  expect(krav.aud).toBe('prove')
  expect(krav.nonce).toBe('n-e16')
  expect(krav.name).toBe('Tjeneste Admin')

  const info = await (await page.request.get('oidc/userinfo', { headers: { Authorization: `Bearer ${t.access_token}` } })).json()
  expect(info.sub).toBe(krav.sub)
  expect(info.rettigheter.map((r: { rettighet: string }) => r.rettighet)).toContain('kontakter:alt')

  // Innlogget allerede: neste tjeneste-innlogging går rett tilbake.
  const igjen = page.waitForRequest(/^https:\/\/tjeneste\.prove\/tilbake\?code=/)
  await page.goto(`oidc/authorize?${q}`).catch(() => {})
  await igjen
  expect(feil).toEqual([])
})
