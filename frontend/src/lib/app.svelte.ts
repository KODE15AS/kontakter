// Det som deles i hele flaten: hvem som er logget inn, meldingene nederst
// (toast), «Gi adgang»-skuffen, kommandopaletten og en teller som får
// visningene til å hente på nytt etter en endring.

import type { Meg } from './typer'

/** `ny_person`: skuffen åpner rett på skjemaet for en ny person. */
export type GiAdgang = { person_id?: number; firma_id?: number; ny_person?: boolean } | null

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
  /** Venter på at den innloggede bekrefter (passkey eller kode). */
  bekreft = $state<((ok: boolean) => void) | null>(null)
  /** Skuffen «Min innlogging» med passkeyene. */
  min_innlogging = $state(false)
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

  be_om_bekreftelse(): Promise<boolean> {
    return new Promise((ferdig) => {
      this.bekreft = (ok: boolean) => {
        this.bekreft = null
        ferdig(ok)
      }
    })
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
