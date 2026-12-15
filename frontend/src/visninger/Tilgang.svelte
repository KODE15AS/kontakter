<script lang="ts">
  import Roller from './tilgang/Roller.svelte'
  import Grupper from './tilgang/Grupper.svelte'
  import Rettigheter from './tilgang/Rettigheter.svelte'
  import Innstillinger from './tilgang/Innstillinger.svelte'
  import Hemmeligheter from './tilgang/Hemmeligheter.svelte'

  let { fane }: { fane: string | null } = $props()

  const FANER = [
    { id: 'roller', tittel: 'Roller', sub: 'Samlinger av rettigheter som gis til personer' },
    { id: 'grupper', tittel: 'Grupper', sub: 'Hvilke firmaer kan gi hvilke roller' },
    { id: 'rettigheter', tittel: 'Rettigheter', sub: 'Det tjenestene kan gi adgang til' },
    { id: 'innstillinger', tittel: 'Innstillinger', sub: 'Hvor ofte tjenestene spør' },
    { id: 'hemmeligheter', tittel: 'Hemmeligheter', sub: 'Nøklene og passordene drengene bruker' },
  ]

  const aktiv = $derived(FANER.some((f) => f.id === fane) ? fane! : 'roller')
</script>

<div class="hode">
  <div>
    <span class="k15-kicker">Super admin</span>
    <h2>Tilgangsstyring</h2>
  </div>
</div>

<div class="k15-tab-buttons" role="tablist">
  {#each FANER as f (f.id)}
    <a
      class={`k15-tab-btn ${aktiv === f.id ? 'active' : ''}`}
      role="tab"
      aria-selected={aktiv === f.id}
      href={`#/tilgang/${f.id}`}
    >
      <span class="k15-tab-title">{f.tittel}</span>
      <span class="k15-tab-sub skjul-smal">{f.sub}</span>
    </a>
  {/each}
</div>
<div class="panel" role="tabpanel">
  {#if aktiv === 'grupper'}
    <Grupper />
  {:else if aktiv === 'rettigheter'}
    <Rettigheter />
  {:else if aktiv === 'innstillinger'}
    <Innstillinger />
  {:else if aktiv === 'hemmeligheter'}
    <Hemmeligheter />
  {:else}
    <Roller />
  {/if}
</div>

<style>
  .k15-tab-btn {
    text-decoration: none;
  }
  .panel {
    background: var(--k15-hvit);
    border: 1px solid var(--k15-linje);
    border-top: none;
    border-radius: 0 0 var(--k15-radius-kort) var(--k15-radius-kort);
    padding: 24px;
  }
  @media (max-width: 600px) {
    .panel {
      margin-top: 10px;
      border-top: 1px solid var(--k15-linje);
      border-radius: 12px;
      padding: 16px 12px;
    }
  }
</style>
