<script lang="ts">
  import { valg_for } from '../lib/tid'

  let {
    roller,
    forvalgt = '',
    opptatt = false,
    onvelg,
  }: { roller: string[]; forvalgt?: string; opptatt?: boolean; onvelg: (valg: string) => void } = $props()

  const valg = $derived(valg_for(roller))
</script>

<div class="hurtigvalg" role="group" aria-label="Hurtigvalg">
  {#each valg as v (v.valg)}
    <button
      type="button"
      class={`k15-btn ${v.valg === forvalgt ? 'k15-btn-primary' : 'k15-btn-secondary'}`}
      disabled={opptatt}
      onclick={() => onvelg(v.valg)}
    >
      {v.tekst}
    </button>
  {/each}
</div>

<style>
  .hurtigvalg {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 8px 0;
  }
</style>
