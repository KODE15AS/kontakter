<script lang="ts">
  import { onMount } from 'svelte'
  import { api, ApiFeil } from '../lib/api'
  import { Sender } from '../lib/sender.svelte'
  import { felt_for } from '../lib/tid'
  import type { Firma } from '../lib/typer'

  let { id }: { id: number } = $props()

  let firma = $state<Firma | null>(null)
  let navn = $state('')
  let orgnr = $state('')
  let feil = $state('')
  let lagret = $state(false)
  const sender = new Sender()

  const felt = $derived(felt_for(feil))

  function fyll(f: Firma) {
    firma = f
    navn = f.navn
    orgnr = f.orgnr ?? ''
  }

  async function last() {
    try {
      fyll(await api.hent<Firma>(`api/firmaer/${id}`))
    } catch (x) {
      feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
    }
  }

  async function lagre(e: Event, ekstra: Record<string, unknown> = {}) {
    e.preventDefault()
    await sender.send(async () => {
      feil = ''
      lagret = false
      try {
        fyll(await api.put<Firma>(`api/firmaer/${id}`, { navn, orgnr, ...ekstra }))
        lagret = true
      } catch (x) {
        feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
      }
    })
  }

  onMount(last)
</script>

<section class="k15-card">
  {#if firma}
    <div class="rad">
      <h2>{firma.aktiv ? firma.navn : `${firma.navn} (inaktiv)`}</h2>
      <a href="#/firmaer">Til firmalista</a>
    </div>
    <form onsubmit={lagre}>
      <label for="navn">Navn</label>
      <input id="navn" bind:value={navn} />
      {#if felt === 'navn'}<p class="feil" role="alert">{feil}</p>{/if}
      <label for="orgnr">Organisasjonsnummer</label>
      <input id="orgnr" bind:value={orgnr} />
      {#if felt === 'orgnr'}<p class="feil" role="alert">{feil}</p>{/if}
      <div class="knapper">
        <button class="k15-btn k15-btn-primary" type="submit" disabled={sender.opptatt}>Lagre</button>
        <button
          class="k15-btn k15-btn-secondary"
          type="button"
          disabled={sender.opptatt}
          onclick={(e) => lagre(e, { aktiv: !firma!.aktiv })}
        >
          {firma.aktiv ? 'Deaktiver' : 'Aktiver'}
        </button>
      </div>
      {#if feil && (felt === '' || felt === 'firma')}<p class="feil" role="alert">{feil}</p>{/if}
      {#if lagret}<p class="ok" role="status">Lagret</p>{/if}
    </form>

    <h3>Personer</h3>
    <ul>
      {#each firma.personer ?? [] as p (p.id)}
        <li><a href={`#/personer/${p.id}`}>{p.navn}</a>{#if !p.aktiv} (inaktiv){/if}</li>
      {:else}
        <li>Ingen personer.</li>
      {/each}
    </ul>
  {:else if feil}
    <p class="feil" role="alert">{feil}</p>
  {:else}
    <p>Laster …</p>
  {/if}
</section>
