<script lang="ts">
  // Veiviseren for én hemmelighet: hva og hvorfor, verdien, og i bruk.
  // Verdien sendes rett til Bitvordr og tømmes her straks den er lagret.
  import { onDestroy, untrack } from 'svelte'
  import {
    alder,
    bitvordr,
    bv_melding,
    BvFeil,
    er_nokkelfil,
    fullt_navn,
    mottakere,
    par_tekst,
    resultat,
    sjekkliste,
    vis_drengr,
    type Fremdrift,
    type Modus,
    type Sak,
  } from '../../lib/bitvordr'
  import { Sender } from '../../lib/sender.svelte'

  type Props = {
    sak: Sak
    modus: Modus
    kan_skrive: boolean
    /** Hvorfor veiviseren er låst, når `kan_skrive` er false. */
    grunn: string
    /** Bitvordr har gitt alt fra registeret. Uten innsyn mangler kilden. */
    innsyn: boolean
    onlukk: (endret: boolean) => void
  }
  let { sak, modus, kan_skrive, grunn, innsyn, onlukk }: Props = $props()

  type Lop = { til: string; ordre: string | null; fremdrift: Fremdrift | null; feil: string; treg: boolean }

  // Veiviseren lages på nytt for hver sak ({#key} i Hemmeligheter), så
  // dette leses én gang og endrer seg ikke mens den er åpen.
  const forst = untrack(() => sak)
  const tekst = par_tekst(forst.lesbar_type)
  const fil = er_nokkelfil(forst)
  const ny = forst.hva === 'ny'
  const alle_mottakere = mottakere(forst)
  const gammel_lesbar = forst.par?.lesbar?.verdi ?? ''
  const STEG = ['Hva og hvorfor', 'Verdien', 'Ta i bruk']

  let steg = $state(1)
  let lesbar = $state(gammel_lesbar || forst.beskrivelse?.lesbar || '')
  let verdi = $state('')
  let lag = $state<'lim' | 'generer'>(forst.beskrivelse?.generer && !fil ? 'generer' : 'lim')
  let omstart = $state(true)
  let valgte = $state<string[]>([...alle_mottakere])
  let bekreft = $state<Record<string, string>>({})

  // Kjøringen i steg 3.
  let lagret = $state<'venter' | 'gar' | 'ok' | 'feil'>('venter')
  let lagret_sider = $state<string[]>([])
  let lagre_feil = $state('')
  let lop = $state<Lop[]>([])
  let fase = $state<'klar' | 'kjorer' | 'ferdig'>('klar')
  let angret = $state(false)
  let endret = $state(false)
  const sender = new Sender()
  let lever = true
  onDestroy(() => (lever = false))

  const steg2_ok = $derived(lesbar.trim() !== '' && !lesbar.includes('\n') && (lag === 'generer' || verdi.trim() !== ''))
  const kritiske = $derived(omstart ? valgte.filter((m) => modus.kritiske.includes(m)) : [])
  const bekreftet = $derived(kritiske.every((m) => (bekreft[m] ?? '').trim() === m))
  const alt_ok = $derived(fase === 'ferdig' && lagret === 'ok' && lop.every((l) => l.fremdrift?.utfall?.ok === true))
  // Angring krever at det fantes en verdi fra før.
  const kan_angre = $derived(alt_ok && !ny && !angret && (sak.par?.hemmelig?.versjoner ?? 0) >= 1)
  const handling = $derived(valgte.length === 0 ? 'Lagre' : omstart ? 'Lagre og ta i bruk' : 'Lagre og installer')
  // Før kjøringen vises sjekklisten for det som kommer til å skje.
  const vis_lop = $derived<Lop[]>(
    fase === 'klar' ? valgte.map((til) => ({ til, ordre: null, fremdrift: null, feil: '', treg: false })) : lop,
  )

  function ga_til(n: number) {
    if (fase !== 'klar' || n > steg) return
    steg = n
  }

  function vent(ms: number) {
    return new Promise((r) => setTimeout(r, ms))
  }

  /** Bestiller levering til én drengr og følger den til den er ferdig. */
  async function installer(l: Lop): Promise<boolean> {
    try {
      const svar = await bitvordr.post<{ ordre: string }>('api/lever', {
        consumer: sak.consumer,
        service: sak.service,
        par: sak.lesbar_type,
        til: l.til,
        omstart,
        bekreft: bekreft[l.til] ?? null,
      })
      l.ordre = svar.ordre
    } catch (x) {
      l.feil = bv_melding(x)
      return false
    }
    const start = Date.now()
    let feil_pa_rad = 0
    while (lever) {
      try {
        l.fremdrift = await bitvordr.hent<Fremdrift>(`api/ordre/${l.ordre}`)
        feil_pa_rad = 0
        if (l.fremdrift.utfall) return l.fremdrift.utfall.ok
      } catch (x) {
        // Under en omstart av en kritisk drengr kan forbindelsen falle et øyeblikk.
        feil_pa_rad++
        if (x instanceof BvFeil && x.status === 404) {
          l.feil = 'Bitvordr kjenner ikke ordren lenger. Se oversikten per drengr'
          return false
        }
      }
      const brukt = Date.now() - start
      l.treg = (l.fremdrift?.steg === 'ko' && brukt > 20_000) || feil_pa_rad > 5
      if (brukt > 8 * 60_000) {
        l.feil = 'Dette tar lengre tid enn ventet. Se oversikten per drengr'
        return false
      }
      await vent(1000)
    }
    return false
  }

  /** Installerer hos mottakerne én etter én, og stopper ved den første som ikke går bra. */
  async function installer_alle() {
    lop = valgte.map((til) => ({ til, ordre: null, fremdrift: null, feil: '', treg: false }))
    for (const l of lop) {
      if (!(await installer(l))) break
    }
    fase = 'ferdig'
  }

  async function kjor() {
    await sender.send(async () => {
      fase = 'kjorer'
      lagret = 'gar'
      lagre_feil = ''
      endret = true
      try {
        const kropp: Record<string, unknown> = { consumer: sak.consumer, service: sak.service, par: sak.lesbar_type }
        if (ny || lesbar.trim() !== gammel_lesbar) kropp.lesbar = lesbar.trim()
        if (lag === 'generer') kropp.generer = true
        else kropp.verdi = verdi
        const svar = await bitvordr.post<{ lagret: string[] }>('api/lagre', kropp)
        lagret_sider = svar.lagret.map((n) => n.split('/')[2])
        lagret = 'ok'
        verdi = ''
      } catch (x) {
        lagret = 'feil'
        lagre_feil = bv_melding(x)
        fase = 'klar'
        return
      }
      await installer_alle()
    })
  }

  /** Legger den forrige versjonen inn som nyeste, og installerer den på samme måte. */
  async function angre() {
    await sender.send(async () => {
      fase = 'kjorer'
      lagret = 'gar'
      lagre_feil = ''
      angret = true
      try {
        const sider = lagret_sider.filter((s) => s === sak.hemmelig_type || (sak.par?.lesbar?.versjoner ?? 0) >= 1)
        await bitvordr.post('api/angre', { consumer: sak.consumer, service: sak.service, par: sak.lesbar_type, sider })
        lagret = 'ok'
      } catch (x) {
        lagret = 'feil'
        lagre_feil = bv_melding(x)
        fase = 'ferdig'
        return
      }
      await installer_alle()
    })
  }

  function velg(til: string, pa: boolean) {
    valgte = pa ? alle_mottakere.filter((m) => m === til || valgte.includes(m)) : valgte.filter((m) => m !== til)
  }
</script>

<div class="veiviser">
  <div class="hodet">
    <button type="button" class="lenke" disabled={fase === 'kjorer'} onclick={() => onlukk(endret)}>← Alle hemmeligheter</button>
    <span class="k15-kicker">
      {sak.inngang === 'bestilt' ? 'Venter på deg' : 'I bruk'} · {ny ? 'ny hemmelighet' : 'bytte'}
    </span>
    <h3>{vis_drengr(sak.consumer)}: {sak.service}</h3>
    <p class="formal">{sak.beskrivelse?.formal ?? `${tekst.navn} som ${sak.consumer} bruker mot ${sak.service}.`}</p>
  </div>

  <ol class="steg" aria-label="Stegene i veiviseren">
    {#each STEG as navn, i (navn)}
      {@const n = i + 1}
      <li class:na={steg === n} class:gjort={steg > n || (n === 3 && alt_ok)}>
        <button type="button" disabled={fase !== 'klar' || n > steg} aria-current={steg === n ? 'step' : undefined} onclick={() => ga_til(n)}>
          <span class="nr" aria-hidden="true">{steg > n || (n === 3 && alt_ok) ? '✓' : n}</span>
          <span class="navn">{navn}</span>
        </button>
      </li>
    {/each}
  </ol>

  {#if steg === 1}
    <section aria-label="Hva og hvorfor">
      <dl class="fakta">
        <dt>Brukes til</dt>
        <dd>
          {#if sak.beskrivelse}
            {sak.beskrivelse.formal}
          {:else}
            <span class="svak">Ikke beskrevet ennå. Agenten som forvalter {sak.consumer}, kan beskrive den i registeret til Bitvordr.</span>
          {/if}
        </dd>
        <dt>Verdien kommer fra</dt>
        <dd>
          {#if !innsyn}
            <span class="svak">Vises når du er koblet til Bitvordr.</span>
          {:else if sak.beskrivelse?.kilde}
            {sak.beskrivelse.kilde}
          {:else if sak.beskrivelse?.generer}
            Vi lager den selv. Bitvordr kan lage den for deg i neste steg.
          {:else}
            <span class="svak">Ikke beskrevet. Verdien utstedes av {sak.service}.</span>
          {/if}
        </dd>
        <dt>Brukes av</dt>
        <dd>
          {#if sak.consumer === 'shared'}
            {alle_mottakere.length > 0 ? alle_mottakere.map(vis_drengr).join(', ') : 'Ingen drengr ennå'}
            <span class="svak">(delt: tjenesten gir bare én nøkkel)</span>
          {:else}
            {vis_drengr(sak.consumer)}
          {/if}
        </dd>
        <dt>Type</dt>
        <dd>{tekst.navn}</dd>
        {#if sak.inngang === 'bestilt'}
          <dt>{sak.hva === 'bytt' ? 'Bytte bedt om av' : 'Bestilt av'}</dt>
          <dd>
            {sak.beskrivelse?.av || 'ukjent'}{sak.beskrivelse?.dato ? `, ${sak.beskrivelse.dato}` : ''}
            {#if sak.beskrivelse?.bytt_grunn}<span class="grunn">{sak.beskrivelse.bytt_grunn}</span>{/if}
          </dd>
        {/if}
        {#if sak.par?.hemmelig}
          <dt>I dag</dt>
          <dd>
            Verdien ble lagt inn {alder(sak.par.hemmelig.opprettet)}.
            {#if sak.par.hemmelig.versjoner > 1}
              {sak.par.hemmelig.versjoner - 1} eldre {sak.par.hemmelig.versjoner === 2 ? 'verdi' : 'verdier'} ligger i reserve.
            {/if}
          </dd>
        {/if}
        <dt>Navn i Bitwarden</dt>
        <dd class="navnene">
          <code>{fullt_navn(sak, sak.lesbar_type)}</code>
          <code>{fullt_navn(sak, sak.hemmelig_type)}</code>
        </dd>
      </dl>
      <div class="knapper">
        <button type="button" class="k15-btn k15-btn-primary" disabled={!kan_skrive} title={kan_skrive ? undefined : grunn} onclick={() => (steg = 2)}>
          Neste: Verdien
        </button>
        {#if !kan_skrive}<span class="svak">{grunn}</span>{/if}
      </div>
    </section>
  {:else if steg === 2}
    <form
      class="skjema"
      aria-label="Verdien"
      autocomplete="off"
      onsubmit={(e) => {
        e.preventDefault()
        if (steg2_ok) steg = 3
      }}
    >
      <div class="felt">
        <label for="hem-lesbar">{tekst.lesbar}</label>
        <input id="hem-lesbar" bind:value={lesbar} spellcheck="false" autocapitalize="off" autocomplete="off" />
        <span class="svak">{tekst.hjelp}</span>
      </div>

      <fieldset class="valgene">
        <legend>{tekst.hemmelig}</legend>
        <label class="valgkort" class:valgt={lag === 'lim'}>
          <input type="radio" name="hem-lag" value="lim" bind:group={lag} />
          <span>
            <strong>Lim inn verdien fra {sak.service}</strong>
            <span class="svak">Du har laget eller hentet den hos tjenesten.</span>
          </span>
        </label>
        {#if !fil}
          <label class="valgkort" class:valgt={lag === 'generer'}>
            <input type="radio" name="hem-lag" value="generer" bind:group={lag} />
            <span>
              <strong>La Bitvordr lage den</strong>
              <span class="svak">40 tilfeldige tegn. For verdier vi eier selv, som databasepassord.</span>
            </span>
          </label>
        {/if}
      </fieldset>

      {#if lag === 'lim'}
        <div class="felt">
          <label for="hem-verdi">{tekst.hemmelig}</label>
          {#if fil}
            <textarea
              id="hem-verdi"
              class="maskert"
              rows="5"
              bind:value={verdi}
              placeholder="Lim inn innholdet i fila"
              spellcheck="false"
              autocapitalize="off"
              autocomplete="off"
              data-1p-ignore
              data-lpignore="true"
              data-bwignore
            ></textarea>
          {:else}
            <input
              id="hem-verdi"
              type="password"
              bind:value={verdi}
              placeholder="Lim inn verdien"
              spellcheck="false"
              autocapitalize="off"
              autocomplete="new-password"
              data-1p-ignore
              data-lpignore="true"
              data-bwignore
            />
          {/if}
          <span class="svak">Verdien vises ikke her og kan ikke hentes ut igjen.</span>
        </div>
        <p class="merknad">
          Bitvordr bytter ikke verdien hos {sak.service}. Lag den nye der først.
          {#if sak.beskrivelse?.kilde}<span class="kilde">{sak.beskrivelse.kilde}</span>{/if}
        </p>
      {:else}
        <p class="merknad">
          Bitvordr lager verdien, og den vises ikke.
          {#if !ny}
            {sak.service} må få den samme verdien, ellers slipper ikke {vis_drengr(sak.consumer)} inn. Blir drengen ikke frisk i
            neste steg, settes den forrige verdien tilbake.
          {/if}
          {#if sak.beskrivelse?.kilde}<span class="kilde">{sak.beskrivelse.kilde}</span>{/if}
        </p>
      {/if}

      <div class="knapper">
        <button type="submit" class="k15-btn k15-btn-primary" disabled={!steg2_ok}>Neste: Ta i bruk</button>
        <button type="button" class="k15-btn k15-btn-secondary" onclick={() => (steg = 1)}>Tilbake</button>
      </div>
    </form>
  {:else}
    <section aria-label="Ta i bruk">
      {#if fase === 'klar'}
        {#if sak.consumer === 'shared'}
          <fieldset class="mottakere">
            <legend>Installeres hos</legend>
            {#each alle_mottakere as m (m)}
              <label class="valg">
                <input type="checkbox" checked={valgte.includes(m)} onchange={(e) => velg(m, e.currentTarget.checked)} />
                {vis_drengr(m)}
              </label>
            {:else}
              <span class="svak">Ingen drengr har denne ennå. Den lagres i Bitwarden og installeres fra oversikten per drengr.</span>
            {/each}
          </fieldset>
        {/if}

        {#if valgte.length > 0}
          <label class="valg omstart">
            <input type="checkbox" bind:checked={omstart} />
            <span>
              <strong>Start {valgte.map(vis_drengr).join(' og ')} på nytt, og sjekk at {valgte.length === 1 ? 'den' : 'de'} er frisk{valgte.length === 1 ? '' : 'e'}</strong>
              <span class="svak">
                Bare containerne som leser hemmeligheten, startes. Blir de ikke friske, settes den forrige verdien tilbake.
                Uten omstart tas verdien i bruk neste gang drengen startes.
              </span>
            </span>
          </label>
        {/if}

        {#each kritiske as m (m)}
          <div class="kritisk" role="group" aria-label={`Bekreft omstart av ${m}`}>
            <strong>{vis_drengr(m)} er en kritisk drengr</strong>
            <p>Mange drengir står på den. Mens den starter på nytt, mister de forbindelsen i noen sekunder.</p>
            <label for={`hem-bekreft-${m}`}>Skriv <code>{m}</code> for å bekrefte</label>
            <input id={`hem-bekreft-${m}`} bind:value={bekreft[m]} spellcheck="false" autocapitalize="off" autocomplete="off" />
          </div>
        {/each}
      {/if}

      {#if fase === 'klar'}<p class="dette svak">Dette skjer når du trykker «{handling}»:</p>{/if}
      <div class="lopene" aria-live="polite">
        {#each vis_lop as l (l.til)}
          {@const u = l.fremdrift?.utfall}
          <div class="lop">
            {#if vis_lop.length > 1}<h4>{vis_drengr(l.til)}</h4>{/if}
            <ul class="sjekkliste">
              {#each sjekkliste(l.til, omstart, lagret, l.fremdrift) as p (p.tekst)}
                <li class={p.tilstand}>
                  <span class="ikon" aria-hidden="true">
                    {#if p.tilstand === 'ok'}✓{:else if p.tilstand === 'feil'}✕{:else if p.tilstand === 'hoppet'}–{/if}
                  </span>
                  <span>{p.tekst}</span>
                  <span class="skjult">
                    {p.tilstand === 'ok' ? 'ferdig' : p.tilstand === 'feil' ? 'gikk ikke' : p.tilstand === 'gar' ? 'pågår' : p.tilstand === 'hoppet' ? 'ikke gjort' : 'venter'}
                  </span>
                </li>
              {/each}
            </ul>
            {#if l.treg && !u}
              <p class="svak">Venter på svar fra Raven. Leveringen står i kø og tas når skriptet på verten svarer.</p>
            {/if}
            {#if l.feil}<p class="feil" role="alert">{l.feil}.</p>{/if}
            {#if u}
              {@const r = resultat(l.til, omstart, u)}
              <div class={`utfall ${r.signal}`} role="status">
                <strong>{angret && r.signal === 'gronn' ? 'Den forrige verdien er i bruk igjen' : r.tittel}</strong>
                <p>{r.tekst}</p>
              </div>
            {/if}
          </div>
        {:else}
          <ul class="sjekkliste">
            <li class={lagret}>
              <span class="ikon" aria-hidden="true">{lagret === 'ok' ? '✓' : lagret === 'feil' ? '✕' : ''}</span>
              <span>Lagre i Bitwarden</span>
            </li>
          </ul>
          {#if fase === 'ferdig' && lagret === 'ok'}
            <div class="utfall gronn" role="status">
              <strong>Lagret</strong>
              <p>Verdien ligger i Bitwarden. Den er ikke installert hos noen drengr.</p>
            </div>
          {/if}
        {/each}
      </div>

      {#if lagre_feil}<p class="feil" role="alert">{lagre_feil}.</p>{/if}

      <div class="knapper">
        {#if fase === 'klar'}
          <button type="button" class="k15-btn k15-btn-primary" disabled={sender.opptatt || !bekreftet || !kan_skrive || !steg2_ok} onclick={kjor}>
            {handling}
          </button>
          <button type="button" class="k15-btn k15-btn-secondary" onclick={() => (steg = 2)}>Tilbake</button>
        {:else if fase === 'kjorer'}
          <span class="svak">Ikke lukk siden. Dette tar vanligvis under ett minutt.</span>
        {:else}
          <button type="button" class="k15-btn k15-btn-primary" onclick={() => onlukk(true)}>Ferdig</button>
          {#if kan_angre}
            <button type="button" class="k15-btn k15-btn-secondary" disabled={sender.opptatt} onclick={angre}>
              Angre: sett tilbake den forrige verdien
            </button>
          {/if}
        {/if}
      </div>
    </section>
  {/if}
</div>

<style>
  .veiviser {
    max-width: 760px;
  }
  .hodet {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    margin-bottom: 18px;
  }
  .hodet .lenke {
    margin-bottom: 10px;
    font-size: 14px;
  }
  .hodet .lenke:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .hodet h3 {
    margin: 0;
  }
  .formal {
    margin: 0;
    color: var(--k15-tekst);
  }

  /* Stegene */
  .steg {
    list-style: none;
    margin: 0 0 22px;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }
  .steg button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border: 1px solid var(--k15-linje);
    border-radius: 12px;
    background: var(--k15-hvit);
    font: inherit;
    color: var(--k15-noytralgraa);
    text-align: left;
    cursor: pointer;
  }
  .steg button:disabled {
    cursor: default;
  }
  .steg .nr {
    flex: none;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 1px solid currentColor;
    display: grid;
    place-items: center;
    font-family: var(--k15-font-heading);
    font-size: 13px;
  }
  .steg .navn {
    font-family: var(--k15-font-heading);
    font-size: 14px;
  }
  .steg li.na button {
    border-color: var(--k15-blaagraa-mork);
    color: var(--k15-skifer);
    background: var(--k15-flate);
  }
  .steg li.na .nr {
    background: var(--k15-blaagraa-mork);
    border-color: var(--k15-blaagraa-mork);
    color: var(--k15-hvit);
  }
  .steg li.gjort button {
    color: var(--k15-signal-gronn);
  }

  /* Steg 1 */
  .fakta {
    display: grid;
    grid-template-columns: 170px 1fr;
    gap: 0;
    margin: 0 0 20px;
    border-top: 1px solid var(--k15-linje);
  }
  .fakta dt,
  .fakta dd {
    margin: 0;
    padding: 10px 0;
    border-bottom: 1px solid var(--k15-linje);
  }
  .fakta dt {
    font-family: var(--k15-font-heading);
    font-size: 12px;
    letter-spacing: 0.5px;
    text-transform: uppercase;
    color: var(--k15-noytralgraa);
    padding-top: 13px;
  }
  .fakta dd {
    color: var(--k15-tekst);
  }
  .grunn {
    display: block;
    margin-top: 2px;
  }
  .navnene {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  code {
    font-size: 13px;
    color: var(--k15-blaagraa-mork);
  }

  /* Steg 2 */
  .skjema {
    gap: 14px;
  }
  .skjema input:not([type='radio']),
  .skjema textarea {
    width: 100%;
    max-width: 520px;
  }
  .valgene,
  .mottakere {
    border: none;
    padding: 0;
    margin: 0;
    display: grid;
    gap: 8px;
  }
  .valgene {
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
  }
  legend {
    padding: 0;
    margin-bottom: 6px;
    font-size: 14px;
    color: var(--k15-tekst);
  }
  .valgkort {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 12px 14px;
    border: 1px solid var(--k15-linje);
    border-radius: 12px;
    background: var(--k15-hvit);
    cursor: pointer;
  }
  .valgkort.valgt {
    border-color: var(--k15-blaagraa-mork);
    background: var(--k15-flate);
  }
  .valgkort input {
    margin-top: 3px;
  }
  .valgkort strong,
  .omstart strong {
    display: block;
    font-weight: 600;
    color: var(--k15-skifer);
  }
  .maskert {
    -webkit-text-security: disc;
    font-family: monospace;
  }
  .merknad {
    margin: 0;
    padding: 10px 14px;
    border-left: 3px solid var(--k15-beige);
    background: var(--k15-flate);
    border-radius: 0 10px 10px 0;
    color: var(--k15-tekst);
    font-size: 14px;
    max-width: 640px;
  }
  .kilde {
    display: block;
    margin-top: 4px;
    color: var(--k15-blaagraa-mork);
  }

  /* Steg 3 */
  .mottakere {
    margin-bottom: 14px;
    grid-template-columns: repeat(auto-fit, minmax(180px, max-content));
  }
  .omstart {
    align-items: flex-start;
    gap: 10px;
    margin-bottom: 14px;
  }
  .omstart input {
    margin-top: 4px;
  }
  .kritisk {
    border: 1px solid var(--k15-signal-rod);
    border-radius: 12px;
    padding: 12px 14px;
    margin-bottom: 14px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-width: 640px;
  }
  .kritisk strong {
    color: var(--k15-signal-rod);
  }
  .kritisk p {
    margin: 0;
    color: var(--k15-tekst);
  }
  .kritisk input {
    max-width: 240px;
  }
  .dette {
    margin: 0 0 8px;
  }
  .lopene {
    display: grid;
    gap: 14px;
    margin-bottom: 16px;
  }
  .lop h4 {
    margin: 0 0 6px;
    font-size: 15px;
  }
  .sjekkliste {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
  }
  .sjekkliste li {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--k15-noytralgraa);
  }
  .sjekkliste .ikon {
    flex: none;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 1.5px solid var(--k15-linje);
    display: grid;
    place-items: center;
    font-size: 13px;
    line-height: 1;
    box-sizing: border-box;
  }
  .sjekkliste li.ok {
    color: var(--k15-tekst);
  }
  .sjekkliste li.ok .ikon {
    background: var(--k15-signal-gronn);
    border-color: var(--k15-signal-gronn);
    color: var(--k15-hvit);
  }
  .sjekkliste li.feil {
    color: var(--k15-signal-rod);
  }
  .sjekkliste li.feil .ikon {
    background: var(--k15-signal-rod);
    border-color: var(--k15-signal-rod);
    color: var(--k15-hvit);
  }
  .sjekkliste li.gar {
    color: var(--k15-skifer);
  }
  .sjekkliste li.gar .ikon {
    border-color: var(--k15-linje);
    border-top-color: var(--k15-blaagraa-mork);
    animation: snurr 0.9s linear infinite;
  }
  .sjekkliste li.hoppet {
    opacity: 0.6;
  }
  @keyframes snurr {
    to {
      transform: rotate(360deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .sjekkliste li.gar .ikon {
      animation: none;
      border-color: var(--k15-blaagraa-mork);
    }
  }
  .skjult {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .utfall {
    margin-top: 12px;
    padding: 12px 14px;
    border-radius: 12px;
    border: 1px solid currentColor;
    max-width: 640px;
  }
  .utfall strong {
    display: block;
  }
  .utfall p {
    margin: 2px 0 0;
    color: var(--k15-tekst);
  }
  .utfall.gronn {
    color: var(--k15-signal-gronn);
  }
  .utfall.gul {
    color: var(--k15-signal-gul);
  }
  .utfall.rod {
    color: var(--k15-signal-rod);
  }

  @media (max-width: 600px) {
    .fakta {
      grid-template-columns: 1fr;
    }
    .fakta dt {
      border-bottom: none;
      padding-bottom: 0;
    }
    .fakta dd {
      padding-top: 2px;
    }
    .steg .navn {
      font-size: 12px;
    }
    .steg button {
      flex-direction: column;
      align-items: flex-start;
      gap: 6px;
    }
  }
</style>
