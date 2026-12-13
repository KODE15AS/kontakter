<script lang="ts">
  import { api, melding } from '../../lib/api'
  import { app } from '../../lib/app.svelte'
  import { Sender } from '../../lib/sender.svelte'
  import { treff } from '../../lib/sok'
  import type { FirmaRad, Grupper, Rolle } from '../../lib/typer'

  let data = $state<Grupper | null>(null)
  let roller = $state<Rolle[]>([])
  let firmaer = $state<FirmaRad[]>([])
  let feil = $state('')

  let apen = $state<number | null>(null)
  let navn = $state('')
  let rolle_ider = $state<number[]>([])
  let drengr = $state<string[]>([])
  let firma_ider = $state<number[]>([])
  let firmasok = $state('')
  let skjemafeil = $state('')
  const sender = new Sender()

  const valgbare_firmaer = $derived(
    firmaer.filter((f) => f.aktiv && !f.privat && (firma_ider.includes(f.id) || treff(firmasok, [f.navn, f.orgnr]))),
  )

  function apne(id: number | null) {
    skjemafeil = ''
    firmasok = ''
    const g = data?.grupper.find((x) => x.id === id)
    if (!g) {
      apen = 0
      navn = ''
      rolle_ider = []
      drengr = []
      firma_ider = []
    } else {
      apen = g.id
      navn = g.navn
      rolle_ider = g.roller.map((r) => r.id)
      drengr = [...g.drengr]
      firma_ider = g.firmaer.map((f) => f.id)
    }
  }

  async function lagre(e: Event) {
    e.preventDefault()
    await sender.send(async () => {
      skjemafeil = ''
      const kropp = { navn, roller: rolle_ider, drengr, firmaer: firma_ider }
      try {
        if (apen === 0) await api.post('api/grupper', kropp)
        else await api.put(`api/grupper/${apen}`, kropp)
        app.toast(apen === 0 ? `Gruppen ${navn} er laget` : 'Gruppen er lagret')
        apen = null
        app.endret()
      } catch (x) {
        skjemafeil = melding(x)
      }
    })
  }

  $effect(() => {
    void app.versjon
    Promise.all([api.hent<Grupper>('api/grupper'), api.hent<Rolle[]>('api/roller'), api.hent<FirmaRad[]>('api/firmaer')])
      .then(([g, r, f]) => {
        data = g
        roller = r
        firmaer = f
      })
      .catch((x) => (feil = melding(x)))
  })
</script>

<div class="topp">
  <p class="svak">
    En gruppe sier hvilke roller firmaene i gruppen kan gi, og fra hvilke Drengr rettighetene kan komme. En
    firma-admin kan bare gi rollene i gruppene til firmaet sitt, og bare rettigheter hen har selv.
  </p>
  <button type="button" class="k15-btn k15-btn-primary liten" onclick={() => apne(null)}>Ny gruppe</button>
</div>
{#if feil}<p class="feil" role="alert">{feil}</p>{/if}

{#snippet skjema()}
  <form class="skjema gruppeskjema" onsubmit={lagre}>
    <div class="felt">
      <label for="gruppe-navn">Navn</label>
      <input id="gruppe-navn" bind:value={navn} />
    </div>
    <fieldset>
      <legend>Roller firmaene kan gi</legend>
      {#each roller as r (r.id)}
        <label class="valg"><input type="checkbox" value={r.id} bind:group={rolle_ider} /> {r.navn}</label>
      {/each}
    </fieldset>
    <fieldset>
      <legend>Drengr</legend>
      {#each data?.drengr ?? [] as d}
        <label class="valg"><input type="checkbox" value={d} bind:group={drengr} /> {d}</label>
      {:else}
        <span class="svak">Ingen rettigheter ennå. Lag dem under Rettigheter.</span>
      {/each}
    </fieldset>
    <fieldset class="firmaer">
      <legend>Firmaer ({firma_ider.length})</legend>
      <input type="search" placeholder="Finn firma" aria-label="Finn firma" bind:value={firmasok} />
      <div class="firmaliste">
        {#each valgbare_firmaer as f (f.id)}
          <label class="valg"><input type="checkbox" value={f.id} bind:group={firma_ider} /> {f.navn}</label>
        {/each}
      </div>
    </fieldset>
    {#if skjemafeil}<p class="feil" role="alert">{skjemafeil}</p>{/if}
    <div class="knapper">
      <button class="k15-btn k15-btn-primary liten" type="submit" disabled={sender.opptatt}>Lagre</button>
      <button class="k15-btn k15-btn-secondary liten" type="button" onclick={() => (apen = null)}>Avbryt</button>
    </div>
  </form>
{/snippet}

{#if apen === 0}{@render skjema()}{/if}

<div class="grupper">
  {#each data?.grupper ?? [] as g (g.id)}
    <section class="blokk" class:valgt={apen === g.id}>
      <div class="rad">
        <h3>{g.navn}</h3>
        <span class="svak">{g.slug}</span>
        <button type="button" class="lenke hoyre" onclick={() => (apen === g.id ? (apen = null) : apne(g.id))}>
          {apen === g.id ? 'Lukk' : 'Rediger'}
        </button>
      </div>
      {#if apen === g.id}
        {@render skjema()}
      {:else}
        <dl>
          <dt>Roller</dt>
          <dd>{#each g.roller as r (r.id)}<span class="etikett">{r.navn}</span>{:else}<span class="svak">ingen</span>{/each}</dd>
          <dt>Drengr</dt>
          <dd>{#each g.drengr as d}<span class="etikett">{d}</span>{:else}<span class="svak">ingen</span>{/each}</dd>
          <dt>Firmaer</dt>
          <dd>
            {#each g.firmaer as f (f.id)}<a class="etikett" href={`#/firmaer/${f.id}`}>{f.navn}</a>{:else}<span class="svak">ingen</span>{/each}
          </dd>
        </dl>
      {/if}
    </section>
  {/each}
</div>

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
  .grupper {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .rad h3 {
    margin: 0;
  }
  .hoyre {
    margin-left: auto;
  }
  dl {
    display: grid;
    grid-template-columns: 80px 1fr;
    gap: 6px 12px;
    margin: 10px 0 0;
  }
  dt {
    color: var(--k15-noytralgraa);
    font-size: 13px;
  }
  dd {
    margin: 0;
  }
  a.etikett {
    text-decoration: none;
  }
  .gruppeskjema {
    background: var(--k15-flate);
    border-radius: 12px;
    padding: 14px 16px;
    margin: 10px 0;
  }
  fieldset {
    border: 1px solid var(--k15-linje);
    border-radius: 10px;
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
  }
  .firmaer {
    flex-direction: column;
  }
  .firmaliste {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    max-height: 180px;
    overflow-y: auto;
  }
  .valgt {
    border-color: var(--k15-blaagraa-mork);
  }
</style>
