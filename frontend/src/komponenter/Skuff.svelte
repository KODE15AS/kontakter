<script lang="ts">
  import type { Snippet } from 'svelte'

  let {
    tittel,
    kicker = '',
    onlukk,
    children,
    handlinger,
  }: {
    tittel: string
    kicker?: string
    onlukk: () => void
    children: Snippet
    handlinger?: Snippet
  } = $props()

  let panel: HTMLElement | undefined = $state()

  // Med to skuffer oppå hverandre lukker Esc bare den øverste.
  function tast(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented) return
    const alle = document.querySelectorAll('.skuff')
    if (alle[alle.length - 1] !== panel) return
    e.preventDefault()
    onlukk()
  }

  $effect(() => {
    panel?.focus()
  })
</script>

<svelte:window onkeydown={tast} />

<div class="skuff-bak" onclick={onlukk} aria-hidden="true"></div>
<div class="skuff" role="dialog" aria-modal="true" aria-label={tittel} tabindex="-1" bind:this={panel}>
  <div class="skuff-topp">
    <div>
      {#if kicker}<span class="k15-kicker">{kicker}</span>{/if}
      <h2>{tittel}</h2>
    </div>
    {@render handlinger?.()}
    <button type="button" class="k15-btn k15-btn-secondary liten lukk" onclick={onlukk} aria-label="Lukk">
      Lukk
    </button>
  </div>
  <div class="skuff-innhold">
    {@render children()}
  </div>
</div>
