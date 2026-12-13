<script lang="ts">
  import { api, melding } from '../../lib/api'
  import { app } from '../../lib/app.svelte'
  import { Sender } from '../../lib/sender.svelte'

  type Innstillinger = { sjekk_minutter: number; sjekk_sekunder: number }

  let minutter = $state<number | null>(null)
  let feil = $state('')
  const sender = new Sender()

  $effect(() => {
    void app.versjon
    api
      .hent<Innstillinger>('api/innstillinger')
      .then((i) => (minutter = i.sjekk_minutter))
      .catch((x) => (feil = melding(x)))
  })

  async function lagre(e: Event) {
    e.preventDefault()
    await sender.send(async () => {
      feil = ''
      try {
        const i = await api.put<Innstillinger>('api/innstillinger', { sjekk_minutter: Number(minutter) })
        minutter = i.sjekk_minutter
        app.toast('Innstillingen er lagret')
      } catch (x) {
        feil = melding(x)
      }
    })
  }
</script>

<form class="skjema" onsubmit={lagre}>
  <h3>Hvor ofte tjenestene spør</h3>
  <p class="svak">
    En tjeneste kan stole på svaret fra Kontakter i så mange minutter før den spør igjen. Kortere tid gjør at en
    sperret person faller ut raskere. Gjelder alle tjenestene.
  </p>
  <div class="felt">
    <label for="sjekk-minutter">Minutter (1–60)</label>
    <input id="sjekk-minutter" type="number" min="1" max="60" bind:value={minutter} required />
  </div>
  {#if feil}<p class="feil" role="alert">{feil}</p>{/if}
  <div class="knapper">
    <button class="k15-btn k15-btn-primary liten" type="submit" disabled={sender.opptatt || minutter === null}>
      Lagre
    </button>
  </div>
</form>

<style>
  input {
    max-width: 120px;
  }
</style>
