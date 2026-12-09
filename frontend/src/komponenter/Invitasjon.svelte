<script lang="ts">
  import { onMount } from 'svelte'
  import { api, ApiFeil } from '../lib/api'
  import { vis_tid } from '../lib/tid'
  import type { Invitasjonssvar, Person } from '../lib/typer'

  let { person, onendret }: { person: Person; onendret: () => void } = $props()

  let koblet = $state<boolean | null>(null)
  let svar = $state<Invitasjonssvar | null>(null)
  let feil = $state('')
  let sender = $state(false)

  const invitasjoner = $derived(person.invitasjoner ?? [])

  async function send() {
    feil = ''
    svar = null
    sender = true
    try {
      svar = await api.post<Invitasjonssvar>(`api/personer/${person.id}/invitasjon`)
      onendret()
    } catch (x) {
      feil = x instanceof ApiFeil ? x.message : 'Noe gikk galt'
    } finally {
      sender = false
    }
  }

  onMount(async () => {
    try {
      koblet = (await api.hent<{ nokkel_koblet: boolean }>('api/meg')).nokkel_koblet
    } catch {
      koblet = false
    }
  })
</script>

<h3>Nøkkelinvitasjon</h3>
<button
  type="button"
  class="k15-btn k15-btn-primary"
  disabled={koblet !== true || sender}
  onclick={send}
>
  Send nøkkelinvitasjon
</button>
{#if koblet === false}
  <p>Nøkkeltjenesten er ikke koblet til</p>
{/if}
{#if svar}
  {#if svar.status === 'sendt'}
    <p class="ok" role="status">Nøkkelinvitasjonen er sendt</p>
  {:else}
    <p class="feil" role="alert">{svar.melding ?? 'Invitasjonen ble ikke sendt'}</p>
  {/if}
{/if}
{#if feil}<p class="feil" role="alert">{feil}</p>{/if}

{#if invitasjoner.length > 0}
  <ul class="invitasjoner">
    {#each invitasjoner as i (i.id)}
      <li class="invitasjon-rad">
        {vis_tid(i.tid)}: {i.status}{i.melding ? ` (${i.melding})` : ''}
      </li>
    {/each}
  </ul>
{:else}
  <p>Ingen invitasjoner sendt.</p>
{/if}

<style>
  .invitasjoner {
    list-style: none;
    padding: 0;
  }
  .invitasjon-rad {
    padding: 6px 0;
    border-bottom: 1px solid var(--k15-linje);
  }
</style>
