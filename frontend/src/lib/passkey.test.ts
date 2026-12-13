import { describe, expect, it } from 'vitest'
import { b64_til_buffer, buffer_til_b64, enhetsnavn } from './passkey'
import { tilbake_adresse } from './tilbake'

describe('passkey', () => {
  it('base64url fram og tilbake, uten utfylling', () => {
    const bytes = new Uint8Array([0, 251, 255, 62, 63, 1, 2])
    const tekst = buffer_til_b64(bytes.buffer)!
    expect(tekst).not.toMatch(/[+/=]/)
    expect(new Uint8Array(b64_til_buffer(tekst))).toEqual(bytes)
    expect(buffer_til_b64(null)).toBeNull()
  })

  it('foreslår navn på enheten', () => {
    expect(enhetsnavn('Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)')).toBe('iPhone')
    expect(enhetsnavn('Mozilla/5.0 (Windows NT 10.0; Win64; x64)')).toBe('Windows')
    expect(enhetsnavn('Mozilla/5.0 (Linux; Android 14)')).toBe('Android')
    expect(enhetsnavn('ukjent')).toBe('Passkey')
  })
})

describe('tilbake', () => {
  it('godtar bare oidc/authorize på samme nettsted', () => {
    expect(tilbake_adresse('?tilbake=%2Foidc%2Fauthorize%3Fclient_id%3Dnokkel')).toBe('/oidc/authorize?client_id=nokkel')
    expect(tilbake_adresse('')).toBeNull()
    expect(tilbake_adresse('?tilbake=https%3A%2F%2Fond.example%2F')).toBeNull()
    expect(tilbake_adresse('?tilbake=%2F%2Fond.example%2Foidc%2Fauthorize%3F')).toBeNull()
    expect(tilbake_adresse('?tilbake=%2Fapi%2Fpersoner')).toBeNull()
  })
})
