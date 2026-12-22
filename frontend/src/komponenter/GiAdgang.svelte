<script lang="ts">
  import { onMount } from 'svelte'
  import { api, ApiFeil, melding } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { Sender } from '../lib/sender.svelte'
  import { treff } from '../lib/sok'
  import { felt_for, tid_igjen } from '../lib/tid'
  import type { Finnes, FirmaRad, Gitt, PersonRad, Rolle, RolleValg } from '../lib/typer'
  import Hurtigvalg from './Hurtigvalg.svelte'
  import Skuff from './Skuff.svelte'

  let {
    person_id,
    firma_id,
    ny_person: apne_ny = false,
  }: { person_id?: number; firma_id?: number; ny_person?: boolean } = $props()

  // Fra et personkort handler skuffen om rollene til personen. Fra «Ny
  // person» åpner den på skjemaet for en ny person.
  const tittel = $derived(person_id ? 'Ny rolle' : apne_ny ? 'Ny person' : 'Gi adgang')
  const kicker = $derived(person_id ? 'Roller' : apne_ny ? 'Personer' : 'Ny rolle')

  const super_admin = $derived(app.meg?.super_admin ?? false)

  let personer = $state<PersonRad[]>([])
  let firmaer = $state<FirmaRad[]>([])
  let lastet = $state(false)

  // Hvem: en som finnes, eller en ny.
  let valgt = $state<PersonRad | null>(null)
  let sok = $state('')
  let ny = $state(false)
  let navn = $state('')
  let mobil = $state('')
  let epost = $state('')

  // Hvor: et firma (id), «nytt» eller «privat».
  let firma = $state('')
  let nytt_navn = $state('')
  let nytt_orgnr = $state('')

  let roller = $state<RolleValg[]>([])
  let rolle_id = $state<number | null>(null)
  let finnes = $state<Finnes | null>(null)
  let feil = $state('')
  const sender = new Sender()

  const felt = $derived(felt_for(feil))
  const treffliste = $derived(
    sok.trim().length === 0
      ? []
      : personer
          .filter((p) => p.aktiv && treff(sok, [p.navn, p.mobil, p.epost, ...p.firmaer.map((f) => f.navn)]))
          .slice(0, 8),
  )
  const aktive_firmaer = $derived(firmaer.filter((f) => f.aktiv))
  // For en som finnes: firmaene personen hører til først.
  const firmavalg = $derived.by(() => {
    if (!valgt) return aktive_firmaer
    const egne = new Set(valgt.firmaer.map((f) => f.id))
    return [...aktive_firmaer.filter((f) => egne.has(f.id)), ...aktive_firmaer.filter((f) => !egne.has(f.id))]
  })
  const rolle = $derived(roller.find((r) => r.id === rolle_id) ?? null)
  const klar = $derived((valgt !== null || (ny && navn.trim() !== '')) && firma !== '' && rolle !== null)

  function lukk() {
    app.gi_adgang = null
  }

  async function hent_roller() {
    roller = []
    rolle_id = null
    if (firma === '') return
    try {
      if (firma === 'nytt' || firma === 'privat') {
        const alle = await api.hent<Rolle[]>('api/roller')
        roller = alle.filter((r) => !r.fast)
      } else {
        roller = await api.hent<RolleValg[]>(`api/firmaer/${firma}/roller`)
      }
      if (roller.length === 1) rolle_id = roller[0].id
    } catch (x) {
      feil = melding(x)
    }
  }

  function velg_person(p: PersonRad) {
    valgt = p
    ny = false
    sok = ''
    const egne = p.firmaer.filter((f) => aktive_firmaer.some((a) => a.id === f.id))
    firma = egne.length === 1 ? String(egne[0].id) : firma_id ? String(firma_id) : (egne[0]?.id.toString() ?? '')
    hent_roller()
  }

  function ny_person() {
    ny = true
    valgt = null
    const s = sok.trim()
    if (/^[+\d\s]{5,}$/.test(s)) mobil = s
    else if (s.includes('@')) epost = s
    else navn = s
    sok = ''
  }

  function tekst_for(g: Gitt, hvem: string): string {
    const tid = tid_igjen(g.tildeling.gyldig_til)
    return `${g.tildeling.rolle_navn} gitt til ${hvem} i ${g.tildeling.firma_navn} (${tid})`
  }

  function angre_for(g: Gitt): (() => Promise<void>) | undefined {
    const id = g.tildeling.id
    if (g.ny) return async () => void (await api.post(`api/tildelinger/${id}/angre`))
    const forrige = g.forrige_gyldig_til
    if (forrige === null) return async () => void (await api.post(`api/tildelinger/${id}/endre`, { valg: 'uten' }))
    if (new Date(forrige).getTime() > Date.now() + 60000)
      return async () => void (await api.post(`api/tildelinger/${id}/endre`, { valg: 'tid', gyldig_til: forrige }))
    return undefined
  }

  async function gi(valg: string, gyldig_til?: string, bekreft = false) {
    if (!klar || !rolle) return
    await sender.send(async () => {
      feil = ''
      try {
        let gitt: Gitt
        let hvem: string
        if (valgt) {
          const fid = Number(firma)
          if (!valgt.firmaer.some((f) => f.id === fid)) {
            await api.post(`api/personer/${valgt.id}/firmaer`, { firma_id: fid })
          }
          gitt = await api.post<Gitt>('api/tildelinger', {
            person_id: valgt.id,
            firma_id: fid,
            rolle_id: rolle.id,
            valg,
            gyldig_til,
          })
          hvem = valgt.navn
        } else {
          const kropp: Record<string, unknown> = {
            navn,
            mobil: mobil || null,
            epost: epost || null,
            rolle_id: rolle.id,
            valg,
            gyldig_til,
            bekreft,
          }
          if (firma === 'privat') kropp.privatperson = true
          else if (firma === 'nytt') kropp.nytt_firma = { navn: nytt_navn, orgnr: nytt_orgnr || null }
          else kropp.firma_id = Number(firma)
          const p = await api.post<PersonRad & { gitt: Gitt }>('api/personer', kropp)
          gitt = p.gitt
          hvem = p.navn
        }
        app.toast(tekst_for(gitt, hvem), 'ok', angre_for(gitt))
        app.endret()
        lukk()
      } catch (x) {
        if (x instanceof ApiFeil && x.status === 409) {
          finnes = (x.data as { finnes?: Finnes } | null)?.finnes ?? null
          siste = { valg, gyldig_til }
          return
        }
        feil = melding(x)
      }
    })
  }

  let siste = $state<{ valg: string; gyldig_til?: string } | null>(null)
  let tid_blokk: HTMLElement | undefined = $state()

  // Når rollen er valgt, rulles varighetene fram.
  $effect(() => {
    if (rolle_id !== null) tid_blokk?.scrollIntoView({ block: 'nearest', behavior: 'smooth' })
  })

  onMount(async () => {
    try {
      const [p, f] = await Promise.all([api.hent<PersonRad[]>('api/personer'), api.hent<FirmaRad[]>('api/firmaer')])
      personer = p
      firmaer = f
      if (apne_ny) ny = true
      if (person_id) {
        const p0 = p.find((x) => x.id === person_id)
        if (p0) velg_person(p0)
      } else if (firma_id) {
        firma = String(firma_id)
        hent_roller()
      } else if (f.filter((x) => x.aktiv).length === 1) {
        firma = String(f.find((x) => x.aktiv)!.id)
        hent_roller()
      }
    } catch (x) {
      feil = melding(x)
    }
    lastet = true
  })
</script>

<Skuff {tittel} {kicker} onlukk={lukk}>
  {#if !lastet}
    <p>Laster …</p>
  {:else}
    <section class="blokk">
      <h3>1. Hvem</h3>
      {#if valgt}
        <div class="rad">
          <strong>{valgt.navn}</strong>
          <span class="svak">{valgt.mobil ?? valgt.epost}</span>
          <button type="button" class="lenke" onclick={() => (valgt = null)}>Bytt</button>
        </div>
      {:else if ny}
        <div class="skjema">
          <div class="felt">
            <label for="gi-navn">Navn</label>
            <input id="gi-navn" bind:value={navn} autocomplete="off" />
            {#if felt === 'navn'}<p class="feil" role="alert">{feil}</p>{/if}
          </div>
          <div class="to">
            <div class="felt">
              <label for="gi-mobil">Mobil</label>
              <input id="gi-mobil" type="tel" bind:value={mobil} autocomplete="off" />
              {#if felt === 'mobil'}<p class="feil" role="alert">{feil}</p>{/if}
            </div>
            <div class="felt">
              <label for="gi-epost">E-post</label>
              <input id="gi-epost" type="email" bind:value={epost} autocomplete="off" />
              {#if felt === 'epost'}<p class="feil" role="alert">{feil}</p>{/if}
            </div>
          </div>
          <button type="button" class="lenke" onclick={() => (ny = false)}>Søk etter en som finnes</button>
        </div>
      {:else}
        <div class="skjema">
          <label for="gi-sok">Søk på navn, mobil eller e-post</label>
          <!-- svelte-ignore a11y_autofocus -->
          <input id="gi-sok" type="search" bind:value={sok} autocomplete="off" autofocus />
        </div>
        {#if treffliste.length > 0}
          <ul class="liste treff">
            {#each treffliste as p (p.id)}
              <li>
                <button type="button" class="treffknapp" onclick={() => velg_person(p)}>
                  <strong>{p.navn}</strong>
                  <span class="svak">{p.mobil ?? p.epost} · {p.firmaer.map((f) => f.navn).join(', ')}</span>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
        <button type="button" class="k15-btn k15-btn-secondary liten ny" onclick={ny_person}>+ Ny person</button>
      {/if}
    </section>

    {#if finnes}
      <section class="blokk finnes" role="alert">
        <p>
          <strong>{finnes.navn}</strong> har alt dette nummeret eller denne e-postadressen, i
          {finnes.firmaer.join(', ')}.
        </p>
        <div class="knapper">
          <button
            type="button"
            class="k15-btn k15-btn-primary liten"
            disabled={sender.opptatt}
            onclick={() => {
              finnes = null
              if (siste) gi(siste.valg, siste.gyldig_til, true)
            }}
          >
            Bruk {finnes.navn} og legg til firmaet
          </button>
          <button type="button" class="k15-btn k15-btn-secondary liten" onclick={() => (finnes = null)}>Avbryt</button>
        </div>
      </section>
    {/if}

    {#if valgt || ny}
      <section class="blokk">
        <h3>2. Firma</h3>
        <select aria-label="Firma" bind:value={firma} onchange={hent_roller}>
          <option value="">Velg firma</option>
          {#each firmavalg as f (f.id)}
            <option value={String(f.id)}>
              {f.navn}{valgt && !valgt.firmaer.some((x) => x.id === f.id) ? ' (legges til)' : ''}
            </option>
          {/each}
          {#if ny && super_admin}
            <option value="nytt">Nytt firma …</option>
            <option value="privat">Privatperson (eget firma i navnet)</option>
          {/if}
        </select>
        {#if firma === 'nytt'}
          <div class="skjema nytt">
            <div class="to">
              <div class="felt">
                <label for="gi-fnavn">Navn på firmaet</label>
                <input id="gi-fnavn" bind:value={nytt_navn} />
              </div>
              <div class="felt">
                <label for="gi-orgnr">Organisasjonsnummer</label>
                <input id="gi-orgnr" inputmode="numeric" bind:value={nytt_orgnr} />
              </div>
            </div>
          </div>
        {/if}
        {#if felt === 'firma' || felt === 'orgnr'}<p class="feil" role="alert">{feil}</p>{/if}
      </section>
    {/if}

    {#if firma !== ''}
      <section class="blokk">
        <h3>3. Rolle</h3>
        {#if roller.length === 0}
          <p class="svak">Du kan ikke gi roller i dette firmaet.</p>
        {:else}
          <div class="roller" role="radiogroup" aria-label="Rolle">
            {#each roller as r (r.id)}
              <button
                type="button"
                role="radio"
                aria-checked={rolle_id === r.id}
                class={`brikke ${rolle_id === r.id ? 'pa' : ''}`}
                onclick={() => (rolle_id = r.id)}
              >
                {r.navn}
              </button>
            {/each}
          </div>
        {/if}
      </section>
    {/if}

    {#if rolle}
      <section class="blokk" bind:this={tid_blokk}>
        <h3>4. Hvor lenge</h3>
        <p class="svak">
          {rolle.krever_sluttid ? `${rolle.navn} må ha en sluttid.` : 'Trykk på en varighet for å gi rollen.'}
        </p>
        <Hurtigvalg
          krever_sluttid={rolle.krever_sluttid}
          forvalgt={rolle.krever_sluttid ? '' : 'uten'}
          opptatt={sender.opptatt || !klar}
          onvelg={(v, t) => gi(v, t)}
        />
        {#if felt === 'tid' || felt === 'rolle'}<p class="feil" role="alert">{feil}</p>{/if}
      </section>
    {/if}

    {#if feil && !['navn', 'mobil', 'epost', 'firma', 'orgnr', 'tid', 'rolle'].includes(felt)}
      <p class="feil" role="alert">{feil}</p>
    {/if}
  {/if}
</Skuff>

<style>
  .treff {
    margin: 8px 0;
  }
  .treffknapp {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    width: 100%;
    background: none;
    border: none;
    font: inherit;
    color: var(--k15-tekst);
    text-align: left;
    padding: 4px 6px;
    border-radius: 8px;
    cursor: pointer;
  }
  .treffknapp:hover {
    background: var(--k15-flate);
  }
  .ny {
    margin-top: 8px;
  }
  .nytt {
    margin-top: 8px;
  }
  .roller {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  select {
    width: 100%;
  }
  .finnes {
    border-color: var(--k15-signal-gul);
  }
  .finnes p {
    margin: 0 0 10px;
    color: var(--k15-tekst);
  }
</style>
