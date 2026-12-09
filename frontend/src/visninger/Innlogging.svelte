<script lang="ts">
  import { api, ApiFeil } from '../lib/api'
  import { Sender } from '../lib/sender.svelte'

  let { ved_innlogget }: { ved_innlogget: () => void | Promise<void> } = $props()

  let steg = $state<'mobil' | 'kode'>('mobil')
  let mobil = $state('')
  let kode = $state('')
  let feil = $state('')
  let melding = $state('')
  const sender = new Sender()

  async function be_om_kode(e: Event) {
    e.preventDefault()
    await sender.send(async () => {
      feil = ''
      try {
        const svar = await api.post<{ melding: string }>('api/kode', { mobil })
        melding = svar.melding
        steg = 'kode'
      } catch (x) {
        feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
      }
    })
  }

  async function logg_inn(e: Event) {
    e.preventDefault()
    await sender.send(async () => {
      feil = ''
      try {
        await api.post('api/innlogging', { mobil, kode })
        await ved_innlogget()
      } catch (x) {
        feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
      }
    })
  }

  function tilbake() {
    steg = 'mobil'
    kode = ''
    feil = ''
    melding = ''
  }
</script>

<section class="k15-card innlogging">
  <span class="k15-kicker">Kontakter</span>
  <h2>Logg inn</h2>

  {#if steg === 'mobil'}
    <form onsubmit={be_om_kode}>
      <label for="mobil">Mobilnummer</label>
      <input id="mobil" type="tel" autocomplete="tel" bind:value={mobil} required />
      <button class="k15-btn k15-btn-primary" type="submit" disabled={sender.opptatt}>Send kode</button>
    </form>
  {:else}
    <form onsubmit={logg_inn}>
      <p class="info">{melding}</p>
      <label for="kode">Kode fra SMS</label>
      <input
        id="kode"
        inputmode="numeric"
        autocomplete="one-time-code"
        maxlength="6"
        bind:value={kode}
        required
      />
      <div class="knapper">
        <button class="k15-btn k15-btn-primary" type="submit" disabled={sender.opptatt}>Logg inn</button>
        <button class="k15-btn k15-btn-secondary" type="button" onclick={tilbake}>Tilbake</button>
      </div>
    </form>
  {/if}

  {#if feil}
    <p class="feil" role="alert">{feil}</p>
  {/if}
</section>

<style>
  .innlogging {
    max-width: 420px;
    margin: 0 auto;
  }
  h2 {
    margin: 6px 0 12px;
    color: var(--k15-blaagraa-mork);
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  label {
    color: var(--k15-tekst);
  }
  input {
    padding: 8px 10px;
    border: 1px solid var(--k15-linje);
    border-radius: var(--k15-radius-knapp);
    font: inherit;
  }
  .knapper {
    display: flex;
    gap: 8px;
  }
  .info {
    margin: 0;
    color: var(--k15-tekst);
  }
  .feil {
    margin: 12px 0 0;
    color: var(--k15-signal-rod);
  }
</style>
