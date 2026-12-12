<script lang="ts">
  import { api, melding } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { Sender } from '../lib/sender.svelte'
  import { siden } from '../lib/tid'
  import type { Synkresultat, Varsel } from '../lib/typer'
  import Merke from '../komponenter/Merke.svelte'

  let varsler = $state<Varsel[]>([])
  let lastet = $state(false)
  let feil = $state('')
  const sender = new Sender()

  const TYPER: Record<string, string> = {
    'fiken-orgnr': 'Fiken',
    'fiken-borte': 'Fiken',
    'fiken-feil': 'Fiken',
    'nokkel-endret': 'Nøkkel',
  }

  function kilde(type: string): string {
    return TYPER[type] ?? (type.startsWith('fiken') ? 'Fiken' : type.startsWith('nokkel') ? 'Nøkkel' : 'Kontakter')
  }

  async function lost(v: Varsel) {
    await sender.send(async () => {
      try {
        await api.post(`api/varsler/${v.id}/lost`)
        varsler = varsler.filter((x) => x.id !== v.id)
        app.toast('Varselet er løst')
        app.endret()
      } catch (x) {
        app.toast(melding(x), 'feil')
      }
    })
  }

  async function synk() {
    await sender.send(async () => {
      try {
        const r = await api.post<Synkresultat>('api/fiken/synk')
        app.toast(
          `Synket med Fiken: ${r.kontakter} kontakter, ${r.firmaer_laget + r.personer_laget} nye, ${r.lagt_i_fiken} lagt i Fiken, ${r.varsler} nye varsler`,
        )
        app.endret()
      } catch (x) {
        app.toast(melding(x), 'feil')
      }
    })
  }

  $effect(() => {
    void app.versjon
    api
      .hent<Varsel[]>('api/varsler')
      .then((v) => {
        varsler = v
        lastet = true
      })
      .catch((x) => (feil = melding(x)))
  })
</script>

<div class="hode">
  <h2>Varsler</h2>
  {#if app.meg?.super_admin && app.meg.fiken_koblet}
    <div class="handlinger">
      <button type="button" class="k15-btn k15-btn-secondary" disabled={sender.opptatt} onclick={synk}>
        Synk med Fiken nå
      </button>
    </div>
  {/if}
</div>

{#if feil}<p class="feil" role="alert">{feil}</p>{/if}

{#if lastet && varsler.length === 0}
  <div class="k15-card tom">
    <Merke merke={{ signal: 'gronn', tekst: 'Alt i orden' }} />
    <p>Ingen åpne varsler. Avvik fra Fiken og meldinger Nøkkel ikke fikk, vises her.</p>
  </div>
{:else}
  <ul class="varsler">
    {#each varsler as v (v.id)}
      <li class="k15-card varsel">
        <div class="rad">
          <Merke merke={{ signal: v.type === 'nokkel-endret' ? 'rod' : 'gul', tekst: kilde(v.type) }} />
          <span class="svak">{siden(v.tid)}</span>
          <button
            type="button"
            class="k15-btn k15-btn-secondary liten hoyre"
            disabled={sender.opptatt}
            onclick={() => lost(v)}
          >
            Løst
          </button>
        </div>
        <p class="tekst">{v.tekst}</p>
        <div class="rad lenker">
          {#if v.person_id}<a href={`#/personer/${v.person_id}`}>{v.person_navn}</a>{/if}
          {#if v.firma_id}<a href={`#/firmaer/${v.firma_id}`}>{v.firma_navn}</a>{/if}
        </div>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .varsler {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .varsel {
    padding: 14px 18px;
  }
  .rad {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .hoyre {
    margin-left: auto;
  }
  .tekst {
    margin: 8px 0 4px;
    color: var(--k15-tekst);
  }
  .lenker a {
    color: var(--k15-blaagraa-mork);
    font-size: 14px;
  }
</style>
