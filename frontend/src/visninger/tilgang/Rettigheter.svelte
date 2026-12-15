<script lang="ts">
  import { api, melding } from '../../lib/api'
  import { app } from '../../lib/app.svelte'
  import { Sender } from '../../lib/sender.svelte'
  import { siden } from '../../lib/tid'
  import type { Rettighet, Tjeneste } from '../../lib/typer'
  import Merke from '../../komponenter/Merke.svelte'

  let rettigheter = $state<Rettighet[]>([])
  let tjenester = $state<Tjeneste[]>([])
  let feil = $state('')

  // `null`: ingen skjema. '': ny rettighet. Ellers slugen som redigeres.
  let apen = $state<string | null>(null)
  let drengr = $state('')
  let slug = $state('')
  let navn = $state('')
  let aktiv = $state(true)
  let skjemafeil = $state('')
  const sender = new Sender()

  // En Drengr står her når den har rettigheter, eller når den logger inn
  // gjennom Kontakter uten egne rettigheter.
  const per_drengr = $derived(
    [...new Set([...rettigheter.map((r) => r.drengr), ...tjenester.map((t) => t.id)])].sort().map((d) => ({
      drengr: d,
      liste: rettigheter.filter((r) => r.drengr === d),
      tjeneste: tjenester.find((t) => t.id === d) ?? null,
    })),
  )

  /** Hvem som sist registrerte eller endret: en person i flaten, eller en agent. */
  function hvem(x: { endret_av_navn?: string | null; endret_agent: string | null }): string {
    if (x.endret_av_navn) return x.endret_av_navn
    return x.endret_agent ? `agenten i ${x.endret_agent}` : ''
  }
  const kjente_drengr = $derived([...new Set(rettigheter.map((r) => r.drengr))].filter((d) => d !== 'kontakter'))

  function apne(r: Rettighet | null) {
    skjemafeil = ''
    if (r === null) {
      apen = ''
      drengr = ''
      slug = ''
      navn = ''
      aktiv = true
    } else {
      apen = r.slug
      navn = r.navn
      aktiv = r.aktiv
    }
  }

  async function lagre(e: Event) {
    e.preventDefault()
    await sender.send(async () => {
      skjemafeil = ''
      try {
        if (apen === '') {
          const r = await api.post<Rettighet>('api/rettigheter', { drengr: drengr.trim(), slug: slug.trim() || undefined, navn })
          app.toast(`Rettigheten ${r.slug} er laget`)
        } else {
          await api.put(`api/rettigheter/${apen}`, { navn, aktiv })
          app.toast('Rettigheten er lagret')
        }
        apen = null
        app.endret()
      } catch (x) {
        skjemafeil = melding(x)
      }
    })
  }

  $effect(() => {
    void app.versjon
    api
      .hent<Rettighet[]>('api/rettigheter')
      .then((r) => (rettigheter = r))
      .catch((x) => (feil = melding(x)))
    api
      .hent<Tjeneste[]>('api/tjenester')
      .then((t) => (tjenester = t))
      .catch((x) => (feil = melding(x)))
  })
</script>

<div class="topp">
  <p class="svak">
    Katalogen over det tjenestene kan gi adgang til, for eksempel <code>nokkel:port</code>. Kontakter er fasiten:
    tjenestene spør Kontakter om en person har en rettighet nå. En inaktiv rettighet gjelder ikke for noen. Agenten
    som kobler en tjeneste til innloggingen, registrerer tjenesten og rettighetene her. Ingen har en rettighet før
    den ligger i en rolle.
  </p>
  <button type="button" class="k15-btn k15-btn-primary liten" onclick={() => apne(null)}>Ny rettighet</button>
</div>
{#if feil}<p class="feil" role="alert">{feil}</p>{/if}

{#snippet skjema(r: Rettighet | null)}
  <form class="skjema rettighetskjema" onsubmit={lagre}>
    <h3>{r ? `Rediger ${r.slug}` : 'Ny rettighet'}</h3>
    {#if !r}
      <div class="rad">
        <div class="felt">
          <label for="rettighet-drengr">Tjeneste (Drengr)</label>
          <input id="rettighet-drengr" list="kjente-drengr" bind:value={drengr} placeholder="nokkel" />
          <datalist id="kjente-drengr">
            {#each kjente_drengr as d}<option value={d}></option>{/each}
          </datalist>
        </div>
        <div class="felt">
          <label for="rettighet-slug">Kortnavn</label>
          <input id="rettighet-slug" bind:value={slug} placeholder="port" />
        </div>
      </div>
    {/if}
    <div class="felt">
      <label for="rettighet-navn">Navn</label>
      <input id="rettighet-navn" bind:value={navn} placeholder="Åpne hovedporten" />
    </div>
    {#if r}
      <label class="valg"><input type="checkbox" bind:checked={aktiv} /> Aktiv</label>
    {/if}
    {#if skjemafeil}<p class="feil" role="alert">{skjemafeil}</p>{/if}
    <div class="knapper">
      <button class="k15-btn k15-btn-primary liten" type="submit" disabled={sender.opptatt}>Lagre</button>
      <button class="k15-btn k15-btn-secondary liten" type="button" onclick={() => (apen = null)}>Avbryt</button>
    </div>
  </form>
{/snippet}

{#if apen === ''}{@render skjema(null)}{/if}

{#each per_drengr as d (d.drengr)}
  <h3>{d.drengr}</h3>
  {#if d.tjeneste}
    <p class="svak innlogging">
      {d.tjeneste.aktiv ? 'Logger inn gjennom Kontakter' : 'Innloggingen gjennom Kontakter er slått av'}
      som «{d.tjeneste.navn}». Registrert {siden(d.tjeneste.endret)}{hvem(d.tjeneste) ? ` av ${hvem(d.tjeneste)}` : ''}.
    </p>
  {/if}
  {#if d.liste.length === 0}
    <p class="svak innlogging">Ingen egne rettigheter: alle som er logget inn, slipper til.</p>
  {:else}
  <table class="tabell">
    <thead>
      <tr><th>Rettighet</th><th>Navn</th><th>Roller</th><th class="skjul-smal">Endret</th><th>Status</th></tr>
    </thead>
    <tbody>
      {#each d.liste as r (r.slug)}
        {@const fast = r.drengr === 'kontakter'}
        <tr
          class:inaktiv={!r.aktiv}
          class:klikk={!fast}
          class:valgt={apen === r.slug}
          onclick={() => (fast ? null : apen === r.slug ? (apen = null) : apne(r))}
        >
          <td><code>{r.slug}</code></td>
          <td>{r.navn}</td>
          <td>{r.antall_roller}</td>
          <td class="skjul-smal">
            {siden(r.endret)}
            {#if hvem(r)}<span class="svak hvem">av {hvem(r)}</span>{/if}
          </td>
          <td>
            {#if fast}
              <Merke merke={{ signal: 'gra', tekst: 'Fast' }} />
            {:else}
              <Merke merke={r.aktiv ? { signal: 'gronn', tekst: 'Aktiv' } : { signal: 'gra', tekst: 'Inaktiv' }} />
            {/if}
          </td>
        </tr>
        {#if apen === r.slug}
          <tr><td colspan="5">{@render skjema(r)}</td></tr>
        {/if}
      {/each}
    </tbody>
  </table>
  {/if}
{/each}

<style>
  .topp {
    display: flex;
    gap: 16px;
    align-items: flex-start;
    justify-content: space-between;
    margin-bottom: 12px;
  }
  .topp p {
    margin: 0;
  }
  .rettighetskjema {
    background: var(--k15-flate);
    border-radius: 12px;
    padding: 14px 16px;
    margin: 8px 0 16px;
  }
  .rettighetskjema h3 {
    margin: 0 0 6px;
    text-transform: none;
  }
  .rad {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
  }
  h3 {
    margin: 20px 0 6px;
    text-transform: capitalize;
  }
  code {
    font-size: 13px;
    color: var(--k15-blaagraa-mork);
  }
  .innlogging {
    margin: 0 0 8px;
  }
  .hvem {
    display: block;
  }
</style>
