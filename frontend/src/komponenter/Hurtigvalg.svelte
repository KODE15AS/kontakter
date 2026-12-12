<script lang="ts">
  import { lokal_til_iso, valg_for } from '../lib/tid'

  let {
    krever_sluttid,
    forvalgt = '',
    opptatt = false,
    onvelg,
  }: {
    krever_sluttid: boolean
    forvalgt?: string
    opptatt?: boolean
    onvelg: (valg: string, gyldig_til?: string) => void
  } = $props()

  const valg = $derived(valg_for(krever_sluttid))
  let egen = $state(false)
  let egen_tid = $state('')
  let feil = $state('')

  function bruk_egen() {
    const iso = lokal_til_iso(egen_tid)
    if (!iso) {
      feil = 'Velg dato og klokkeslett'
      return
    }
    feil = ''
    onvelg('tid', iso)
  }
</script>

<div class="hurtigvalg" role="group" aria-label="Hvor lenge">
  {#each valg as v (v.valg)}
    <button
      type="button"
      class={`k15-btn liten ${v.valg === forvalgt ? 'k15-btn-primary' : 'k15-btn-secondary'}`}
      disabled={opptatt}
      onclick={() => onvelg(v.valg)}
    >
      {v.tekst}
    </button>
  {/each}
  <button type="button" class="lenke" onclick={() => (egen = !egen)}>Velg dato …</button>
</div>
{#if egen}
  <div class="knapper egen">
    <input aria-label="Dato og klokkeslett" type="datetime-local" bind:value={egen_tid} />
    <button type="button" class="k15-btn k15-btn-primary liten" disabled={opptatt} onclick={bruk_egen}>
      Bruk tiden
    </button>
  </div>
  {#if feil}<p class="feil" role="alert">{feil}</p>{/if}
{/if}

<style>
  .hurtigvalg {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin: 6px 0;
  }
  .egen {
    margin-bottom: 6px;
  }
</style>
