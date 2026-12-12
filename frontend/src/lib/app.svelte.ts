// Det som deles i hele flaten: hvem som er logget inn, meldingene nederst
// (toast), «Gi adgang»-skuffen, kommandopaletten og en teller som får
// visningene til å hente på nytt etter en endring.

import type { Meg } from './typer'

export type GiAdgang = { person_id?: number; firma_id?: number } | null

export type Toast = {
  id: number
  tekst: string
  signal: 'ok' | 'feil'
  angre?: () => Promise<void>
}

const VARIGHET_MS = 6000
const VARIGHET_ANGRE_MS = 12000

class App {
  meg = $state<Meg | null>(null)
  toasts = $state<Toast[]>([])
  gi_adgang = $state<GiAdgang>(null)
  palett = $state(false)
  /** Økes etter hver endring. Visningene henter på nytt når den endres. */
  versjon = $state(0)
  private neste = 1

  endret() {
    this.versjon++
  }

  toast(tekst: string, signal: Toast['signal'] = 'ok', angre?: () => Promise<void>) {
    const id = this.neste++
    this.toasts = [...this.toasts, { id, tekst, signal, angre }]
    setTimeout(() => this.lukk(id), angre ? VARIGHET_ANGRE_MS : VARIGHET_MS)
  }

  lukk(id: number) {
    this.toasts = this.toasts.filter((t) => t.id !== id)
  }

  /** Firmaene den innloggede forvalter (alle for super admin hentes for seg). */
  get firmaer() {
    return this.meg?.firmaer ?? []
  }
}

export const app = new App()
