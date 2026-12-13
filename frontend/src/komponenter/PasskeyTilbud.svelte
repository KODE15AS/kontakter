<script lang="ts">
  import { melding } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { legg_til, passkey_feil } from '../lib/passkey'
  import { Sender } from '../lib/sender.svelte'

  // Vises etter innlogging med SMS, når personen ikke har passkey ennå.
  let { onferdig }: { onferdig: () => void } = $props()

  const AVSLATT = 'kontakter-passkey-senere'
  let feil = $state('')
  const sender = new Sender()

  async function ja() {
    await sender.send(async () => {
      feil = ''
      try {
        await legg_til()
        app.toast('Passkey er lagt til. Neste gang logger du inn uten SMS.')
        onferdig()
      } catch (x) {
        feil = passkey_feil(x) ?? melding(x)
      }
    })
  }

  function senere() {
    localStorage.setItem(AVSLATT, new Date().toISOString())
    onferdig()
  }
</script>

<section class="k15-card tilbud" aria-label="Logg inn uten SMS">
  <div>
    <strong>Logg inn uten SMS neste gang?</strong>
    <p class="svak">Bruk fingeravtrykk, ansikt eller PIN på denne enheten. Det gjelder alle tjenestene på kode15.app.</p>
    {#if feil}<p class="feil" role="alert">{feil}</p>{/if}
  </div>
  <div class="knapper">
    <button type="button" class="k15-btn k15-btn-primary liten" disabled={sender.opptatt} onclick={ja}>Legg til passkey</button>
    <button type="button" class="k15-btn k15-btn-secondary liten" onclick={senere}>Ikke nå</button>
  </div>
</section>

<style>
  .tilbud {
    display: flex;
    gap: 16px;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    margin-bottom: 16px;
    border-left: 4px solid var(--k15-signal-gronn);
  }
  p {
    margin: 4px 0 0;
  }
</style>
