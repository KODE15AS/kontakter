// Når en annen tjeneste ber Kontakter om innlogging (OIDC), sender
// `oidc/authorize` brukeren hit med `?tilbake=/oidc/authorize?…`. Etter
// innloggingen går flaten tilbake dit. Bare den adressen godtas, så lenken
// ikke kan sende brukeren til et annet nettsted.

export function tilbake_adresse(sok: string = window.location.search): string | null {
  const t = new URLSearchParams(sok).get('tilbake')
  if (!t || !t.startsWith('/oidc/authorize?') || t.includes('\\') || t.startsWith('//')) return null
  return t
}
