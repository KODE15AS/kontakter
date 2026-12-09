<script lang="ts">
  import { onMount } from 'svelte'
  import { api, ApiFeil } from '../lib/api'
  import { Sender } from '../lib/sender.svelte'
  import { felt_for } from '../lib/tid'
  import type { Firma } from '../lib/typer'

  let firmaer = $state<Firma[]>([])
  let navn = $state('')
  let orgnr = $state('')
  let feil = $state('')
  const sender = new Sender()

  const felt = $derived(felt_for(feil))

  async function last() {
    try {
      firmaer = await api.hent<Firma[]>('api/firmaer')
    } catch (x) {
      feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
    }
  }

  async function lagre(e: Event) {
    e.preventDefault()
    await sender.send(async () => {
      feil = ''
      try {
        await api.post('api/firmaer', { navn, orgnr })
        navn = ''
        orgnr = ''
        await last()
      } catch (x) {
        feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
      }
    })
  }

  onMount(last)
</script>

<section class="k15-card">
  <h2>Firmaer</h2>
  <form onsubmit={lagre}>
    <label for="navn">Navn</label>
    <input id="navn" bind:value={navn} />
    {#if felt === 'navn'}<p class="feil" role="alert">{feil}</p>{/if}
    <label for="orgnr">Organisasjonsnummer (valgfritt)</label>
    <input id="orgnr" bind:value={orgnr} />
    {#if felt === 'orgnr'}<p class="feil" role="alert">{feil}</p>{/if}
    <div class="knapper">
      <button class="k15-btn k15-btn-primary" type="submit" disabled={sender.opptatt}>Nytt firma</button>
    </div>
    {#if feil && felt === ''}<p class="feil" role="alert">{feil}</p>{/if}
  </form>

  <table>
    <thead><tr><th>Navn</th><th>Orgnr</th><th>Aktive personer</th></tr></thead>
    <tbody>
      {#each firmaer as f (f.id)}
        <tr class:inaktiv={!f.aktiv}>
          <td><a href={`#/firmaer/${f.id}`}>{f.navn}</a>{#if !f.aktiv} (inaktiv){/if}</td>
          <td>{f.orgnr ?? ''}</td>
          <td>{f.antall_personer ?? 0}</td>
        </tr>
      {/each}
    </tbody>
  </table>
</section>
