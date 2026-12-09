<script lang="ts">
  import { onMount } from 'svelte'
  import { api, ApiFeil } from '../lib/api'
  import { kl } from '../lib/tid'
  import { ROLLER, type Person } from '../lib/typer'

  let personer = $state<Person[]>([])
  let q = $state('')
  let rolle = $state('')
  let inaktive = $state(false)
  let utloper = $state(false)
  let feil = $state('')

  async function last() {
    feil = ''
    const sp = new URLSearchParams()
    if (q.trim()) sp.set('q', q.trim())
    if (rolle) sp.set('rolle', rolle)
    if (inaktive) sp.set('inaktive', '1')
    if (utloper) sp.set('utloper_i_dag', '1')
    try {
      personer = await api.hent<Person[]>('api/personer?' + sp.toString())
    } catch (x) {
      feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
    }
  }

  onMount(last)
</script>

<section class="k15-card">
  <div class="rad">
    <h2>Personer</h2>
    <a class="k15-btn k15-btn-primary" href="#/ny-person">Ny person</a>
  </div>

  <form class="filter" onsubmit={(e) => { e.preventDefault(); last() }}>
    <label for="sok">Søk</label>
    <input id="sok" bind:value={q} placeholder="Navn, mobil, e-post eller firma" />
    <label for="rolle">Rolle</label>
    <select id="rolle" bind:value={rolle} onchange={last}>
      <option value="">Alle</option>
      {#each ROLLER as r}<option value={r}>{r}</option>{/each}
    </select>
    <label class="valg"><input type="checkbox" bind:checked={inaktive} onchange={last} /> Vis inaktive</label>
    <label class="valg"><input type="checkbox" bind:checked={utloper} onchange={last} /> Utløper i dag</label>
    <button class="k15-btn k15-btn-secondary" type="submit">Søk</button>
  </form>

  {#if feil}<p class="feil" role="alert">{feil}</p>{/if}

  <table>
    <thead>
      <tr><th>Navn</th><th>Firma</th><th>Mobil</th><th>E-post</th><th>Roller</th></tr>
    </thead>
    <tbody>
      {#each personer as p (p.id)}
        <tr class:inaktiv={!p.aktiv}>
          <td><a href={`#/personer/${p.id}`}>{p.navn}</a>{#if !p.aktiv} (inaktiv){/if}
            {#if p.adgang_utloper_i_dag}<br /><small class="utloper-i-dag">Adgang utløper i dag kl. {kl(p.adgang_utloper_i_dag)}</small>{/if}</td>
          <td><a href={`#/firmaer/${p.firma.id}`}>{p.firma.navn}</a></td>
          <td>{p.mobil ?? ''}</td>
          <td>{p.epost ?? ''}</td>
          <td>{p.roller.join(', ')}</td>
        </tr>
      {:else}
        <tr><td colspan="5">Ingen personer.</td></tr>
      {/each}
    </tbody>
  </table>
</section>
