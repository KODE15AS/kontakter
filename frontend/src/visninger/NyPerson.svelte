<script lang="ts">
  import { onMount } from 'svelte'
  import { api, ApiFeil } from '../lib/api'
  import { Sender } from '../lib/sender.svelte'
  import { felt_for } from '../lib/tid'
  import { ROLLER, type Firma, type Person } from '../lib/typer'

  let firmaer = $state<Firma[]>([])
  let navn = $state('')
  let mobil = $state('')
  let epost = $state('')
  let privat = $state(false)
  let firma_valg = $state('')
  let nytt_navn = $state('')
  let nytt_orgnr = $state('')
  let roller = $state<string[]>([])
  let feil = $state('')
  const sender = new Sender()

  const felt = $derived(felt_for(feil))

  onMount(async () => {
    try {
      firmaer = (await api.hent<Firma[]>('api/firmaer')).filter((f) => f.aktiv)
    } catch (x) {
      feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
    }
  })

  async function lagre(e: Event) {
    e.preventDefault()
    await sender.send(async () => {
      feil = ''
      const kropp: Record<string, unknown> = { navn, mobil, epost, roller }
      if (privat) kropp.privatperson = true
      else if (firma_valg === 'nytt') kropp.nytt_firma = { navn: nytt_navn, orgnr: nytt_orgnr }
      else if (firma_valg) kropp.firma_id = Number(firma_valg)
      try {
        const p = await api.post<Person>('api/personer', kropp)
        window.location.hash = `#/personer/${p.id}`
      } catch (x) {
        feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
      }
    })
  }
</script>

<section class="k15-card">
  <h2>Ny person</h2>
  <form onsubmit={lagre}>
    <label for="navn">Navn</label>
    <input id="navn" bind:value={navn} />
    {#if felt === 'navn'}<p class="feil" role="alert">{feil}</p>{/if}

    <label for="mobil">Mobil</label>
    <input id="mobil" type="tel" bind:value={mobil} />
    {#if felt === 'mobil'}<p class="feil" role="alert">{feil}</p>{/if}

    <label for="epost">E-post</label>
    <input id="epost" bind:value={epost} />
    {#if felt === 'epost'}<p class="feil" role="alert">{feil}</p>{/if}

    <label class="valg"><input type="checkbox" bind:checked={privat} /> Privatperson</label>

    {#if !privat}
      <label for="firma">Firma</label>
      <select id="firma" bind:value={firma_valg}>
        <option value="">Velg firma</option>
        {#each firmaer as f (f.id)}<option value={String(f.id)}>{f.navn}</option>{/each}
        <option value="nytt">Nytt firma …</option>
      </select>
      {#if firma_valg === 'nytt'}
        <label for="nytt-navn">Navn på firmaet</label>
        <input id="nytt-navn" bind:value={nytt_navn} />
        <label for="nytt-orgnr">Organisasjonsnummer</label>
        <input id="nytt-orgnr" bind:value={nytt_orgnr} />
        {#if felt === 'orgnr'}<p class="feil" role="alert">{feil}</p>{/if}
      {/if}
    {/if}
    {#if felt === 'firma'}<p class="feil" role="alert">{feil}</p>{/if}

    <fieldset>
      <legend>Roller</legend>
      {#each ROLLER as r}
        <label class="valg"><input type="checkbox" value={r} bind:group={roller} /> {r}</label>
      {/each}
    </fieldset>
    {#if felt === 'roller'}<p class="feil" role="alert">{feil}</p>{/if}

    <div class="knapper">
      <button class="k15-btn k15-btn-primary" type="submit" disabled={sender.opptatt}>Lagre</button>
      <a class="k15-btn k15-btn-secondary" href="#/personer">Avbryt</a>
    </div>
    {#if feil && felt === ''}<p class="feil" role="alert">{feil}</p>{/if}
  </form>
</section>
