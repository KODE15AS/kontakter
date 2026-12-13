<script lang="ts">
  import { api, ApiFeil, melding as feilmelding } from '../lib/api'
  import { logg_inn as med_passkey, nettleseren_kan, passkey_feil } from '../lib/passkey'
  import { Sender } from '../lib/sender.svelte'
  import { tilbake_adresse } from '../lib/tilbake'

  let { ved_innlogget, passkey_mulig = false }: { ved_innlogget: () => void | Promise<void>; passkey_mulig?: boolean } =
    $props()

  const tilbake_til = tilbake_adresse()
  const passkey = $derived(passkey_mulig && nettleseren_kan())

  async function innlogget() {
    if (tilbake_til) window.location.href = tilbake_til.slice(1)
    else await ved_innlogget()
  }

  async function logg_inn_med_passkey() {
    await sender.send(async () => {
      feil = ''
      try {
        await med_passkey()
        await innlogget()
      } catch (x) {
        feil = passkey_feil(x) ?? feilmelding(x)
      }
    })
  }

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
        await innlogget()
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
  <span class="k15-kicker">{tilbake_til ? 'KODE15' : 'Kontakter'}</span>
  <h2>Logg inn</h2>
  {#if tilbake_til}
    <p class="info">En tjeneste hos KODE15 ber deg logge inn. Du kommer tilbake dit etterpå.</p>
  {/if}

  {#if steg === 'mobil'}
    {#if passkey}
      <button class="k15-btn k15-btn-primary" type="button" disabled={sender.opptatt} onclick={logg_inn_med_passkey}>
        Logg inn med passkey
      </button>
      <p class="eller"><span>eller med kode på SMS</span></p>
    {/if}
    <form onsubmit={be_om_kode}>
      <label for="mobil">Mobilnummer</label>
      <input id="mobil" type="tel" autocomplete="tel" bind:value={mobil} required />
      <button class={`k15-btn ${passkey ? 'k15-btn-secondary' : 'k15-btn-primary'}`} type="submit" disabled={sender.opptatt}>
        Send kode
      </button>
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
  .eller {
    margin: 14px 0 6px;
    color: var(--k15-noytralgraa);
    font-size: 13px;
    text-align: center;
  }
  .feil {
    margin: 12px 0 0;
    color: var(--k15-signal-rod);
  }
</style>
