<script lang="ts">
  import { onMount } from 'svelte'
  import { api, ApiFeil } from '../lib/api'
  import { Sender } from '../lib/sender.svelte'
  import { felt_for } from '../lib/tid'
  import type { Gruppe } from '../lib/typer'

  let grupper = $state<Gruppe[]>([])
  let slug = $state('')
  let navn = $state('')
  let feil = $state('')
  let rediger = $state<Record<string, string>>({})
  const sender = new Sender()

  const felt = $derived(felt_for(feil))

  async function last() {
    try {
      grupper = await api.hent<Gruppe[]>('api/adgangsgrupper')
      rediger = Object.fromEntries(grupper.map((g) => [g.slug, g.navn]))
    } catch (x) {
      feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
    }
  }

  async function ny(e: Event) {
    e.preventDefault()
    await sender.send(async () => {
      feil = ''
      try {
        await api.post('api/adgangsgrupper', { slug, navn })
        slug = ''
        navn = ''
        await last()
      } catch (x) {
        feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
      }
    })
  }

  async function endre(s: string) {
    await sender.send(async () => {
      feil = ''
      try {
        await api.put(`api/adgangsgrupper/${s}`, { navn: rediger[s] })
        await last()
      } catch (x) {
        feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
      }
    })
  }

  onMount(last)
</script>

<section class="k15-card">
  <h2>Adgangsgrupper</h2>
  <form onsubmit={ny}>
    <label for="slug">Slug</label>
    <input id="slug" bind:value={slug} />
    {#if felt === 'slug'}<p class="feil" role="alert">{feil}</p>{/if}
    <label for="navn">Navn</label>
    <input id="navn" bind:value={navn} />
    {#if felt === 'navn'}<p class="feil" role="alert">{feil}</p>{/if}
    <div class="knapper">
      <button class="k15-btn k15-btn-primary" type="submit" disabled={sender.opptatt}>Ny gruppe</button>
    </div>
    {#if feil && felt === ''}<p class="feil" role="alert">{feil}</p>{/if}
  </form>

  <table>
    <thead><tr><th>Slug</th><th>Navn</th><th></th></tr></thead>
    <tbody>
      {#each grupper as g (g.slug)}
        <tr>
          <td>{g.slug}</td>
          <td><input aria-label={`Navn på ${g.slug}`} bind:value={rediger[g.slug]} /></td>
          <td>
            <button class="k15-btn k15-btn-secondary" type="button" disabled={sender.opptatt} onclick={() => endre(g.slug)}>
              Lagre
            </button>
          </td>
        </tr>
      {:else}
        <tr><td colspan="3">Ingen grupper.</td></tr>
      {/each}
    </tbody>
  </table>
</section>
