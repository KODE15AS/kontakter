<script lang="ts">
  import { api, melding } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { Sender } from '../lib/sender.svelte'
  import { person_merke } from '../lib/status'
  import { felt_for } from '../lib/tid'
  import type { Firma, Grupper } from '../lib/typer'
  import Merke from './Merke.svelte'
  import Skuff from './Skuff.svelte'

  let { id, onlukk }: { id: number; onlukk: () => void } = $props()

  let firma = $state<Firma | null>(null)
  let feil = $state('')
  let redigerer = $state(false)
  let navn = $state('')
  let orgnr = $state('')
  let grupper = $state<number[]>([])
  let alle_grupper = $state<Grupper | null>(null)
  let skjemafeil = $state('')
  let vis_inaktive = $state(false)
  const sender = new Sender()

  const super_admin = $derived(app.meg?.super_admin ?? false)
  const felt = $derived(felt_for(skjemafeil))
  const personer = $derived((firma?.personer ?? []).filter((p) => vis_inaktive || p.aktiv))
  const inaktive = $derived((firma?.personer ?? []).filter((p) => !p.aktiv).length)

  async function last() {
    try {
      firma = await api.hent<Firma>(`api/firmaer/${id}`)
    } catch (x) {
      feil = melding(x)
    }
  }

  async function rediger() {
    if (!firma) return
    navn = firma.navn
    orgnr = firma.orgnr ?? ''
    grupper = firma.grupper.map((g) => g.id)
    skjemafeil = ''
    redigerer = true
    if (!alle_grupper) {
      try {
        alle_grupper = await api.hent<Grupper>('api/grupper')
      } catch (x) {
        skjemafeil = melding(x)
      }
    }
  }

  async function lagre(e: Event) {
    e.preventDefault()
    await sender.send(async () => {
      skjemafeil = ''
      try {
        firma = await api.put<Firma>(`api/firmaer/${id}`, { navn, orgnr: orgnr || null, grupper })
        redigerer = false
        app.toast('Lagret')
        app.endret()
      } catch (x) {
        skjemafeil = melding(x)
      }
    })
  }

  async function sett_aktiv(aktiv: boolean) {
    await sender.send(async () => {
      try {
        firma = await api.put<Firma>(`api/firmaer/${id}`, { aktiv })
        app.toast(aktiv ? 'Firmaet er aktivert' : 'Firmaet er deaktivert')
        app.endret()
      } catch (x) {
        app.toast(melding(x), 'feil')
      }
    })
  }

  $effect(() => {
    void id
    void app.versjon
    last()
  })
</script>

<Skuff tittel={firma?.navn ?? 'Firma'} kicker={firma?.privat ? 'Privatperson' : 'Firma'} {onlukk}>
  {#snippet handlinger()}
    {#if firma?.aktiv}
      <button type="button" class="k15-btn k15-btn-primary liten" onclick={() => (app.gi_adgang = { firma_id: id })}>
        Gi adgang
      </button>
    {/if}
  {/snippet}

  {#if !firma}
    {#if feil}<p class="feil" role="alert">{feil}</p>{:else}<p>Laster …</p>{/if}
  {:else}
    <section class="blokk">
      <div class="rad">
        <Merke merke={firma.aktiv ? { signal: 'gronn', tekst: 'Aktivt' } : { signal: 'gra', tekst: 'Deaktivert' }} />
        {#if firma.fiken_kontakt_id}<span class="etikett">i Fiken</span>{/if}
        {#each firma.grupper as g (g.id)}<span class="etikett">{g.navn}</span>{/each}
        {#if super_admin && !redigerer}
          <button type="button" class="lenke hoyre" onclick={rediger}>Rediger</button>
        {/if}
      </div>
      {#if redigerer}
        <form class="skjema redigering" onsubmit={lagre}>
          <div class="to">
            <div class="felt">
              <label for="fk-navn">Navn</label>
              <input id="fk-navn" bind:value={navn} />
              {#if felt === 'navn'}<p class="feil" role="alert">{skjemafeil}</p>{/if}
            </div>
            <div class="felt">
              <label for="fk-orgnr">Organisasjonsnummer</label>
              <input id="fk-orgnr" inputmode="numeric" bind:value={orgnr} />
              {#if felt === 'orgnr'}<p class="feil" role="alert">{skjemafeil}</p>{/if}
            </div>
          </div>
          {#if alle_grupper}
            <fieldset class="grupper">
              <legend>Grupper (hvilke roller firmaet kan gi)</legend>
              {#each alle_grupper.grupper as g (g.id)}
                <label class="valg"><input type="checkbox" value={g.id} bind:group={grupper} /> {g.navn}</label>
              {/each}
            </fieldset>
          {/if}
          {#if skjemafeil && !['navn', 'orgnr'].includes(felt)}<p class="feil" role="alert">{skjemafeil}</p>{/if}
          <div class="knapper">
            <button class="k15-btn k15-btn-primary liten" type="submit" disabled={sender.opptatt}>Lagre</button>
            <button class="k15-btn k15-btn-secondary liten" type="button" onclick={() => (redigerer = false)}>
              Avbryt
            </button>
          </div>
        </form>
      {:else}
        <dl class="kontakt">
          <dt>Org.nr.</dt>
          <dd>{firma.orgnr ?? '–'}</dd>
        </dl>
      {/if}
    </section>

    <section class="blokk">
      <div class="rad">
        <h3>Personer ({firma.personer.filter((p) => p.aktiv).length})</h3>
        {#if inaktive > 0}
          <button type="button" class="lenke hoyre" onclick={() => (vis_inaktive = !vis_inaktive)}>
            {vis_inaktive ? 'Skjul' : 'Vis'} deaktiverte ({inaktive})
          </button>
        {/if}
      </div>
      {#if personer.length === 0}
        <p class="svak">Ingen personer.</p>
      {:else}
        <ul class="liste">
          {#each personer as p (p.id)}
            <li>
              <a class="person" href={`#/personer/${p.id}`}>
                <span class="navn">{p.navn}</span>
                <span class="svak">{p.roller.join(', ') || 'ingen rolle'}</span>
                <span class="hoyre">
                  <Merke merke={person_merke({ aktiv: p.aktiv, roller: p.roller, utloper_i_dag: null })} />
                </span>
              </a>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section class="blokk">
      <h3>Roller du kan gi her</h3>
      {#if firma.roller_kan_gis.length === 0}
        <p class="svak">Ingen. Firmaet er ikke med i en gruppe som gir roller.</p>
      {:else}
        {#each firma.roller_kan_gis as r (r.id)}
          <span class="etikett">{r.navn}{r.krever_sluttid ? ' (med sluttid)' : ''}</span>
        {/each}
      {/if}
    </section>

    {#if super_admin && firma.navn !== 'KODE15 AS'}
      <div class="knapper">
        <button
          type="button"
          class="k15-btn k15-btn-secondary liten"
          disabled={sender.opptatt}
          onclick={() => sett_aktiv(!firma!.aktiv)}
        >
          {firma.aktiv ? 'Deaktiver firmaet' : 'Aktiver firmaet'}
        </button>
      </div>
    {/if}
  {/if}
</Skuff>

<style>
  .hoyre {
    margin-left: auto;
  }
  .redigering {
    margin-top: 10px;
  }
  .kontakt {
    display: grid;
    grid-template-columns: 80px 1fr;
    gap: 6px 12px;
    margin: 10px 0 0;
  }
  .kontakt dt {
    color: var(--k15-noytralgraa);
    font-size: 13px;
  }
  .kontakt dd {
    margin: 0;
    color: var(--k15-tekst);
  }
  .grupper {
    border: 1px solid var(--k15-linje);
    border-radius: 10px;
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
  }
  .rad h3 {
    margin: 0;
  }
  .person {
    display: flex;
    align-items: center;
    gap: 10px;
    text-decoration: none;
    color: var(--k15-tekst);
  }
  .person:hover .navn {
    text-decoration: underline;
  }
</style>
