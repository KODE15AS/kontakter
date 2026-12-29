<script lang="ts">
  import { api, melding } from '../../lib/api'
  import { app } from '../../lib/app.svelte'
  import { Sender } from '../../lib/sender.svelte'
  import type { Rettighet, Rolle } from '../../lib/typer'

  let roller = $state<Rolle[]>([])
  let rettigheter = $state<Rettighet[]>([])
  let feil = $state('')

  // `null`: ingen skjema. 0: ny rolle. Ellers id-en som redigeres.
  let apen = $state<number | null>(null)
  let navn = $state('')
  let krever_sluttid = $state(false)
  let fiken = $state(false)
  let valgte = $state<string[]>([])
  let skjemafeil = $state('')
  const sender = new Sender()

  const redigert = $derived(roller.find((r) => r.id === apen) ?? null)
  // Super admin og firma-admin: Kontakters egne rettigheter kan ikke endres.
  const fast = $derived(redigert?.fast ?? false)
  const valgbare = $derived(rettigheter.filter((r) => (r.aktiv && r.slug !== 'kontakter:alt') || valgte.includes(r.slug)))
  const per_drengr = $derived(
    [...new Set(valgbare.map((r) => r.drengr))].map((d) => ({ drengr: d, liste: valgbare.filter((r) => r.drengr === d) })),
  )

  function apne(r: Rolle | null) {
    skjemafeil = ''
    if (r === null) {
      apen = 0
      navn = ''
      krever_sluttid = false
      fiken = false
      valgte = []
    } else {
      apen = r.id
      navn = r.navn
      krever_sluttid = r.krever_sluttid
      fiken = r.fiken
      valgte = [...r.rettigheter]
    }
  }

  async function lagre(e: Event) {
    e.preventDefault()
    await sender.send(async () => {
      skjemafeil = ''
      const kropp: Record<string, unknown> = { navn, krever_sluttid, fiken, rettigheter: valgte }
      try {
        if (apen === 0) await api.post('api/roller', kropp)
        else await api.put(`api/roller/${apen}`, kropp)
        app.toast(apen === 0 ? `Rollen ${navn} er laget` : 'Rollen er lagret')
        apen = null
        app.endret()
      } catch (x) {
        skjemafeil = melding(x)
      }
    })
  }

  $effect(() => {
    void app.versjon
    Promise.all([api.hent<Rolle[]>('api/roller'), api.hent<Rettighet[]>('api/rettigheter')])
      .then(([r, rt]) => {
        roller = r
        rettigheter = rt
      })
      .catch((x) => (feil = melding(x)))
  })
</script>

<div class="topp">
  <p class="svak">
    En rolle er en samling rettigheter. «Krever sluttid» betyr at rollen alltid må ha en sluttid (som gjest).
    «Fiken» betyr at personen er en kunde eller leverandør og skal finnes i Fiken.
  </p>
  <button type="button" class="k15-btn k15-btn-primary liten" onclick={() => apne(null)}>Ny rolle</button>
</div>
{#if feil}<p class="feil" role="alert">{feil}</p>{/if}

{#snippet skjema()}
  <form class="skjema rolleskjema" onsubmit={lagre}>
    <h3>{apen === 0 ? 'Ny rolle' : `Rediger ${redigert?.navn}`}</h3>
    <div class="felt">
      <label for="rolle-navn">Navn</label>
      <input id="rolle-navn" bind:value={navn} />
    </div>
    <div class="knapper">
      <label class="valg"><input type="checkbox" bind:checked={krever_sluttid} /> Krever sluttid</label>
      <label class="valg"><input type="checkbox" bind:checked={fiken} /> Fiken (kunde eller leverandør)</label>
    </div>
    <fieldset>
      <legend>Rettigheter</legend>
      {#if fast}
        <p class="svak fast-hint">
          Rettighetene til Kontakter er faste for denne rollen. Rettigheter hos andre Drengir kan du legge til og ta
          ut. Alle som har rollen, får dem med det samme.
        </p>
      {/if}
      {#each per_drengr as d (d.drengr)}
        <div class="drengr">
          <span class="k15-kicker">{d.drengr}</span>
          {#each d.liste as r (r.slug)}
            <label class="valg">
              <input type="checkbox" value={r.slug} bind:group={valgte} disabled={fast && r.drengr === 'kontakter'} />
              {r.navn} <code>{r.slug}</code>
            </label>
          {/each}
        </div>
      {:else}
        <p class="svak">Ingen rettigheter ennå. Lag dem under Rettigheter.</p>
      {/each}
    </fieldset>
    {#if skjemafeil}<p class="feil" role="alert">{skjemafeil}</p>{/if}
    <div class="knapper">
      <button class="k15-btn k15-btn-primary liten" type="submit" disabled={sender.opptatt}>Lagre</button>
      <button class="k15-btn k15-btn-secondary liten" type="button" onclick={() => (apen = null)}>Avbryt</button>
    </div>
  </form>
{/snippet}

{#if apen === 0}{@render skjema()}{/if}

<table class="tabell">
  <thead>
    <tr>
      <th>Rolle</th>
      <th>Rettigheter</th>
      <th class="skjul-smal">Regler</th>
      <th>I bruk</th>
    </tr>
  </thead>
  <tbody>
    {#each roller as r (r.id)}
      <tr class="klikk" class:valgt={apen === r.id} onclick={() => (apen === r.id ? (apen = null) : apne(r))}>
        <td><strong>{r.navn}</strong> <span class="svak">{r.slug}</span></td>
        <td>{#each r.rettigheter as rt}<span class="etikett">{rt}</span>{:else}<span class="svak">ingen</span>{/each}</td>
        <td class="skjul-smal">
          {#if r.krever_sluttid}<span class="etikett">sluttid</span>{/if}
          {#if r.fiken}<span class="etikett">Fiken</span>{/if}
          {#if r.fast}<span class="etikett">fast</span>{/if}
        </td>
        <td>{r.antall_lopende}</td>
      </tr>
      {#if apen === r.id}
        <tr><td colspan="4">{@render skjema()}</td></tr>
      {/if}
    {/each}
  </tbody>
</table>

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
  .rolleskjema {
    background: var(--k15-flate);
    border-radius: 12px;
    padding: 14px 16px;
    margin: 8px 0 16px;
  }
  .rolleskjema h3 {
    margin: 0 0 6px;
  }
  fieldset {
    border: 1px solid var(--k15-linje);
    border-radius: 10px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .fast-hint {
    margin: 0;
  }
  .drengr {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  code {
    font-size: 12px;
    color: var(--k15-noytralgraa);
  }
</style>
