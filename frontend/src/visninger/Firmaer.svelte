<script lang="ts">
  import { api, melding } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { Sender } from '../lib/sender.svelte'
  import { treff } from '../lib/sok'
  import { felt_for } from '../lib/tid'
  import type { Firma, FirmaRad } from '../lib/typer'
  import Merke from '../komponenter/Merke.svelte'

  let { valgt = null }: { valgt?: number | null } = $props()

  let firmaer = $state<FirmaRad[]>([])
  let lastet = $state(false)
  let feil = $state('')
  let sok = $state('')
  let vis_inaktive = $state(false)
  let vis_private = $state(false)

  let nytt = $state(false)
  let navn = $state('')
  let orgnr = $state('')
  let skjemafeil = $state('')
  const sender = new Sender()

  const super_admin = $derived(app.meg?.super_admin ?? false)
  const felt = $derived(felt_for(skjemafeil))
  const vist = $derived(
    firmaer.filter(
      (f) =>
        (vis_inaktive || f.aktiv) &&
        (vis_private || !f.privat) &&
        treff(sok, [f.navn, f.orgnr, ...f.grupper]),
    ),
  )
  const private_antall = $derived(firmaer.filter((f) => f.privat).length)

  async function lag(e: Event) {
    e.preventDefault()
    await sender.send(async () => {
      skjemafeil = ''
      try {
        const f = await api.post<Firma>('api/firmaer', { navn, orgnr: orgnr || null })
        nytt = false
        navn = ''
        orgnr = ''
        app.toast(`${f.navn} er laget`)
        app.endret()
        window.location.hash = `#/firmaer/${f.id}`
      } catch (x) {
        skjemafeil = melding(x)
      }
    })
  }

  $effect(() => {
    void app.versjon
    api
      .hent<FirmaRad[]>('api/firmaer')
      .then((f) => {
        firmaer = f
        lastet = true
      })
      .catch((x) => (feil = melding(x)))
  })
</script>

<div class="hode">
  <h2>Firmaer</h2>
  <div class="handlinger">
    {#if super_admin}
      <button type="button" class="k15-btn k15-btn-secondary" onclick={() => (nytt = !nytt)}>Nytt firma</button>
    {/if}
    <button type="button" class="k15-btn k15-btn-primary" onclick={() => (app.gi_adgang = {})}>Gi adgang</button>
  </div>
</div>

{#if nytt}
  <form class="k15-card skjema nytt" onsubmit={lag}>
    <div class="to">
      <div class="felt">
        <label for="nf-navn">Navn</label>
        <!-- svelte-ignore a11y_autofocus -->
        <input id="nf-navn" bind:value={navn} autofocus />
        {#if felt === 'navn' || felt === 'firma'}<p class="feil" role="alert">{skjemafeil}</p>{/if}
      </div>
      <div class="felt">
        <label for="nf-orgnr">Organisasjonsnummer (valgfritt)</label>
        <input id="nf-orgnr" inputmode="numeric" bind:value={orgnr} />
        {#if felt === 'orgnr'}<p class="feil" role="alert">{skjemafeil}</p>{/if}
      </div>
    </div>
    {#if skjemafeil && !['navn', 'firma', 'orgnr'].includes(felt)}<p class="feil" role="alert">{skjemafeil}</p>{/if}
    <div class="knapper">
      <button class="k15-btn k15-btn-primary liten" type="submit" disabled={sender.opptatt}>Lag firmaet</button>
      <button class="k15-btn k15-btn-secondary liten" type="button" onclick={() => (nytt = false)}>Avbryt</button>
    </div>
  </form>
{/if}

<div class="filterlinje">
  <input type="search" placeholder="Søk på navn, org.nr. eller gruppe" aria-label="Søk i firmaer" bind:value={sok} />
  <label class="valg"><input type="checkbox" bind:checked={vis_inaktive} /> Vis deaktiverte</label>
  {#if private_antall > 0}
    <label class="valg"><input type="checkbox" bind:checked={vis_private} /> Vis privatpersoner ({private_antall})</label>
  {/if}
</div>

{#if feil}<p class="feil" role="alert">{feil}</p>{/if}

<div class="k15-card kort-tabell">
  <table class="tabell">
    <thead>
      <tr>
        <th>Navn</th>
        <th class="skjul-smal">Org.nr.</th>
        <th>Personer</th>
        <th class="skjul-smal">Grupper</th>
        <th>Status</th>
      </tr>
    </thead>
    <tbody>
      {#each vist as f (f.id)}
        <tr
          class="klikk"
          class:valgt={valgt === f.id}
          class:inaktiv={!f.aktiv}
          onclick={() => (window.location.hash = `#/firmaer/${f.id}`)}
        >
          <td>
            <a href={`#/firmaer/${f.id}`} onclick={(e) => e.stopPropagation()}>{f.navn}</a>
            {#if f.privat}<span class="etikett">privat</span>{/if}
          </td>
          <td class="skjul-smal">{f.orgnr ?? ''}</td>
          <td>{f.antall_personer}</td>
          <td class="skjul-smal">{#each f.grupper as g}<span class="etikett">{g}</span>{/each}</td>
          <td>
            {#if !f.aktiv}<Merke merke={{ signal: 'gra', tekst: 'Deaktivert' }} />
            {:else if f.fiken_kontakt_id}<Merke merke={{ signal: 'gronn', tekst: 'I Fiken' }} />
            {:else}<Merke merke={{ signal: 'gronn', tekst: 'Aktivt' }} />{/if}
          </td>
        </tr>
      {:else}
        <tr><td colspan="5" class="tom">{lastet ? 'Ingen treff.' : 'Laster …'}</td></tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .nytt {
    margin-bottom: 16px;
  }
  td a {
    color: var(--k15-tekst);
    text-decoration: none;
    font-weight: 600;
  }
  td a:hover {
    text-decoration: underline;
  }
</style>
