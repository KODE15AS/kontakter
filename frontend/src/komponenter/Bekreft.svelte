<script lang="ts">
  import { onMount } from 'svelte'
  import { api, melding } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { bekreft as med_passkey, nettleseren_kan, passkey_feil } from '../lib/passkey'
  import { Sender } from '../lib/sender.svelte'
  import { varighet } from '../lib/tid'
  import type { PasskeyRad } from '../lib/typer'
  import Skuff from './Skuff.svelte'

  // De farligste handlingene krever at innloggingen er bekreftet nylig: 15
  // minutter, eller det super admin har valgt for personen. Passkey når
  // personen har en, ellers kode på SMS.
  let { ferdig }: { ferdig: (ok: boolean) => void } = $props()

  let har_passkey = $state(false)
  let kode_sendt = $state(false)
  let kode = $state('')
  let feil = $state('')
  const sender = new Sender()

  onMount(async () => {
    if (!app.meg?.passkey_mulig || !nettleseren_kan()) return
    try {
      const svar = await api.hent<{ passkeys: PasskeyRad[] }>('api/passkey')
      har_passkey = svar.passkeys.length > 0
    } catch {
      har_passkey = false
    }
  })

  async function passkey() {
    await sender.send(async () => {
      feil = ''
      try {
        await med_passkey()
        ferdig(true)
      } catch (x) {
        feil = passkey_feil(x) ?? melding(x)
      }
    })
  }

  async function send_kode() {
    await sender.send(async () => {
      feil = ''
      try {
        await api.post('api/bekreft/kode')
        kode_sendt = true
      } catch (x) {
        feil = melding(x)
      }
    })
  }

  async function med_kode(e: Event) {
    e.preventDefault()
    await sender.send(async () => {
      feil = ''
      try {
        await api.post('api/bekreft', { kode })
        ferdig(true)
      } catch (x) {
        feil = melding(x)
      }
    })
  }
</script>

<Skuff tittel="Bekreft at det er deg" kicker="Sikkerhet" onlukk={() => ferdig(false)}>
  <section class="blokk">
    <p>Denne endringen krever at du bekrefter innloggingen. Bekreftelsen gjelder i {varighet(app.meg?.bekreft_minutter ?? 15)}.</p>
    {#if har_passkey}
      <div class="knapper">
        <button type="button" class="k15-btn k15-btn-primary" disabled={sender.opptatt} onclick={passkey}>
          Bekreft med passkey
        </button>
      </div>
    {/if}
    {#if !kode_sendt}
      <div class="knapper">
        <button
          type="button"
          class={`k15-btn liten ${har_passkey ? 'k15-btn-secondary' : 'k15-btn-primary'}`}
          disabled={sender.opptatt}
          onclick={send_kode}
        >
          Send kode på SMS
        </button>
      </div>
    {:else}
      <form class="skjema" onsubmit={med_kode}>
        <div class="felt">
          <label for="bekreft-kode">Kode fra SMS</label>
          <input id="bekreft-kode" inputmode="numeric" autocomplete="one-time-code" maxlength="6" bind:value={kode} required />
        </div>
        <div class="knapper">
          <button class="k15-btn k15-btn-primary liten" type="submit" disabled={sender.opptatt}>Bekreft</button>
        </div>
      </form>
    {/if}
    {#if feil}<p class="feil" role="alert">{feil}</p>{/if}
  </section>
</Skuff>

<style>
  .knapper {
    margin-top: 10px;
  }
  input {
    padding: 8px 10px;
    border: 1px solid var(--k15-linje);
    border-radius: var(--k15-radius-knapp);
    font: inherit;
    max-width: 160px;
  }
</style>
