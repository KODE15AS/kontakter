<script lang="ts">
  import { api, melding } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { person_merke } from '../lib/status'
  import { treff } from '../lib/sok'
  import type { PersonRad } from '../lib/typer'
  import Merke from '../komponenter/Merke.svelte'

  let { valgt = null }: { valgt?: number | null } = $props()

  type Utvalg = 'aktive' | 'i-dag' | 'uten-rolle' | 'deaktiverte' | 'alle'
  const UTVALG: { u: Utvalg; tekst: string }[] = [
    { u: 'aktive', tekst: 'Aktive' },
    { u: 'i-dag', tekst: 'Utløper i dag' },
    { u: 'uten-rolle', tekst: 'Uten rolle' },
    { u: 'deaktiverte', tekst: 'Deaktiverte' },
    { u: 'alle', tekst: 'Alle' },
  ]

  let personer = $state<PersonRad[]>([])
  let lastet = $state(false)
  let feil = $state('')
  let sok = $state('')
  let utvalg = $state<Utvalg>('aktive')
  let rolle = $state('')
  let firma = $state('')
  let felt: HTMLInputElement | undefined = $state()

  const roller = $derived([...new Set(personer.flatMap((p) => p.roller))].sort((a, b) => a.localeCompare(b, 'nb')))
  const firmaer = $derived(
    [...new Map(personer.flatMap((p) => p.firmaer).map((f) => [f.id, f])).values()]
      .filter((f) => !f.privat)
      .sort((a, b) => a.navn.localeCompare(b.navn, 'nb')),
  )

  const vist = $derived(
    personer.filter((p) => {
      if (utvalg === 'aktive' && !p.aktiv) return false
      if (utvalg === 'i-dag' && !(p.aktiv && p.utloper_i_dag)) return false
      if (utvalg === 'uten-rolle' && !(p.aktiv && p.roller.length === 0)) return false
      if (utvalg === 'deaktiverte' && p.aktiv) return false
      if (rolle && !p.roller.includes(rolle)) return false
      if (firma && !p.firmaer.some((f) => String(f.id) === firma)) return false
      return treff(sok, [p.navn, p.mobil, p.epost, ...p.firmaer.map((f) => f.navn), ...p.roller])
    }),
  )

  function apne(id: number) {
    window.location.hash = `#/personer/${id}`
  }

  function tast(e: KeyboardEvent) {
    const mal = e.target as HTMLElement
    if (e.key === '/' && !['INPUT', 'TEXTAREA', 'SELECT'].includes(mal.tagName)) {
      e.preventDefault()
      felt?.focus()
    }
  }

  $effect(() => {
    void app.versjon
    api
      .hent<PersonRad[]>('api/personer')
      .then((p) => {
        personer = p
        lastet = true
      })
      .catch((x) => (feil = melding(x)))
  })
</script>

<svelte:window onkeydown={tast} />

<div class="hode">
  <h2>Personer</h2>
  <div class="handlinger">
    <button type="button" class="k15-btn k15-btn-primary" onclick={() => (app.gi_adgang = { ny_person: true })}>
      Ny person
    </button>
  </div>
</div>

<div class="filterlinje">
  <input
    bind:this={felt}
    type="search"
    placeholder="Søk på navn, mobil, e-post, firma eller rolle  ( / )"
    aria-label="Søk i personer"
    bind:value={sok}
  />
  {#if roller.length > 0}
    <select aria-label="Rolle" bind:value={rolle}>
      <option value="">Alle roller</option>
      {#each roller as r}<option value={r}>{r}</option>{/each}
    </select>
  {/if}
  {#if firmaer.length > 1}
    <select aria-label="Firma" bind:value={firma}>
      <option value="">Alle firmaer</option>
      {#each firmaer as f (f.id)}<option value={String(f.id)}>{f.navn}</option>{/each}
    </select>
  {/if}
</div>
<div class="filterlinje" role="group" aria-label="Utvalg">
  {#each UTVALG as x (x.u)}
    <button type="button" class={`brikke ${utvalg === x.u ? 'pa' : ''}`} aria-pressed={utvalg === x.u} onclick={() => (utvalg = x.u)}>
      {x.tekst}
    </button>
  {/each}
  <span class="svak teller-tekst">Viser {vist.length} av {personer.length}</span>
</div>

{#if feil}<p class="feil" role="alert">{feil}</p>{/if}

<div class="k15-card kort-tabell">
  <table class="tabell">
    <thead>
      <tr>
        <th>Navn</th>
        <th class="skjul-smal">Mobil / e-post</th>
        <th class="skjul-smal">Firma</th>
        <th>Roller</th>
        <th>Status</th>
      </tr>
    </thead>
    <tbody>
      {#each vist as p (p.id)}
        <tr
          class="klikk"
          class:valgt={valgt === p.id}
          class:inaktiv={!p.aktiv}
          onclick={() => apne(p.id)}
        >
          <td><a href={`#/personer/${p.id}`} onclick={(e) => e.stopPropagation()}>{p.navn}</a></td>
          <td class="skjul-smal">{p.mobil ?? p.epost ?? ''}</td>
          <td class="skjul-smal">{p.firmaer.map((f) => f.navn).join(', ')}</td>
          <td>{#each p.roller as r}<span class="etikett">{r}</span>{/each}</td>
          <td><Merke merke={person_merke(p)} /></td>
        </tr>
      {:else}
        <tr>
          <td colspan="5" class="tom">
            {#if !lastet}Laster …{:else if personer.length === 0}Ingen personer ennå. Trykk «Ny person» for å legge til den første.{:else}Ingen treff.{/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .teller-tekst {
    margin-left: auto;
  }
  td a {
    color: var(--k15-tekst);
    text-decoration: none;
    font-weight: 600;
  }
  td a:hover {
    text-decoration: underline;
  }
</style>
