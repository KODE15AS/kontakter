// Passkey i nettleseren. Serveren sender valgene som JSON med base64url for
// binære felt (webauthn-rs); nettleseren vil ha ArrayBuffer. Svaret går
// tilbake som JSON med base64url.

import { api } from './api'

type Json = Record<string, any>

export function b64_til_buffer(s: string): ArrayBuffer {
  const b64 = s.replace(/-/g, '+').replace(/_/g, '/').padEnd(Math.ceil(s.length / 4) * 4, '=')
  const binar = atob(b64)
  const ut = new Uint8Array(binar.length)
  for (let i = 0; i < binar.length; i++) ut[i] = binar.charCodeAt(i)
  return ut.buffer
}

export function buffer_til_b64(b: ArrayBuffer | null): string | null {
  if (!b) return null
  const bytes = new Uint8Array(b)
  let s = ''
  for (const x of bytes) s += String.fromCharCode(x)
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')
}

/** Om nettleseren kan bruke passkey her (krever https eller localhost). */
export function nettleseren_kan(): boolean {
  return typeof window !== 'undefined' && window.isSecureContext && 'PublicKeyCredential' in window
}

/** Et forslag til navn på enheten, for listen over passkeys. */
export function enhetsnavn(ua: string = navigator.userAgent): string {
  if (/iPhone/.test(ua)) return 'iPhone'
  if (/iPad/.test(ua)) return 'iPad'
  if (/Android/.test(ua)) return 'Android'
  if (/Windows/.test(ua)) return 'Windows'
  if (/Mac OS X|Macintosh/.test(ua)) return 'Mac'
  if (/Linux/.test(ua)) return 'Linux'
  return 'Passkey'
}

function liste(l: Json[] | undefined) {
  return l?.map((c) => ({ ...c, id: b64_til_buffer(c.id) }))
}

async function lag(valg: Json): Promise<Json> {
  const pk = valg.publicKey
  const cred = (await navigator.credentials.create({
    publicKey: {
      ...pk,
      challenge: b64_til_buffer(pk.challenge),
      user: { ...pk.user, id: b64_til_buffer(pk.user.id) },
      excludeCredentials: liste(pk.excludeCredentials),
    },
  })) as PublicKeyCredential | null
  if (!cred) throw new Error('Avbrutt')
  const r = cred.response as AuthenticatorAttestationResponse
  return {
    id: cred.id,
    rawId: buffer_til_b64(cred.rawId),
    type: cred.type,
    response: {
      attestationObject: buffer_til_b64(r.attestationObject),
      clientDataJSON: buffer_til_b64(r.clientDataJSON),
      transports: typeof r.getTransports === 'function' ? r.getTransports() : undefined,
    },
    extensions: cred.getClientExtensionResults(),
  }
}

async function bruk(valg: Json): Promise<Json> {
  const pk = valg.publicKey
  const cred = (await navigator.credentials.get({
    publicKey: {
      ...pk,
      challenge: b64_til_buffer(pk.challenge),
      allowCredentials: liste(pk.allowCredentials),
    },
  })) as PublicKeyCredential | null
  if (!cred) throw new Error('Avbrutt')
  const r = cred.response as AuthenticatorAssertionResponse
  return {
    id: cred.id,
    rawId: buffer_til_b64(cred.rawId),
    type: cred.type,
    response: {
      authenticatorData: buffer_til_b64(r.authenticatorData),
      clientDataJSON: buffer_til_b64(r.clientDataJSON),
      signature: buffer_til_b64(r.signature),
      userHandle: buffer_til_b64(r.userHandle),
    },
    extensions: cred.getClientExtensionResults(),
  }
}

type Start = { id: string; valg: Json }

/** Legger til en passkey for den innloggede. */
export async function legg_til(navn: string = enhetsnavn()): Promise<void> {
  const s = await api.post<Start>('api/passkey/ny/start')
  const svar = await lag(s.valg)
  await api.post('api/passkey/ny/fullfor', { id: s.id, navn, svar })
}

/** Logger inn med en passkey nettleseren har for domenet. */
export async function logg_inn(): Promise<void> {
  const s = await api.post<Start>('api/passkey/inn/start')
  const svar = await bruk(s.valg)
  await api.post('api/passkey/inn/fullfor', { id: s.id, svar })
}

/** Bekrefter innloggingen med en av passkeyene til den innloggede. */
export async function bekreft(): Promise<void> {
  const s = await api.post<Start>('api/passkey/bekreft/start')
  const svar = await bruk(s.valg)
  await api.post('api/passkey/bekreft/fullfor', { id: s.id, svar })
}

/** Melding når nettleseren avbryter eller avviser (brukeren trykket Avbryt). */
export function passkey_feil(x: unknown): string | null {
  if (x instanceof DOMException && (x.name === 'NotAllowedError' || x.name === 'AbortError')) {
    return 'Passkey ble avbrutt.'
  }
  if (x instanceof DOMException && x.name === 'InvalidStateError') {
    return 'Denne enheten har alt en passkey for deg.'
  }
  return null
}
