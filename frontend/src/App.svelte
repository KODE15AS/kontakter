<script lang="ts">
  import { onMount } from 'svelte'
  import { api } from './lib/api'
  import { app } from './lib/app.svelte'
  import { lag_hash, les_rute, SEKSJONER, seksjon_tekst } from './lib/rute'
  import { Sender } from './lib/sender.svelte'
  import type { Meg, Oversikt } from './lib/typer'
  import Firmakort from './komponenter/Firmakort.svelte'
  import GiAdgang from './komponenter/GiAdgang.svelte'
  import Palett from './komponenter/Palett.svelte'
  import Personkort from './komponenter/Personkort.svelte'
  import Toaster from './komponenter/Toaster.svelte'
  import Firmaer from './visninger/Firmaer.svelte'
  import Innlogging from './visninger/Innlogging.svelte'
  import Logg from './visninger/Logg.svelte'
  import Personer from './visninger/Personer.svelte'
  import Start from './visninger/Start.svelte'
  import Tilgang from './visninger/Tilgang.svelte'
  import Varsler from './visninger/Varsler.svelte'

  // `api/meg` svarer 200 også uten sesjon, med `innlogget: false`, så
  // innloggingssiden gir ingen feil i nettleseren.
  type MegSvar = Meg | { innlogget: false }

  let lastet = $state(false)
  let hash = $state(window.location.hash || '#/')
  let varsler = $state(0)

  const rute = $derived(les_rute(hash))
  const super_admin = $derived(app.meg?.super_admin ?? false)
  // Tilgangsstyringen er bare for super admin.
  const seksjon = $derived(rute.seksjon === 'tilgang' && !super_admin ? 'start' : rute.seksjon)
  const meny = $derived(SEKSJONER.filter((s) => !s.super_admin || super_admin))
  const valgt_person = $derived(rute.skuff?.type === 'person' ? rute.skuff.id : null)
  const valgt_firma = $derived(rute.skuff?.type === 'firma' ? rute.skuff.id : null)

  async function hent_meg() {
    try {
      const svar = await api.hent<MegSvar>('api/meg')
      app.meg = svar.innlogget ? svar : null
    } catch {
      app.meg = null
    }
    lastet = true
  }

  const utlogging = new Sender()

  async function logg_ut() {
    await utlogging.send(async () => {
      try {
        await api.post('api/utlogging')
      } catch {
        // Sesjonen er alt borte.
      }
      app.meg = null
      window.location.hash = '#/'
    })
  }

  function lukk_skuff() {
    window.location.hash = lag_hash(seksjon)
  }

  function tast(e: KeyboardEvent) {
    if (!app.meg) return
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault()
      app.palett = !app.palett
    }
  }

  $effect(() => {
    void app.versjon
    if (!app.meg) return
    api
      .hent<Oversikt>('api/oversikt')
      .then((o) => (varsler = o.varsler))
      .catch(() => {})
  })

  onMount(() => {
    const ved_hash = () => {
      hash = window.location.hash || '#/'
      app.palett = false
      app.gi_adgang = null
    }
    window.addEventListener('hashchange', ved_hash)
    hent_meg()
    return () => window.removeEventListener('hashchange', ved_hash)
  })
</script>

<svelte:window onkeydown={tast} />

<header class="k15-header topplinje">
  <a href="#/" class="logolenke">
    <img class="k15-logo logo" src="kode15-app-logo.png" alt="KODE15" />
  </a>
  <h1 class="tittel">Kontakter</h1>
  {#if app.meg}
    <nav class="meny" aria-label="Hovedmeny">
      {#each meny as s (s.seksjon)}
        <a href={lag_hash(s.seksjon)} class:aktiv={seksjon === s.seksjon} aria-current={seksjon === s.seksjon ? 'page' : undefined}>
          {s.tekst}
          {#if s.seksjon === 'varsler' && varsler > 0}<span class="teller" aria-label={`${varsler} åpne`}>{varsler}</span>{/if}
        </a>
      {/each}
    </nav>
    <div class="hoyre">
      <button type="button" class="sokeknapp" onclick={() => (app.palett = true)} aria-label="Søk (Ctrl+K)">
        <span class="tekst">Søk …</span><kbd>Ctrl K</kbd>
      </button>
      <span class="bruker">{app.meg.navn}{super_admin ? ' · super admin' : ''}</span>
      <button
        class="k15-btn k15-btn-secondary liten"
        type="button"
        title={`Logget inn som ${app.meg.navn}`}
        disabled={utlogging.opptatt}
        onclick={logg_ut}
      >
        Logg ut
      </button>
    </div>
  {/if}
</header>

<main class="innhold">
  {#if !lastet}
    <p>Laster …</p>
  {:else if !app.meg}
    <Innlogging ved_innlogget={hent_meg} />
  {:else}
    <nav class="k15-smuler" aria-label="Brødsmuler">
      <a href="#/">Kontakter</a>
      {#if seksjon !== 'start'}
        <span class="skille">/</span>
        {#if rute.skuff}
          <a href={lag_hash(seksjon)}>{seksjon_tekst(seksjon)}</a>
          <span class="skille">/</span>
          <span class="naa">{rute.skuff.type === 'person' ? 'Personkort' : 'Firmakort'}</span>
        {:else}
          <span class="naa">{seksjon_tekst(seksjon)}</span>
        {/if}
      {/if}
    </nav>

    {#if seksjon === 'personer'}
      <Personer valgt={valgt_person} />
    {:else if seksjon === 'firmaer'}
      <Firmaer valgt={valgt_firma} />
    {:else if seksjon === 'varsler'}
      <Varsler />
    {:else if seksjon === 'tilgang'}
      <Tilgang fane={rute.fane} />
    {:else if seksjon === 'logg'}
      <Logg />
    {:else}
      <Start />
    {/if}

    {#if valgt_person !== null}
      {#key valgt_person}<Personkort id={valgt_person} onlukk={lukk_skuff} />{/key}
    {:else if valgt_firma !== null}
      {#key valgt_firma}<Firmakort id={valgt_firma} onlukk={lukk_skuff} />{/key}
    {/if}

    {#if app.gi_adgang}
      <GiAdgang person_id={app.gi_adgang.person_id} firma_id={app.gi_adgang.firma_id} />
    {/if}

    {#if app.palett}
      <Palett />
    {/if}
  {/if}
</main>

<Toaster />
