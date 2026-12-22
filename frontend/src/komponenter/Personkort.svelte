<script lang="ts">
  import { api, melding } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { Sender } from '../lib/sender.svelte'
  import { invitasjon_merke, person_merke, tildeling_merke } from '../lib/status'
  import { BEKREFT_VALG, felt_for, siden, tid_igjen, varighet, vis_tid } from '../lib/tid'
  import type { FirmaRad, Kanal, Person, Tildeling } from '../lib/typer'
  import Hurtigvalg from './Hurtigvalg.svelte'
  import Merke from './Merke.svelte'
  import Passkeyliste from './Passkeyliste.svelte'
  import Skuff from './Skuff.svelte'

  let { id, onlukk }: { id: number; onlukk: () => void } = $props()

  let person = $state<Person | null>(null)
  let feil = $state('')
  let na = $state(new Date())

  let redigerer = $state(false)
  let navn = $state('')
  let mobil = $state('')
  let epost = $state('')
  let skjemafeil = $state('')

  let endrer = $state<number | null>(null)
  let vis_utlopte = $state(false)
  let firmaer = $state<FirmaRad[]>([])
  let nytt_firma = $state('')
  let kanal = $state<Kanal>('sms')
  const sender = new Sender()

  let logg_ut_sikker = $state(false)
  let bekreft = $state('15')

  /** Hvor lenge en innlogging eller bekreftelse gjelder for personen. */
  async function sett_bekreftelse() {
    const minutter = Number(bekreft)
    await sender.send(async () => {
      try {
        await api.put(`api/personer/${id}/bekreftelse`, { minutter })
        if (app.meg?.id === id) app.meg = { ...app.meg, bekreft_minutter: minutter }
        app.toast(`Bekreftelsen gjelder nå i ${varighet(minutter)}`)
        await last()
      } catch (x) {
        app.toast(melding(x), 'feil')
        bekreft = String(person?.bekreft_minutter ?? 15)
      }
    })
  }

  async function logg_ut_overalt() {
    if (!person) return
    const id = person.id
    await sender.send(async () => {
      try {
        await api.post(`api/personer/${id}/logg-ut`)
        logg_ut_sikker = false
        app.toast('Personen er logget ut overalt')
      } catch (x) {
        app.toast(melding(x), 'feil')
      }
    })
  }

  const felt = $derived(felt_for(skjemafeil))
  const lopende = $derived((person?.tildelinger ?? []).filter((t) => t.lopende))
  const utlopte = $derived((person?.tildelinger ?? []).filter((t) => !t.lopende))
  const andre_firmaer = $derived(
    firmaer.filter((f) => f.aktiv && !(person?.firmaer ?? []).some((pf) => pf.id === f.id)),
  )

  async function last() {
    try {
      person = await api.hent<Person>(`api/personer/${id}`)
      bekreft = String(person.bekreft_minutter)
      na = new Date()
      if (person.mobil === null) kanal = 'epost'
    } catch (x) {
      feil = melding(x)
    }
  }

  function rediger() {
    if (!person) return
    navn = person.navn
    mobil = person.mobil ?? ''
    epost = person.epost ?? ''
    skjemafeil = ''
    redigerer = true
  }

  async function lagre(e: Event) {
    e.preventDefault()
    await sender.send(async () => {
      skjemafeil = ''
      try {
        person = await api.put<Person>(`api/personer/${id}`, { navn, mobil: mobil || null, epost: epost || null })
        redigerer = false
        app.toast('Lagret')
        app.endret()
      } catch (x) {
        skjemafeil = melding(x)
      }
    })
  }

  async function utfor(f: () => Promise<unknown>, tekst: string, angre?: () => Promise<void>) {
    await sender.send(async () => {
      try {
        await f()
        endrer = null
        app.toast(tekst, 'ok', angre)
        app.endret()
        await last()
      } catch (x) {
        app.toast(melding(x), 'feil')
      }
    })
  }

  function tilbake_til(t: Tildeling, forrige: string | null): (() => Promise<void>) | undefined {
    if (forrige === null) return async () => void (await api.post(`api/tildelinger/${t.id}/endre`, { valg: 'uten' }))
    if (new Date(forrige).getTime() > Date.now() + 60000)
      return async () => void (await api.post(`api/tildelinger/${t.id}/endre`, { valg: 'tid', gyldig_til: forrige }))
    return undefined
  }

  function endre(t: Tildeling, valg: string, gyldig_til?: string) {
    const forrige = t.gyldig_til
    return utfor(
      () => api.post(`api/tildelinger/${t.id}/endre`, { valg, gyldig_til }),
      `Ny sluttid for ${t.rolle_navn}`,
      tilbake_til(t, forrige),
    )
  }

  function avslutt(t: Tildeling) {
    return utfor(
      () => api.post(`api/tildelinger/${t.id}/avslutt`),
      `${t.rolle_navn} i ${t.firma_navn} er avsluttet`,
      tilbake_til(t, t.gyldig_til),
    )
  }

  function sett_aktiv(aktiv: boolean) {
    return utfor(
      () => api.put(`api/personer/${id}`, { aktiv }),
      aktiv ? 'Personen er aktivert' : 'Personen er deaktivert, og rollene er avsluttet',
    )
  }

  function legg_til_firma() {
    if (!nytt_firma) return
    const fid = Number(nytt_firma)
    nytt_firma = ''
    return utfor(() => api.post(`api/personer/${id}/firmaer`, { firma_id: fid }), 'Firmaet er lagt til')
  }

  function fjern_firma(fid: number, fnavn: string) {
    return utfor(
      () => api.post(`api/personer/${id}/firmaer/${fid}/fjern`),
      `Fjernet fra ${fnavn}, og rollene der er avsluttet`,
    )
  }

  async function inviter() {
    await sender.send(async () => {
      try {
        const svar = await api.post<{ status: string; melding: string | null }>(`api/personer/${id}/invitasjon`, {
          kanal,
        })
        if (svar.status === 'sendt') app.toast('Nøkkelinvitasjonen er sendt')
        else app.toast(svar.melding ?? 'Invitasjonen ble ikke sendt', 'feil')
        await last()
      } catch (x) {
        app.toast(melding(x), 'feil')
      }
    })
  }

  $effect(() => {
    void id
    void app.versjon
    last()
  })

  $effect(() => {
    api
      .hent<FirmaRad[]>('api/firmaer')
      .then((f) => (firmaer = f))
      .catch(() => {})
    const klokke = setInterval(() => (na = new Date()), 30000)
    return () => clearInterval(klokke)
  })
</script>

<Skuff tittel={person?.navn ?? 'Person'} kicker="Person" {onlukk}>

  {#if !person}
    {#if feil}<p class="feil" role="alert">{feil}</p>{:else}<p>Laster …</p>{/if}
  {:else}
    <section class="blokk">
      <div class="rad topp">
        <Merke merke={person_merke(person)} />
        <span class="svak">Endret {siden(person.endret, na)}</span>
        {#if person.kan_endre && !redigerer}
          <button type="button" class="lenke hoyre" onclick={rediger}>Rediger</button>
        {/if}
      </div>
      {#if redigerer}
        <form class="skjema" onsubmit={lagre}>
          <div class="felt">
            <label for="pk-navn">Navn</label>
            <input id="pk-navn" bind:value={navn} />
            {#if felt === 'navn'}<p class="feil" role="alert">{skjemafeil}</p>{/if}
          </div>
          <div class="to">
            <div class="felt">
              <label for="pk-mobil">Mobil</label>
              <input id="pk-mobil" type="tel" bind:value={mobil} />
              {#if felt === 'mobil'}<p class="feil" role="alert">{skjemafeil}</p>{/if}
            </div>
            <div class="felt">
              <label for="pk-epost">E-post</label>
              <input id="pk-epost" type="email" bind:value={epost} />
              {#if felt === 'epost'}<p class="feil" role="alert">{skjemafeil}</p>{/if}
            </div>
          </div>
          {#if skjemafeil && !['navn', 'mobil', 'epost'].includes(felt)}
            <p class="feil" role="alert">{skjemafeil}</p>
          {/if}
          <div class="knapper">
            <button class="k15-btn k15-btn-primary liten" type="submit" disabled={sender.opptatt}>Lagre</button>
            <button class="k15-btn k15-btn-secondary liten" type="button" onclick={() => (redigerer = false)}>
              Avbryt
            </button>
          </div>
        </form>
      {:else}
        <dl class="kontakt">
          <dt>Mobil</dt>
          <dd>
            {#if person.mobil}
              <a href={`tel:${person.mobil}`}>{person.mobil}</a>
              {#if person.mobil_bekreftet}<span class="etikett">bekreftet</span>{/if}
            {:else}<span class="svak">ikke satt</span>{/if}
          </dd>
          <dt>E-post</dt>
          <dd>
            {#if person.epost}
              <a href={`mailto:${person.epost}`}>{person.epost}</a>
              {#if person.epost_bekreftet}<span class="etikett">bekreftet</span>{/if}
            {:else}<span class="svak">ikke satt</span>{/if}
          </dd>
        </dl>
      {/if}
    </section>

    <section class="blokk">
      <div class="rad overskrift">
        <h3>Roller</h3>
        {#if person.aktiv}
          <!-- Åpner valget av rolle, med personen valgt. -->
          <button
            type="button"
            class="k15-btn k15-btn-secondary liten hoyre"
            onclick={() => (app.gi_adgang = { person_id: id })}
          >
            Redigere
          </button>
        {/if}
      </div>
      {#if lopende.length === 0}
        <p class="svak">Ingen roller nå.</p>
      {:else}
        <ul class="liste">
          {#each lopende as t (t.id)}
            <li class="tildeling">
              <div class="rad">
                <strong>{t.rolle_navn}</strong>
                <span class="svak">i {t.firma_navn}</span>
                <Merke merke={tildeling_merke(t.gyldig_til, na)} />
              </div>
              <div class="rad">
                <span class="svak">{tid_igjen(t.gyldig_til, na)}</span>
                {#if person.kan_endre}
                  <span class="knapper hoyre">
                    <button
                      type="button"
                      class="k15-btn k15-btn-secondary liten"
                      onclick={() => (endrer = endrer === t.id ? null : t.id)}
                    >
                      Endre sluttid
                    </button>
                    <button
                      type="button"
                      class="k15-btn k15-btn-secondary liten"
                      disabled={sender.opptatt}
                      onclick={() => avslutt(t)}
                    >
                      Avslutt nå
                    </button>
                  </span>
                {/if}
              </div>
              {#if endrer === t.id}
                <Hurtigvalg
                  krever_sluttid={t.krever_sluttid}
                  opptatt={sender.opptatt}
                  onvelg={(v, tid) => endre(t, v, tid)}
                />
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
      {#if utlopte.length > 0}
        <button type="button" class="lenke" onclick={() => (vis_utlopte = !vis_utlopte)}>
          {vis_utlopte ? 'Skjul' : 'Vis'} utløpte ({utlopte.length})
        </button>
        {#if vis_utlopte}
          <ul class="liste utlopte">
            {#each utlopte as t (t.id)}
              <li class="tildeling">
                <div class="rad">
                  <span>{t.rolle_navn}</span>
                  <span class="svak">i {t.firma_navn}, sluttet {t.gyldig_til ? vis_tid(t.gyldig_til) : ''}</span>
                  {#if person.kan_endre && person.aktiv}
                    <button
                      type="button"
                      class="lenke hoyre"
                      onclick={() => (endrer = endrer === t.id ? null : t.id)}
                    >
                      Gi på nytt
                    </button>
                  {/if}
                </div>
                {#if endrer === t.id}
                  <Hurtigvalg
                    krever_sluttid={t.krever_sluttid}
                    opptatt={sender.opptatt}
                    onvelg={(v, tid) => endre(t, v, tid)}
                  />
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
      {/if}
    </section>

    <section class="blokk">
      <h3>Firmaer</h3>
      <ul class="liste">
        {#each person.firmaer as f (f.id)}
          <li class="rad">
            <a href={`#/firmaer/${f.id}`}>{f.navn}</a>
            {#if f.privat}<span class="etikett">privat</span>{/if}
            {#if f.fiken_kontaktperson_id || (f.privat && f.fiken_kontakt_id)}
              <span class="etikett">i Fiken</span>
            {/if}
            {#if person.kan_endre && person.firmaer.length > 1}
              <button
                type="button"
                class="lenke hoyre"
                disabled={sender.opptatt}
                onclick={() => fjern_firma(f.id, f.navn)}
              >
                Fjern
              </button>
            {/if}
          </li>
        {/each}
      </ul>
      {#if person.kan_endre && andre_firmaer.length > 0}
        <div class="knapper legg-til">
          <select aria-label="Legg til firma" bind:value={nytt_firma}>
            <option value="">Legg til i firma …</option>
            {#each andre_firmaer as f (f.id)}<option value={String(f.id)}>{f.navn}</option>{/each}
          </select>
          <button
            type="button"
            class="k15-btn k15-btn-secondary liten"
            disabled={!nytt_firma || sender.opptatt}
            onclick={legg_til_firma}
          >
            Legg til
          </button>
        </div>
      {/if}
    </section>

    {#if app.meg?.super_admin}
      <section class="blokk">
        <h3>Passkeys</h3>
        <Passkeyliste person={person.id} />
        <div class="felt bekreftelse">
          <label for="pk-bekreft">Bekreft på nytt etter</label>
          <select id="pk-bekreft" bind:value={bekreft} disabled={sender.opptatt} onchange={sett_bekreftelse}>
            {#each BEKREFT_VALG as m (m)}
              <option value={String(m)}>{varighet(m)}{m === 15 ? ' (standard)' : ''}</option>
            {/each}
          </select>
          <p class="svak">
            Så lenge gjelder en innlogging eller en bekreftelse med passkey eller kode. Etterpå spør Kontakter på
            nytt før roller og rettigheter endres, og før en ny passkey legges til.
          </p>
        </div>
      </section>
      <section class="blokk">
        <h3>Innlogging</h3>
        <p class="svak">For en mistet telefon: avslutter alle innloggingene til personen, i alle tjenestene.</p>
        {#if !logg_ut_sikker}
          <button type="button" class="k15-btn k15-btn-secondary liten" onclick={() => (logg_ut_sikker = true)}>
            Logg ut overalt
          </button>
        {:else}
          <div class="knapper">
            <button type="button" class="k15-btn k15-btn-primary liten" disabled={sender.opptatt} onclick={logg_ut_overalt}>
              Ja, logg ut {person.navn}
            </button>
            <button type="button" class="k15-btn k15-btn-secondary liten" onclick={() => (logg_ut_sikker = false)}>
              Avbryt
            </button>
          </div>
        {/if}
      </section>
    {/if}

    <section class="blokk">
      <h3>Nøkkel</h3>
      {#if !app.meg?.nokkel_koblet}
        <p class="svak">Nøkkeltjenesten er ikke koblet til.</p>
      {:else if person.aktiv}
        <div class="knapper">
          <select aria-label="Kanal" bind:value={kanal}>
            <option value="sms" disabled={!person.mobil}>SMS</option>
            <option value="epost" disabled={!person.epost}>E-post</option>
            <option value="begge" disabled={!person.mobil || !person.epost}>SMS og e-post</option>
          </select>
          <button type="button" class="k15-btn k15-btn-primary liten" disabled={sender.opptatt} onclick={inviter}>
            Send nøkkelinvitasjon
          </button>
        </div>
      {/if}
      {#if person.invitasjoner.length > 0}
        <ul class="liste">
          {#each person.invitasjoner as i (i.id)}
            <li class="rad">
              <Merke merke={invitasjon_merke(i.status)} />
              <span class="svak">{vis_tid(i.tid)} · {i.kanal === 'begge' ? 'SMS og e-post' : i.kanal === 'sms' ? 'SMS' : 'e-post'}</span>
              {#if i.melding}<span class="svak">({i.melding})</span>{/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    {#if person.kan_endre}
      <div class="knapper">
        <button
          type="button"
          class="k15-btn k15-btn-secondary liten"
          disabled={sender.opptatt}
          onclick={() => sett_aktiv(!person!.aktiv)}
        >
          {person.aktiv ? 'Deaktiver personen' : 'Aktiver personen'}
        </button>
      </div>
    {/if}
  {/if}
</Skuff>

<style>
  .topp {
    margin-bottom: 8px;
  }
  .hoyre {
    margin-left: auto;
  }
  .overskrift {
    margin-bottom: 10px;
  }
  .overskrift h3 {
    margin: 0;
  }
  .kontakt {
    display: grid;
    grid-template-columns: 80px 1fr;
    gap: 6px 12px;
    margin: 0;
  }
  .kontakt dt {
    color: var(--k15-noytralgraa);
    font-size: 13px;
  }
  .kontakt dd {
    margin: 0;
    color: var(--k15-tekst);
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
  }
  .kontakt a {
    color: var(--k15-blaagraa-mork);
  }
  .tildeling {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .utlopte {
    margin-top: 6px;
    opacity: 0.75;
  }
  .legg-til {
    margin-top: 10px;
  }
  .bekreftelse {
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--k15-linje);
  }
  .bekreftelse select {
    max-width: 240px;
  }
  .bekreftelse p {
    margin: 6px 0 0;
  }
  .liste a {
    color: var(--k15-blaagraa-mork);
  }
</style>
