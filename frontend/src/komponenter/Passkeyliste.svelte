<script lang="ts">
  import { api, melding } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { enhetsnavn, legg_til, nettleseren_kan, passkey_feil } from '../lib/passkey'
  import { Sender } from '../lib/sender.svelte'
  import { siden } from '../lib/tid'
  import type { PasskeyRad } from '../lib/typer'

  // Uten `person`: mine egne passkeys, med «Legg til». Med `person`: super
  // admin ser og fjerner passkeyene til en annen (for eksempel mistet telefon).
  let { person }: { person?: number } = $props()

  let passkeys = $state<PasskeyRad[]>([])
  let mulig = $state(false)
  let lastet = $state(false)
  let feil = $state('')
  let navn = $state(enhetsnavn())
  const sender = new Sender()

  const egen = $derived(person === undefined)
  const kan_legge_til = $derived(egen && mulig && nettleseren_kan())

  async function last() {
    try {
      const svar = await api.hent<{ passkeys: PasskeyRad[]; mulig: boolean }>(
        egen ? 'api/passkey' : `api/passkey?person=${person}`,
      )
      passkeys = svar.passkeys
      mulig = svar.mulig
      lastet = true
    } catch (x) {
      feil = melding(x)
    }
  }

  async function ny() {
    await sender.send(async () => {
      feil = ''
      try {
        await legg_til(navn.trim() || enhetsnavn())
        app.toast('Passkey er lagt til. Neste gang logger du inn uten SMS.')
        app.endret()
        await last()
      } catch (x) {
        feil = passkey_feil(x) ?? melding(x)
      }
    })
  }

  async function fjern(p: PasskeyRad) {
    await sender.send(async () => {
      feil = ''
      try {
        await api.post(`api/passkey/${p.id}/fjern`)
        app.toast(`Passkeyen ${p.navn} er fjernet`)
        app.endret()
        await last()
      } catch (x) {
        feil = melding(x)
      }
    })
  }

  $effect(() => {
    void person
    last()
  })
</script>

{#if lastet}
  {#if passkeys.length > 0}
    <ul class="liste">
      {#each passkeys as p (p.id)}
        <li class="rad">
          <strong>{p.navn}</strong>
          <span class="svak">lagt til {siden(p.opprettet)}{p.sist_brukt ? ` · brukt ${siden(p.sist_brukt)}` : ''}</span>
          <button type="button" class="lenke" disabled={sender.opptatt} onclick={() => fjern(p)}>Fjern</button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="svak">{egen ? 'Du har ingen passkey ennå.' : 'Ingen passkey.'}</p>
  {/if}

  {#if kan_legge_til}
    <div class="knapper">
      <input aria-label="Navn på enheten" bind:value={navn} maxlength="60" />
      <button type="button" class="k15-btn k15-btn-primary liten" disabled={sender.opptatt} onclick={ny}>
        Legg til passkey på denne enheten
      </button>
    </div>
  {:else if egen && !mulig}
    <p class="svak">Passkey er ikke satt opp på denne adressen. Bruk kontakter.kode15.app.</p>
  {:else if egen && !nettleseren_kan()}
    <p class="svak">Nettleseren kan ikke bruke passkey her.</p>
  {/if}
{/if}
{#if feil}<p class="feil" role="alert">{feil}</p>{/if}

<style>
  .liste {
    margin: 0 0 10px;
  }
  .rad {
    display: flex;
    gap: 10px;
    align-items: baseline;
    flex-wrap: wrap;
  }
  input {
    padding: 6px 10px;
    border: 1px solid var(--k15-linje);
    border-radius: var(--k15-radius-knapp);
    font: inherit;
  }
</style>
