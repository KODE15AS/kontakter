<script lang="ts">
  import { onMount } from 'svelte'
  import { api } from './lib/api'
  import { Sender } from './lib/sender.svelte'
  import Innlogging from './visninger/Innlogging.svelte'
  import Personer from './visninger/Personer.svelte'
  import Personkort from './visninger/Personkort.svelte'
  import NyPerson from './visninger/NyPerson.svelte'
  import Firmaer from './visninger/Firmaer.svelte'
  import Firma from './visninger/Firma.svelte'
  import Adgangsgrupper from './visninger/Adgangsgrupper.svelte'
  import Logg from './visninger/Logg.svelte'

  // `api/meg` svarer 200 også uten sesjon, med `innlogget: false`, så
  // innloggingssiden gir ingen feil i nettleseren.
  type Meg = { innlogget: true; id: number; navn: string; nokkel_koblet: boolean }
  type MegSvar = Meg | { innlogget: false }

  let meg = $state<Meg | null>(null)
  let lastet = $state(false)
  let rute = $state(window.location.hash || '#/')

  const RUTER = ['#/personer', '#/ny-person', '#/firmaer', '#/adgangsgrupper', '#/logg']

  function gyldig_rute(r: string): boolean {
    return RUTER.includes(r) || /^#\/(personer|firmaer)\/\d+$/.test(r)
  }

  const id_i_rute = $derived(Number(rute.split('/')[2] ?? 0))

  async function hent_meg() {
    try {
      const svar = await api.hent<MegSvar>('api/meg')
      meg = svar.innlogget ? svar : null
    } catch {
      meg = null
    }
    lastet = true
    if (meg && !gyldig_rute(rute)) {
      window.location.hash = '#/personer'
    }
  }

  const utlogging = new Sender()

  async function logg_ut() {
    await utlogging.send(async () => {
      try {
        await api.post('api/utlogging')
      } catch {
        // Sesjonen er alt borte.
      }
      meg = null
      window.location.hash = '#/'
    })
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
    <nav class="meny">
      <a href="#/personer">Personer</a>
      <a href="#/firmaer">Firmaer</a>
      <a href="#/adgangsgrupper">Adgangsgrupper</a>
      <a href="#/logg">Logg</a>
    </nav>
    <span class="bruker">{meg.navn}</span>
    <button class="k15-btn k15-btn-secondary" type="button" disabled={utlogging.opptatt} onclick={logg_ut}>
      Logg ut
    </button>
  {/if}
</header>

<main class="innhold">
  {#if !lastet}
    <p>Laster …</p>
  {:else if !meg}
    <Innlogging ved_innlogget={hent_meg} />
  {:else}
    {#if rute === '#/ny-person'}
      <NyPerson />
    {:else if rute === '#/firmaer'}
      <Firmaer />
    {:else if rute.startsWith('#/firmaer/')}
      {#key id_i_rute}<Firma id={id_i_rute} />{/key}
    {:else if rute === '#/adgangsgrupper'}
      <Adgangsgrupper />
    {:else if rute === '#/logg'}
      <Logg />
    {:else if rute.startsWith('#/personer/')}
      {#key id_i_rute}<Personkort id={id_i_rute} />{/key}
    {:else}
      <Personer />
    {/if}
  {/if}
</main>

<style>
  .meny {
    display: flex;
    gap: 16px;
    margin-left: 16px;
  }
  .bruker {
    margin-left: auto;
    color: var(--k15-tekst);
  }
</style>
