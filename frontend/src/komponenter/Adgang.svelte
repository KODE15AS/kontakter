<script lang="ts">
  import { onDestroy, onMount } from 'svelte'
  import { api, ApiFeil } from '../lib/api'
  import { Sender } from '../lib/sender.svelte'
  import { er_utlopt, lokal_til_iso, tid_igjen } from '../lib/tid'
  import type { Gruppe, Person } from '../lib/typer'
  import Hurtigvalg from './Hurtigvalg.svelte'

  let { person, onendret }: { person: Person; onendret: () => void | Promise<void> } = $props()

  let grupper = $state<Gruppe[]>([])
  let apen = $state(false)
  let gruppe = $state('')
  let egen = $state(false)
  let egen_tid = $state('')
  let forleng_id = $state<number | null>(null)
  let feil = $state('')
  let na = $state(new Date())
  // Gi adgang, forleng og avslutt deler sperren: ett kall om gangen.
  const sender = new Sender()
  let klokke: ReturnType<typeof setInterval> | undefined

  // «Uten sluttid» er forvalgt, bortsett fra for gjest og leverandør.
  const krever_sluttid = $derived(person.roller.includes('gjest') || person.roller.includes('leverandør'))
  const forvalgt = $derived(krever_sluttid ? '' : 'uten')
  const adgang = $derived(person.adgang ?? [])

  // Klokka nullstilles hver gang personen lastes på nytt.
  $effect(() => {
    void person.adgang
    na = new Date()
  })

  async function meld<T>(f: () => Promise<T>) {
    await sender.send(async () => {
      feil = ''
      try {
        await f()
        apen = false
        egen = false
        egen_tid = ''
        forleng_id = null
        await onendret()
      } catch (x) {
        feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
      }
    })
  }

  function gi(valg: string, gyldig_til?: string) {
    return meld(() => api.post(`api/personer/${person.id}/adgang`, { adgangsgruppe: gruppe, valg, gyldig_til }))
  }

  function gi_egen() {
    const iso = lokal_til_iso(egen_tid)
    if (!iso) {
      feil = 'Velg dato og klokkeslett'
      return
    }
    return gi('tid', iso)
  }

  function forleng(id: number, valg: string) {
    return meld(() => api.post(`api/adgang/${id}/forleng`, { valg }))
  }

  function avslutt(id: number) {
    return meld(() => api.post(`api/adgang/${id}/avslutt`, {}))
  }

  onMount(async () => {
    klokke = setInterval(() => (na = new Date()), 15000)
    try {
      grupper = await api.hent<Gruppe[]>('api/adgangsgrupper')
      gruppe = grupper[0]?.slug ?? ''
    } catch (x) {
      feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
    }
  })
  onDestroy(() => clearInterval(klokke))
</script>

<h3>Adgang</h3>
{#if adgang.length > 0}
  <ul class="adgang">
    {#each adgang as a (a.id)}
      {@const utlopt = !a.lopende || er_utlopt(a.gyldig_til, na)}
      <li class={`adgang-rad ${utlopt ? 'utlopt' : ''}`}>
        <div class="rad">
          <span><strong>{a.gruppe_navn}</strong>: {utlopt ? 'utløpt' : tid_igjen(a.gyldig_til, na)}</span>
          {#if !utlopt}
            <span class="knapper">
              <button
                type="button"
                class="k15-btn k15-btn-secondary"
                onclick={() => (forleng_id = forleng_id === a.id ? null : a.id)}
              >
                Forleng
              </button>
              <button
                type="button"
                class="k15-btn k15-btn-secondary"
                disabled={sender.opptatt}
                onclick={() => avslutt(a.id)}
              >
                Avslutt nå
              </button>
            </span>
          {/if}
        </div>
        {#if forleng_id === a.id}
          <Hurtigvalg roller={person.roller} opptatt={sender.opptatt} onvelg={(v) => forleng(a.id, v)} />
        {/if}
      </li>
    {/each}
  </ul>
{:else}
  <p>Ingen adgang.</p>
{/if}

{#if person.aktiv}
  {#if !apen}
    <button type="button" class="k15-btn k15-btn-primary" onclick={() => (apen = true)}>Gi adgang</button>
  {:else}
    <div class="gi">
      <label for="gruppe">Adgangsgruppe</label>
      <select id="gruppe" bind:value={gruppe}>
        {#each grupper as g (g.slug)}<option value={g.slug}>{g.navn}</option>{/each}
      </select>
      {#if grupper.length === 0}
        <p>Det finnes ingen adgangsgrupper. <a href="#/adgangsgrupper">Lag en først.</a></p>
      {:else}
        <Hurtigvalg roller={person.roller} {forvalgt} opptatt={sender.opptatt} onvelg={(v) => gi(v)} />
        <button type="button" class="k15-btn k15-btn-secondary" onclick={() => (egen = !egen)}>
          Velg dato og klokkeslett
        </button>
        {#if egen}
          <label for="egen-tid">Dato og klokkeslett</label>
          <input id="egen-tid" type="datetime-local" bind:value={egen_tid} />
          <button type="button" class="k15-btn k15-btn-primary" disabled={sender.opptatt} onclick={gi_egen}>
            Bruk tiden
          </button>
        {/if}
      {/if}
    </div>
  {/if}
{/if}
{#if feil}<p class="feil" role="alert">{feil}</p>{/if}

<style>
  .adgang {
    list-style: none;
    padding: 0;
  }
  .adgang-rad {
    padding: 6px 0;
    border-bottom: 1px solid var(--k15-linje);
  }
  .adgang-rad.utlopt {
    color: var(--k15-tekst);
    opacity: 0.55;
  }
  .gi {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-width: 480px;
  }
</style>
