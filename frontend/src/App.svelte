<script lang="ts">
  import { onMount } from 'svelte'
  import { api, ved_bekreft } from './lib/api'
  import { app } from './lib/app.svelte'
  import { nettleseren_kan } from './lib/passkey'
  import { lag_hash, les_rute, SEKSJONER, seksjon_tekst } from './lib/rute'
  import { Sender } from './lib/sender.svelte'
  import type { Meg, Oversikt, PasskeyRad } from './lib/typer'
  import Bekreft from './komponenter/Bekreft.svelte'
  import Firmakort from './komponenter/Firmakort.svelte'
  import GiAdgang from './komponenter/GiAdgang.svelte'
  import MinInnlogging from './komponenter/MinInnlogging.svelte'
  import Palett from './komponenter/Palett.svelte'
  import PasskeyTilbud from './komponenter/PasskeyTilbud.svelte'
  import Passkeyliste from './komponenter/Passkeyliste.svelte'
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
  type MegSvar = Meg | { innlogget: false; passkey_mulig?: boolean }

  let lastet = $state(false)
  let passkey_mulig = $state(false)
  let vis_tilbud = $state(false)
  let hash = $state(window.location.hash || '#/')
  let varsler = $state(0)

  const rute = $derived(les_rute(hash))
  const super_admin = $derived(app.meg?.super_admin ?? false)
  const admin = $derived(app.meg?.admin ?? false)
  // Tilgangsstyringen er bare for super admin.
  const seksjon = $derived(rute.seksjon === 'tilgang' && !super_admin ? 'start' : rute.seksjon)
  const meny = $derived(SEKSJONER.filter((s) => !s.super_admin || super_admin))
  const valgt_person = $derived(rute.skuff?.type === 'person' ? rute.skuff.id : null)
  const valgt_firma = $derived(rute.skuff?.type === 'firma' ? rute.skuff.id : null)

  async function hent_meg() {
    try {
      const svar = await api.hent<MegSvar>('api/meg')
      app.meg = svar.innlogget ? svar : null
      passkey_mulig = svar.passkey_mulig ?? false
    } catch {
      app.meg = null
    }
    lastet = true
    await tilby_passkey()
  }

  // Etter innlogging med SMS: tilby passkey, med mindre personen har en eller
  // har sagt «Ikke nå» den siste måneden.
  async function tilby_passkey() {
    vis_tilbud = false
    const m = app.meg
    if (!m || m.metode !== 'sms' || !m.passkey_mulig || !nettleseren_kan()) return
    const senere = localStorage.getItem('kontakter-passkey-senere')
    if (senere && Date.now() - new Date(senere).getTime() < 30 * 24 * 3600 * 1000) return
    try {
      const svar = await api.hent<{ passkeys: PasskeyRad[] }>('api/passkey')
      vis_tilbud = svar.passkeys.length === 0
    } catch {
      vis_tilbud = false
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
      app.meg = null
      window.location.hash = '#/'
    })
  }

  function lukk_skuff() {
    window.location.hash = lag_hash(seksjon)
  }

  function tast(e: KeyboardEvent) {
    if (!app.meg?.admin) return
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault()
      app.palett = !app.palett
    }
  }

  $effect(() => {
    void app.versjon
    if (!app.meg?.admin) return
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
    ved_bekreft(() => app.be_om_bekreftelse())
    hent_meg()
    return () => {
      window.removeEventListener('hashchange', ved_hash)
      ved_bekreft(null)
    }
  })
</script>

<svelte:window onkeydown={tast} />

<!-- Brødsmulene begynner med en gaffel: det er to veier hit, fra
     hoveddomenet kode15.no og fra driftsdomenet kode15.app. -->
{#snippet gaffel()}
  <span class="gaffel" role="group" aria-label="To veier hit">
    <a href="https://kode15.no">kode15.no</a>
    <a href="https://kode15.app">kode15.app</a>
  </span>
  <svg class="gaffelstrek" viewBox="0 0 30 36" aria-hidden="true">
    <path d="M1 9 C 15 9, 13 18, 27 18" />
    <path d="M1 27 C 15 27, 13 18, 27 18" />
    <circle cx="27" cy="18" r="2.5" />
  </svg>
{/snippet}

<header class="k15-header topplinje">
  <!-- To logoer (Jørn 15.12.2026): hovedlogoen går til kode15.no,
       domenelogoen til kode15.app. Tittelen går til Kontakters startside. -->
  <a href="https://kode15.no" class="logolenke" aria-label="Til kode15.no">
    <img class="k15-logo logo" src="kode15-logo.png" alt="KODE15" />
  </a>
  <a href="https://kode15.app" class="logolenke app" aria-label="Til kode15.app">
    <img class="k15-logo logo" src="kode15-app-logo.png" alt="KODE15.app" />
  </a>
  <h1 class="tittel"><a href="#/">Kontakter</a></h1>
  {#if app.meg && !admin}
    <div class="hoyre">
      <button type="button" class="bruker navneknapp" onclick={() => (app.min_innlogging = true)}>{app.meg.navn}</button>
      <button class="k15-btn k15-btn-secondary liten" type="button" disabled={utlogging.opptatt} onclick={logg_ut}>
        Logg ut
      </button>
    </div>
  {:else if app.meg}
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
      <button type="button" class="bruker navneknapp" title="Min innlogging" onclick={() => (app.min_innlogging = true)}>
        {app.meg.navn}{super_admin ? ' · super admin' : ''}
      </button>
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
    <nav class="k15-smuler" aria-label="Brødsmuler">
      {@render gaffel()}
      <span class="naa" aria-current="page">Kontakter</span>
    </nav>
    <Innlogging ved_innlogget={hent_meg} {passkey_mulig} />
  {:else if !admin}
    <nav class="k15-smuler" aria-label="Brødsmuler">
      {@render gaffel()}
      <span class="naa" aria-current="page">Kontakter</span>
    </nav>
    <section class="k15-card bare-innlogget">
      <span class="k15-kicker">KODE15</span>
      <h2>Du er logget inn, {app.meg.navn}</h2>
      <p>
        Innloggingen gjelder tjenestene til KODE15. Du har ingen adminrolle, så du har ikke tilgang til selve
        Kontakter.
      </p>
      <h3>Passkeys</h3>
      <p class="svak">Logg inn med fingeravtrykk, ansikt eller PIN i stedet for kode på SMS.</p>
      <Passkeyliste />
    </section>
  {:else}
    {#if vis_tilbud}<PasskeyTilbud onferdig={() => (vis_tilbud = false)} />{/if}
    <nav class="k15-smuler" aria-label="Brødsmuler">
      {@render gaffel()}
      {#if seksjon === 'start'}
        <span class="naa" aria-current="page">Kontakter</span>
      {:else}
        <a href="#/">Kontakter</a>
      {/if}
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

{#if app.meg && app.min_innlogging}
  <MinInnlogging onlukk={() => (app.min_innlogging = false)} />
{/if}
{#if app.bekreft}
  <Bekreft ferdig={app.bekreft} />
{/if}

<Toaster />

<style>
  .bare-innlogget {
    max-width: 560px;
    margin: 0 auto;
  }
  .bare-innlogget h3 {
    margin: 18px 0 4px;
  }
  .navneknapp {
    background: none;
    border: none;
    padding: 0;
    cursor: pointer;
    font: inherit;
    text-decoration: underline dotted;
    text-underline-offset: 3px;
  }
</style>
