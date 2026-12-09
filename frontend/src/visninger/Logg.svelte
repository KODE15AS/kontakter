<script lang="ts">
  import { onMount } from 'svelte'
  import { api, ApiFeil } from '../lib/api'
  import { vis_tid } from '../lib/tid'
  import type { Hendelse } from '../lib/typer'

  let hendelser = $state<Hendelse[]>([])
  let feil = $state('')

  onMount(async () => {
    try {
      hendelser = await api.hent<Hendelse[]>('api/logg')
    } catch (x) {
      feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
    }
  })
</script>

<section class="k15-card">
  <h2>Logg</h2>
  {#if feil}<p class="feil" role="alert">{feil}</p>{/if}
  <table>
    <thead><tr><th>Tid</th><th>Utført av</th><th>Hva</th><th>Gjelder</th></tr></thead>
    <tbody>
      {#each hendelser as h (h.id)}
        <tr>
          <td>{vis_tid(h.tid)}</td>
          <td>{h.utfort_av_navn ?? (h.utfort_av ? `person ${h.utfort_av}` : 'kommandolinjen')}</td>
          <td>{h.hva}</td>
          <td>{h.gjelder ?? ''}</td>
        </tr>
      {:else}
        <tr><td colspan="4">Ingen hendelser.</td></tr>
      {/each}
    </tbody>
  </table>
</section>
