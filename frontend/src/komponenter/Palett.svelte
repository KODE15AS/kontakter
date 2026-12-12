<script lang="ts">
  import { onMount } from 'svelte'
  import { api } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { lag_hash, SEKSJONER } from '../lib/rute'
  import { treff } from '../lib/sok'
  import type { FirmaRad, PersonRad } from '../lib/typer'

  type Valg = { nokkel: string; tekst: string; type: string; sok: (string | null)[]; gjor: () => void }

  let sok = $state('')
  let valgt = $state(0)
  let personer = $state<PersonRad[]>([])
  let firmaer = $state<FirmaRad[]>([])
  let felt: HTMLInputElement | undefined = $state()

  function ga(hash: string) {
    window.location.hash = hash
  }

  const faste = $derived<Valg[]>([
    {
      nokkel: 'gi',
      tekst: 'Gi adgang …',
      type: 'Handling',
      sok: ['gi adgang rolle ny person'],
      gjor: () => (app.gi_adgang = {}),
    },
    ...SEKSJONER.filter((s) => !s.super_admin || app.meg?.super_admin).map((s) => ({
      nokkel: `s-${s.seksjon}`,
      tekst: s.tekst,
      type: 'Gå til',
      sok: [s.tekst],
      gjor: () => ga(lag_hash(s.seksjon)),
    })),
  ])

  const alle = $derived<Valg[]>([
    ...faste,
    ...personer.map((p) => ({
      nokkel: `p-${p.id}`,
      tekst: p.aktiv ? p.navn : `${p.navn} (deaktivert)`,
      type: p.firmaer.map((f) => f.navn).join(', ') || 'Person',
      sok: [p.navn, p.mobil, p.epost, ...p.firmaer.map((f) => f.navn)],
      gjor: () => ga(`#/personer/${p.id}`),
    })),
    ...firmaer
      .filter((f) => !f.privat)
      .map((f) => ({
        nokkel: `f-${f.id}`,
        tekst: f.navn,
        type: 'Firma',
        sok: [f.navn, f.orgnr],
        gjor: () => ga(`#/firmaer/${f.id}`),
      })),
  ])

  const liste = $derived(sok.trim() === '' ? faste : alle.filter((v) => treff(sok, v.sok)).slice(0, 12))

  $effect(() => {
    void sok
    valgt = 0
  })

  function lukk() {
    app.palett = false
  }

  function velg(v: Valg | undefined) {
    if (!v) return
    lukk()
    v.gjor()
  }

  function tast(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault()
      valgt = Math.min(valgt + 1, liste.length - 1)
    } else if (e.key === 'ArrowUp') {
      e.preventDefault()
      valgt = Math.max(valgt - 1, 0)
    } else if (e.key === 'Enter') {
      e.preventDefault()
      velg(liste[valgt])
    } else if (e.key === 'Escape') {
      e.preventDefault()
      lukk()
    }
  }

  onMount(async () => {
    felt?.focus()
    try {
      ;[personer, firmaer] = await Promise.all([
        api.hent<PersonRad[]>('api/personer'),
        api.hent<FirmaRad[]>('api/firmaer'),
      ])
    } catch {
      // Paletten virker med de faste valgene.
    }
  })
</script>

<div class="palett-bak" onclick={lukk} role="presentation">
  <div
    class="palett"
    role="dialog"
    aria-modal="true"
    aria-label="Søk og gå til"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={tast}
  >
    <input
      bind:this={felt}
      bind:value={sok}
      type="search"
      placeholder="Søk etter person, firma eller handling …"
      aria-label="Søk"
      autocomplete="off"
    />
    <ul role="listbox" aria-label="Treff">
      {#each liste as v, i (v.nokkel)}
        <li role="option" aria-selected={i === valgt}>
          <button type="button" class:valgt={i === valgt} onmouseenter={() => (valgt = i)} onclick={() => velg(v)}>
            <span>{v.tekst}</span>
            <span class="type">{v.type}</span>
          </button>
        </li>
      {:else}
        <li class="tom">Ingen treff</li>
      {/each}
    </ul>
  </div>
</div>
