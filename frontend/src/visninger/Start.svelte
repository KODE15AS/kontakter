<script lang="ts">
  import { api, melding } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { tildeling_merke } from '../lib/status'
  import { kl, siden } from '../lib/tid'
  import type { Oversikt, Varsel } from '../lib/typer'
  import Merke from '../komponenter/Merke.svelte'

  let oversikt = $state<Oversikt | null>(null)
  let varsler = $state<Varsel[]>([])
  let feil = $state('')

  function hilsen(): string {
    const t = Number(new Date().toLocaleString('en-GB', { timeZone: 'Europe/Oslo', hour: 'numeric', hourCycle: 'h23' }))
    if (t < 5) return 'God natt'
    if (t < 10) return 'God morgen'
    if (t < 18) return 'God dag'
    return 'God kveld'
  }

  const fornavn = $derived((app.meg?.navn ?? '').split(' ')[0])

  $effect(() => {
    void app.versjon
    Promise.all([api.hent<Oversikt>('api/oversikt'), api.hent<Varsel[]>('api/varsler')])
      .then(([o, v]) => {
        oversikt = o
        varsler = v
      })
      .catch((x) => (feil = melding(x)))
  })
</script>

<div class="hode">
  <div>
    <span class="k15-kicker">I dag</span>
    <h2>{hilsen()}, {fornavn}</h2>
  </div>
  <div class="handlinger">
    <button type="button" class="k15-btn k15-btn-primary" onclick={() => (app.gi_adgang = {})}>Gi adgang</button>
  </div>
</div>

{#if feil}<p class="feil" role="alert">{feil}</p>{/if}

{#if oversikt}
  <div class="k15-ruter ruter">
    <a class="k15-rute" href="#/personer">
      <span class="k15-nummer">01</span>
      <span class="tall">{oversikt.personer}</span>
      <h3>Personer</h3>
      <p>Aktive personer du forvalter</p>
    </a>
    <a class="k15-rute" href="#/firmaer">
      <span class="k15-nummer">02</span>
      <span class="tall">{oversikt.firmaer}</span>
      <h3>Firmaer</h3>
      <p>Aktive firmaer</p>
    </a>
    <a class="k15-rute" href="#/varsler">
      <span class="k15-nummer">03</span>
      <span class="tall">{oversikt.varsler}</span>
      <h3>Varsler</h3>
      <p>{oversikt.varsler === 0 ? 'Ingenting venter' : 'Venter på deg'}</p>
    </a>
    <a class="k15-rute" href="#/logg">
      <span class="k15-nummer">04</span>
      <span class="tall">{oversikt.utloper_i_dag.length}</span>
      <h3>Utløper i dag</h3>
      <p>Roller som slutter før midnatt</p>
    </a>
  </div>

  <div class="to-kol">
    <section class="k15-card">
      <h3>Utløper i dag</h3>
      {#if oversikt.utloper_i_dag.length === 0}
        <p class="svak">Ingen roller utløper i dag.</p>
      {:else}
        <ul class="liste">
          {#each oversikt.utloper_i_dag as t (t.id)}
            <li>
              <a class="linje" href={`#/personer/${t.person_id}`}>
                <span class="kl">{kl(t.gyldig_til!)}</span>
                <span class="hvem"><strong>{t.person_navn}</strong> <span class="svak">{t.rolle_navn} i {t.firma_navn}</span></span>
                <Merke merke={tildeling_merke(t.gyldig_til)} />
              </a>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section class="k15-card">
      <h3>Varsler</h3>
      {#if varsler.length === 0}
        <p class="svak">Ingen åpne varsler.</p>
      {:else}
        <ul class="liste">
          {#each varsler.slice(0, 4) as v (v.id)}
            <li>
              <a class="linje" href="#/varsler">
                <Merke merke={{ signal: 'rod', tekst: 'Varsel' }} />
                <span class="hvem">{v.tekst}</span>
                <span class="svak">{siden(v.tid)}</span>
              </a>
            </li>
          {/each}
        </ul>
        {#if varsler.length > 4}<a href="#/varsler">Alle {varsler.length} varsler</a>{/if}
      {/if}
    </section>
  </div>
{:else if !feil}
  <p>Laster …</p>
{/if}

<style>
  .ruter {
    margin-bottom: 20px;
  }
  .ruter h3 {
    font-size: 16px;
  }
  .to-kol {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
  .to-kol h3 {
    margin: 0 0 10px;
  }
  .linje {
    display: flex;
    align-items: center;
    gap: 12px;
    text-decoration: none;
    color: var(--k15-tekst);
  }
  .linje:hover .hvem {
    text-decoration: underline;
  }
  .hvem {
    flex: 1;
  }
  .kl {
    font-family: var(--k15-font-heading);
    color: var(--k15-blaagraa-mork);
    min-width: 46px;
  }
  @media (max-width: 800px) {
    .to-kol {
      grid-template-columns: 1fr;
    }
  }
</style>
