<script lang="ts">
  import { onMount } from 'svelte'
  import { api, ApiFeil } from '../lib/api'
  import { Sender } from '../lib/sender.svelte'
  import { felt_for } from '../lib/tid'
  import Adgang from '../komponenter/Adgang.svelte'
  import Invitasjon from '../komponenter/Invitasjon.svelte'
  import { ROLLER, type Person } from '../lib/typer'

  let { id }: { id: number } = $props()

  let person = $state<Person | null>(null)
  let navn = $state('')
  let mobil = $state('')
  let epost = $state('')
  let roller = $state<string[]>([])
  let feil = $state('')
  let lagret = $state(false)
  const sender = new Sender()

  const felt = $derived(felt_for(feil))

  function fyll(p: Person) {
    person = p
    navn = p.navn
    mobil = p.mobil ?? ''
    epost = p.epost ?? ''
    roller = [...p.roller]
  }

  async function last() {
    try {
      fyll(await api.hent<Person>(`api/personer/${id}`))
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
        fyll(await api.put<Person>(`api/personer/${id}`, { navn, mobil, epost, roller, ...ekstra }))
        lagret = true
      } catch (x) {
        feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
      }
    })
  }

  onMount(last)
</script>

<section class="k15-card">
  {#if person}
    <div class="rad">
      <h2>{person.aktiv ? person.navn : `${person.navn} (inaktiv)`}</h2>
      <a href="#/personer">Til personlista</a>
    </div>
    <p>Firma: <a href={`#/firmaer/${person.firma.id}`}>{person.firma.navn}</a></p>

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

      <fieldset>
        <legend>Roller</legend>
        {#each ROLLER as r}
          <label class="valg"><input type="checkbox" value={r} bind:group={roller} /> {r}</label>
        {/each}
      </fieldset>
      {#if felt === 'roller'}<p class="feil" role="alert">{feil}</p>{/if}

      <div class="knapper">
        <button class="k15-btn k15-btn-primary" type="submit" disabled={sender.opptatt}>Lagre</button>
        <button
          class="k15-btn k15-btn-secondary"
          type="button"
          disabled={sender.opptatt}
          onclick={(e) => lagre(e, { aktiv: !person!.aktiv })}
        >
          {person.aktiv ? 'Deaktiver' : 'Aktiver'}
        </button>
      </div>
      {#if feil && felt === ''}<p class="feil" role="alert">{feil}</p>{/if}
      {#if lagret}<p class="ok" role="status">Lagret</p>{/if}
    </form>

    <Adgang {person} onendret={last} />
    <Invitasjon {person} onendret={last} />
  {:else if feil}
    <p class="feil" role="alert">{feil}</p>
  {:else}
    <p>Laster …</p>
  {/if}
</section>
