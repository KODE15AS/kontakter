<script lang="ts">
  import { api, melding } from '../../lib/api'
  import { app } from '../../lib/app.svelte'
  import { siden } from '../../lib/tid'
  import type { Rettighet } from '../../lib/typer'
  import Merke from '../../komponenter/Merke.svelte'

  let rettigheter = $state<Rettighet[]>([])
  let feil = $state('')

  const per_drengr = $derived(
    [...new Set(rettigheter.map((r) => r.drengr))].map((d) => ({
      drengr: d,
      liste: rettigheter.filter((r) => r.drengr === d),
    })),
  )

  $effect(() => {
    void app.versjon
    api
      .hent<Rettighet[]>('api/rettigheter')
      .then((r) => (rettigheter = r))
      .catch((x) => (feil = melding(x)))
  })
</script>

<p class="svak">
  Drengene melder inn rettighetene sine selv, gjennom tjeneste-API-et. De endres ikke her. En rettighet som ikke
  meldes inn lenger, blir inaktiv og gjelder ikke.
</p>
{#if feil}<p class="feil" role="alert">{feil}</p>{/if}

{#each per_drengr as d (d.drengr)}
  <h3>{d.drengr}</h3>
  <table class="tabell">
    <thead>
      <tr><th>Rettighet</th><th>Navn</th><th>Roller</th><th class="skjul-smal">Meldt</th><th>Status</th></tr>
    </thead>
    <tbody>
      {#each d.liste as r (r.slug)}
        <tr class:inaktiv={!r.aktiv}>
          <td><code>{r.slug}</code></td>
          <td>{r.navn}</td>
          <td>{r.antall_roller}</td>
          <td class="skjul-smal">{siden(r.meldt)}</td>
          <td><Merke merke={r.aktiv ? { signal: 'gronn', tekst: 'Aktiv' } : { signal: 'gra', tekst: 'Inaktiv' }} /></td>
        </tr>
      {/each}
    </tbody>
  </table>
{/each}

<style>
  h3 {
    margin: 20px 0 6px;
    text-transform: capitalize;
  }
  code {
    font-size: 13px;
    color: var(--k15-blaagraa-mork);
  }
</style>
