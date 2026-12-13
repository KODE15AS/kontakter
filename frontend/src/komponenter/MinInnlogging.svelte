<script lang="ts">
  import { app } from '../lib/app.svelte'
  import Passkeyliste from './Passkeyliste.svelte'
  import Skuff from './Skuff.svelte'

  let { onlukk }: { onlukk: () => void } = $props()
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
</Skuff>
