<script lang="ts">
  // Femte fane i tilgangsstyringen: hemmelighetene drengene bruker. To
  // innganger (det en agent har bestilt, og det som er i bruk) og én
  // veiviser i tre steg. Alt hentes fra og lagres i Bitvordr.
  import { onMount } from 'svelte'
  import { app } from '../../lib/app.svelte'
  import {
    alder,
    bestilte,
    bitvordr,
    BITVORDR,
    bv_melding,
    BvFeil,
    i_bruk,
    innlogging_adresse,
    par_tekst,
    per_drengr,
    sok,
    status,
    vis_drengr,
    type BvMeg,
    type Modus,
    type Oversikt,
    type Sak,
  } from '../../lib/bitvordr'
  import Merke from '../../komponenter/Merke.svelte'
  import Veiviser from './Veiviser.svelte'

  let meg = $state<BvMeg | null>(null)
  let modus = $state<Modus | null>(null)
  let oversikt = $state<Oversikt | null>(null)
  let feil = $state('')
  /** Bitvordr slapp ikke kallet til: siden vises fra en annen adresse, eller Bitvordr er nede. */
  let utenfor = $state(false)
  let sak = $state<Sak | null>(null)
  let sokt = $state('')

  const venter = $derived(oversikt ? bestilte(oversikt) : [])
  const alle = $derived(oversikt ? i_bruk(oversikt) : [])
  const grupper = $derived(per_drengr(sok(alle, sokt)))
  const kan_skrive = $derived(meg?.kan_skrive ?? false)
  // Uten innsyn sier ikke Bitvordr hva som venter, eller hvor verdiene kommer fra.
  const innsyn = $derived(oversikt?.innsyn !== false)
  const sms = $derived(app.meg?.metode === 'sms')
  // Hvorfor veiviseren er låst. Står ved knappene.
  const grunn = $derived(
    !meg?.innlogget
      ? 'Koble til Bitvordr først'
      : !meg.har_rettighet
        ? 'Du mangler rettigheten bitvordr:skriv'
        : !meg.passkey
          ? 'Hemmeligheter krever innlogging med passkey'
          : '',
  )

  async function last() {
    try {
      const [m, mo, o] = await Promise.all([
        bitvordr.hent<BvMeg>('api/meg'),
        bitvordr.hent<Modus>('api/modus'),
        bitvordr.hent<Oversikt>('api/oversikt'),
      ])
      meg = m
      modus = mo
      oversikt = o
      feil = ''
      utenfor = false
    } catch (x) {
      utenfor = x instanceof BvFeil && x.status === 0
      feil = bv_melding(x)
    }
  }

  async function hent_meg() {
    if (sak) return
    try {
      const ny = await bitvordr.hent<BvMeg>('api/meg')
      const endret = ny.innlogget !== meg?.innlogget || ny.har_rettighet !== meg?.har_rettighet
      meg = ny
      // Innsynet følger innloggingen, så oversikten hentes på nytt.
      if (endret) await last()
    } catch {
      // Neste kall sier fra.
    }
  }

  function lukk(endret: boolean) {
    sak = null
    if (endret) last()
    window.scrollTo({ top: 0 })
  }

  function apne(s: Sak) {
    sak = s
    window.scrollTo({ top: 0 })
  }

  onMount(() => {
    last()
    // Innloggingen i Bitvordr varer en time, og kan ha endret seg i en annen fane.
    window.addEventListener('focus', hent_meg)
    return () => window.removeEventListener('focus', hent_meg)
  })
</script>

{#if sak && modus}
  {#key `${sak.consumer}/${sak.service}/${sak.lesbar_type}`}
    <Veiviser {sak} {modus} {kan_skrive} {grunn} {innsyn} onlukk={lukk} />
  {/key}
{:else}
  <div class="topp">
    <div>
      <h3>Hemmeligheter</h3>
      <p class="svak">
        Passord, tokens og nøkler som drengene bruker mot tjenester utenfor plattformen. Verdien legges inn her, lagres
        i Bitwarden og installeres hos drengen. Den vises aldri igjen, verken her eller i Bitvordr.
      </p>
    </div>
    <a class="k15-btn k15-btn-secondary liten" href={BITVORDR} target="_blank" rel="noopener">Oversikt per drengr</a>
  </div>

  {#if utenfor}
    <div class="kobling gul" role="alert">
      <div>
        <strong>Bitvordr svarer ikke herfra</strong>
        <p>Veiviseren virker bare når Kontakter åpnes på kontakter.kode15.app, og Bitvordr er oppe.</p>
      </div>
      <button type="button" class="k15-btn k15-btn-secondary liten" onclick={last}>Prøv igjen</button>
    </div>
  {:else if feil}
    <p class="feil" role="alert">{feil}.</p>
  {:else if !oversikt || !meg || !modus}
    <p class="svak">Henter fra Bitvordr …</p>
  {:else}
    {#if !modus.koblet}
      <div class="kobling gul" role="alert">
        <div>
          <strong>Bitvordr når ikke Bitwarden akkurat nå</strong>
          <p>Ingenting kan lagres før forbindelsen er tilbake. Bitvordr prøver på nytt av seg selv.</p>
        </div>
      </div>
    {:else if !meg.innlogget}
      <div class="kobling">
        <div>
          <strong>Koble til Bitvordr for å legge inn eller bytte</strong>
          <p>
            Bitvordr har sin egen innlogging gjennom Kontakter.
            {#if sms}
              Hemmeligheter krever passkey, og du er logget inn med kode på SMS. Logg ut, og logg inn igjen med passkey
              først.
            {:else}
              Du er alt logget inn her, så det går av seg selv.
            {/if}
          </p>
        </div>
        <a class="k15-btn k15-btn-primary liten" href={innlogging_adresse(window.location.href)}>Koble til</a>
      </div>
    {:else if !meg.har_rettighet}
      <div class="kobling gul">
        <div>
          <strong>Du mangler rettigheten bitvordr:skriv</strong>
          <p>
            Du kan se alt, men ikke legge inn eller bytte. Rettigheten ligger i en rolle. Se hvilke under
            <a href="#/tilgang/roller">Roller</a>.
          </p>
        </div>
      </div>
    {:else if !meg.passkey}
      <div class="kobling gul">
        <div>
          <strong>Hemmeligheter krever passkey</strong>
          <p>
            Bitvordr kjenner deg bare fra en innlogging med kode på SMS.
            {sms ? 'Logg ut, logg inn igjen med passkey, og koble til på nytt.' : 'Koble til på nytt, så brukes passkeyen du er logget inn med nå.'}
          </p>
        </div>
        <a class="k15-btn k15-btn-secondary liten" href={innlogging_adresse(window.location.href)}>Koble til på nytt</a>
      </div>
    {:else}
      <p class="koblet"><Merke merke={{ signal: 'gronn', tekst: `Koblet til Bitvordr som ${meg.navn || 'deg'}, med passkey` }} /></p>
    {/if}

    <ol class="tresteg" aria-label="Veiviseren har tre steg">
      <li>
        <span class="k15-nummer">01</span>
        <strong>Hva og hvorfor</strong>
        <span>Du ser hva hemmeligheten brukes til, og hvor verdien kommer fra.</span>
      </li>
      <li>
        <span class="k15-nummer">02</span>
        <strong>Verdien</strong>
        <span>Du limer den inn, eller lar Bitvordr lage den. Navnene er bestemt på forhånd.</span>
      </li>
      <li>
        <span class="k15-nummer">03</span>
        <strong>Ta i bruk</strong>
        <span>Den lagres og installeres, og drengen startes på nytt. Blir den ikke frisk, settes den forrige tilbake.</span>
      </li>
    </ol>

    <section class="inngang" aria-labelledby="hem-venter">
      <div class="inngang-hode">
        <span class="k15-kicker">Inngang 1 · bestilt av en agent</span>
        <h4 id="hem-venter">Venter på deg {#if venter.length > 0}<span class="teller">{venter.length}</span>{/if}</h4>
        <p class="svak">
          Agenten som bygger en integrasjon, bestiller hemmeligheten og beskriver hva den er til og hvor verdien finnes.
          Du legger bare inn verdien.
        </p>
      </div>
      {#if !innsyn}
        <p class="tom">Koble til Bitvordr for å se hva som venter.</p>
      {:else if venter.length === 0}
        <p class="tom">Ingenting venter. Når en agent trenger en hemmelighet, dukker den opp her.</p>
      {:else}
        <ul class="rader">
          {#each venter as s (`${s.consumer}/${s.service}/${s.lesbar_type}`)}
            <li class="rad">
              <div class="hva">
                <strong>{vis_drengr(s.consumer)}: {s.service}</strong>
                <span>{s.beskrivelse?.formal}</span>
              </div>
              <div class="om svak">
                {s.hva === 'bytt' ? 'Bytte bedt om' : 'Bestilt'} av {s.beskrivelse?.av || 'ukjent'}{s.beskrivelse?.dato ? `, ${s.beskrivelse.dato}` : ''}
                {#if s.beskrivelse?.bytt_grunn}<span>{s.beskrivelse.bytt_grunn}</span>{/if}
              </div>
              <Merke merke={s.hva === 'bytt' ? { signal: 'gul', tekst: 'Skal byttes' } : { signal: 'gul', tekst: 'Mangler verdi' }} />
              <button type="button" class="k15-btn k15-btn-primary liten" onclick={() => apne(s)}>
                {s.hva === 'bytt' ? 'Bytt' : 'Legg inn'}
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section class="inngang" aria-labelledby="hem-ibruk">
      <div class="inngang-hode">
        <span class="k15-kicker">Inngang 2 · du velger selv</span>
        <h4 id="hem-ibruk">I bruk <span class="antall">{alle.length}</span></h4>
        <p class="svak">
          Bytt en hemmelighet som er i bruk, for eksempel når den er utløpt eller kan ha kommet på avveie. Den gamle
          verdien blir liggende i reserve.
        </p>
      </div>
      <div class="filterlinje">
        <input type="search" bind:value={sokt} placeholder="Søk på drengr, tjeneste eller hva den brukes til" aria-label="Søk i hemmelighetene" />
      </div>
      {#each grupper as g (g.drengr)}
        <h5>{vis_drengr(g.drengr)}</h5>
        <ul class="rader">
          {#each g.saker as s (`${s.service}/${s.lesbar_type}`)}
            <li class="rad">
              <div class="hva">
                <strong>{s.service}</strong>
                {#if s.beskrivelse}
                  <span>{s.beskrivelse.formal}</span>
                {:else}
                  <span class="svak">{par_tekst(s.lesbar_type).navn}. Ikke beskrevet ennå.</span>
                {/if}
              </div>
              <div class="om svak">
                {#if s.par?.hemmelig}Lagt inn {alder(s.par.hemmelig.opprettet)}{/if}
                {#if g.drengr === 'shared' && s.par}<span>{s.par.leveringer.map((l) => l.til).join(', ') || 'ingen drengr ennå'}</span>{/if}
              </div>
              {#if s.par}<Merke merke={status(s.par)} />{/if}
              <button type="button" class="k15-btn k15-btn-secondary liten" onclick={() => apne(s)}>Bytt</button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="tom">{sokt ? 'Ingen treff.' : 'Ingen hemmeligheter ennå.'}</p>
      {/each}
    </section>

    <p class="svak fot">
      Lagring krever rettigheten <code>bitvordr:skriv</code> (gis gjennom en rolle under
      <a href="#/tilgang/roller">Roller</a>) og innlogging med passkey. Ingen finner på navn selv: agenten bestiller
      hemmeligheten med <code>bitvordr/scripts/bestill.py</code>, og da står den under «Venter på deg».
      {#if oversikt.register_feil?.length}
        {oversikt.register_feil.length} {oversikt.register_feil.length === 1 ? 'fil' : 'filer'} i registeret kunne ikke leses.
      {/if}
    </p>
  {/if}
{/if}

<style>
  .topp {
    display: flex;
    gap: 16px;
    align-items: flex-start;
    justify-content: space-between;
    margin-bottom: 14px;
  }
  .topp h3 {
    margin: 0 0 6px;
  }
  .topp p {
    margin: 0;
    max-width: 720px;
  }
  .kobling {
    display: flex;
    gap: 16px;
    align-items: center;
    justify-content: space-between;
    padding: 12px 16px;
    margin-bottom: 16px;
    border: 1px solid var(--k15-blaagraa-mork);
    border-radius: 12px;
    background: var(--k15-flate);
  }
  .kobling.gul {
    border-color: var(--k15-signal-gul);
  }
  .kobling strong {
    color: var(--k15-skifer);
  }
  .kobling p {
    margin: 2px 0 0;
    font-size: 14px;
    color: var(--k15-tekst);
  }
  .kobling .k15-btn {
    margin: 0;
    flex: none;
  }
  .koblet {
    margin: 0 0 16px;
  }

  .tresteg {
    list-style: none;
    margin: 0 0 26px;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 10px;
  }
  .tresteg li {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 12px 14px;
    border-radius: 12px;
    background: var(--k15-flate);
    font-size: 14px;
    color: var(--k15-tekst);
  }
  .tresteg strong {
    font-family: var(--k15-font-heading);
    font-weight: 500;
    color: var(--k15-skifer);
  }
  .tresteg .k15-nummer {
    font-family: var(--k15-font-heading);
    font-size: 12px;
    letter-spacing: 1px;
    color: var(--k15-beige);
  }

  .inngang {
    margin-bottom: 28px;
  }
  .inngang-hode {
    margin-bottom: 10px;
  }
  .inngang h4 {
    margin: 2px 0 4px;
    font-size: 20px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .inngang-hode p {
    margin: 0;
    max-width: 720px;
  }
  .antall {
    font-family: var(--k15-font-body);
    font-size: 13px;
    color: var(--k15-noytralgraa);
  }
  h5 {
    margin: 16px 0 2px;
    font-family: var(--k15-font-heading);
    font-size: 12px;
    font-weight: 500;
    letter-spacing: 0.5px;
    text-transform: uppercase;
    color: var(--k15-noytralgraa);
  }
  .rader {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .rad {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 190px 170px 92px;
    gap: 12px;
    align-items: center;
    padding: 10px 0;
    border-bottom: 1px solid var(--k15-linje);
  }
  .rad .hva {
    display: flex;
    flex-direction: column;
    min-width: 0;
    color: var(--k15-tekst);
  }
  .rad .hva strong {
    color: var(--k15-skifer);
  }
  .rad .om {
    display: flex;
    flex-direction: column;
  }
  .rad .k15-btn {
    margin: 0;
    justify-self: end;
  }
  .rad :global(.merke) {
    justify-self: start;
  }
  .tom {
    text-align: left;
    padding: 14px 0;
    margin: 0;
  }
  .fot {
    margin: 0;
    max-width: 760px;
  }
  code {
    font-size: 13px;
    color: var(--k15-blaagraa-mork);
  }

  @media (max-width: 860px) {
    .tresteg {
      grid-template-columns: 1fr;
    }
    .rad {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    .rad .hva {
      grid-column: 1 / -1;
    }
    .rad .om {
      grid-column: 1 / -1;
    }
    .topp,
    .kobling {
      flex-direction: column;
      align-items: flex-start;
    }
  }
</style>
