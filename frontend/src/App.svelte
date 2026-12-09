<script lang="ts">
  import { onMount } from 'svelte'
  import { api } from './lib/api'
  import Innlogging from './visninger/Innlogging.svelte'

  type Meg = { id: number; navn: string; nokkel_koblet: boolean }

  let meg = $state<Meg | null>(null)
  let lastet = $state(false)
  let rute = $state(window.location.hash || '#/')

  async function hent_meg() {
    try {
      meg = await api.hent<Meg>('api/meg')
    } catch {
      meg = null
    }
    lastet = true
    if (meg && !rute.startsWith('#/personer')) {
      window.location.hash = '#/personer'
    }
  }

  async function logg_ut() {
    try {
      await api.post('api/utlogging')
    } catch {
      // Sesjonen er alt borte.
    }
    meg = null
    window.location.hash = '#/'
  }

  onMount(() => {
    const ved_hash = () => (rute = window.location.hash || '#/')
    window.addEventListener('hashchange', ved_hash)
    hent_meg()
    return () => window.removeEventListener('hashchange', ved_hash)
  })
</script>

<header class="k15-header topplinje">
  <a href="https://kode15.app" class="logolenke">
    <img class="k15-logo logo" src="kode15-app-logo.png" alt="KODE15" />
  </a>
  <h1 class="tittel">Kontakter</h1>
  {#if meg}
    <span class="bruker">{meg.navn}</span>
    <button class="k15-btn k15-btn-secondary" type="button" onclick={logg_ut}>Logg ut</button>
  {/if}
</header>

<main class="innhold">
  {#if !lastet}
    <p>Laster …</p>
  {:else if !meg}
    <Innlogging ved_innlogget={hent_meg} />
  {:else}
    <section class="k15-card">
      <h2>Personer</h2>
      <p>Registeret kommer i neste steg.</p>
    </section>
  {/if}
</main>

<style>
  .bruker {
    margin-left: auto;
    color: var(--k15-tekst);
  }
</style>
