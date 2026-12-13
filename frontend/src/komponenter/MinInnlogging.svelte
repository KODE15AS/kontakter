<script lang="ts">
  import { api, melding } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { Sender } from '../lib/sender.svelte'
  import Passkeyliste from './Passkeyliste.svelte'
  import Skuff from './Skuff.svelte'

  let { onlukk }: { onlukk: () => void } = $props()

  let feil = $state('')
  let sikker = $state(false)
  const sender = new Sender()

  async function logg_ut_alle() {
    await sender.send(async () => {
      feil = ''
      try {
        await api.post('api/utlogging/alle')
        onlukk()
        app.meg = null
        window.location.hash = '#/'
      } catch (x) {
        feil = melding(x)
      }
    })
  }
</script>

<Skuff tittel="Min innlogging" kicker={app.meg?.navn ?? ''} {onlukk}>
  <section class="blokk">
    <h3>Passkeys</h3>
    <p class="svak">
      Med en passkey logger du inn med fingeravtrykk, ansikt eller PIN i stedet for kode på SMS. Den gjelder alle
      tjenestene på kode15.app. Legg til én på hver enhet du bruker.
    </p>
    <Passkeyliste />
  </section>
  <section class="blokk">
    <h3>Denne innloggingen</h3>
    <p class="svak">Logget inn med {app.meg?.metode === 'passkey' ? 'passkey' : 'kode på SMS'}.</p>
  </section>
  <section class="blokk">
    <h3>Alle enheter</h3>
    <p class="svak">Har du mistet en telefon eller logget inn på en annen PC? Da logger du ut overalt, i alle tjenestene.</p>
    {#if !sikker}
      <button type="button" class="k15-btn k15-btn-secondary liten" onclick={() => (sikker = true)}>
        Logg ut alle enheter
      </button>
    {:else}
      <p>Du logges ut her også.</p>
      <div class="knapper">
        <button type="button" class="k15-btn k15-btn-primary liten" disabled={sender.opptatt} onclick={logg_ut_alle}>
          Ja, logg ut overalt
        </button>
        <button type="button" class="k15-btn k15-btn-secondary liten" onclick={() => (sikker = false)}>Avbryt</button>
      </div>
    {/if}
    {#if feil}<p class="feil" role="alert">{feil}</p>{/if}
  </section>
</Skuff>
