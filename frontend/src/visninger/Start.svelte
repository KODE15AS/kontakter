<script lang="ts">
  import { api, melding } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { tildeling_merke } from '../lib/status'
  import { kl, siden, varighet } from '../lib/tid'
  import type { Oversikt, PasskeyRad, Varsel } from '../lib/typer'
  import Merke from '../komponenter/Merke.svelte'
  import PasskeyForklaring from '../komponenter/PasskeyForklaring.svelte'
  import PasskeyIllustrasjon from '../komponenter/PasskeyIllustrasjon.svelte'
  import Skuff from '../komponenter/Skuff.svelte'

  let oversikt = $state<Oversikt | null>(null)
  let varsler = $state<Varsel[]>([])
  let feil = $state('')
  // Flisen «Passkey»: hvor mange den innloggede har, og skuffen med forklaringen.
  let passkeys = $state<number | null>(null)
  let vis_passkey = $state(false)

  function apne_passkey(e: Event) {
    e.preventDefault()
    vis_passkey = true
  }

  function til_min_innlogging() {
    vis_passkey = false
    app.min_innlogging = true
  }

  function hilsen(): string {
    const t = Number(new Date().toLocaleString('en-GB', { timeZone: 'Europe/Oslo', hour: 'numeric', hourCycle: 'h23' }))
    if (t < 5) return 'God natt'
    if (t < 10) return 'God morgen'
    if (t < 18) return 'God dag'
    return 'God kveld'
  }

  const fornavn = $derived((app.meg?.navn ?? '').split(' ')[0])

  $effect(() => {
    void app.versjon
    Promise.all([api.hent<Oversikt>('api/oversikt'), api.hent<Varsel[]>('api/varsler')])
      .then(([o, v]) => {
        oversikt = o
        varsler = v
      })
      .catch((x) => (feil = melding(x)))
    api
      .hent<{ passkeys: PasskeyRad[] }>('api/passkey')
      .then((s) => (passkeys = s.passkeys.length))
      .catch(() => (passkeys = null))
  })
</script>

<div class="hode">
  <div>
    <span class="k15-kicker">I dag</span>
    <h2>{hilsen()}, {fornavn}</h2>
  </div>
  <div class="handlinger">
    <button type="button" class="k15-btn k15-btn-primary" onclick={() => (app.gi_adgang = {})}>Gi adgang</button>
  </div>
</div>

{#if feil}<p class="feil" role="alert">{feil}</p>{/if}

{#if oversikt}
  <div class="k15-ruter ruter">
    <a class="k15-rute" href="#/personer">
      <span class="k15-nummer">01</span>
      <span class="tall">{oversikt.personer}</span>
      <h3>Personer</h3>
      <p>Aktive personer du forvalter</p>
    </a>
    <a class="k15-rute" href="#/firmaer">
      <span class="k15-nummer">02</span>
      <span class="tall">{oversikt.firmaer}</span>
      <h3>Firmaer</h3>
      <p>Aktive firmaer</p>
    </a>
    <a class="k15-rute" href="#/varsler">
      <span class="k15-nummer">03</span>
      <span class="tall">{oversikt.varsler}</span>
      <h3>Varsler</h3>
      <p>{oversikt.varsler === 0 ? 'Ingenting venter' : 'Venter på deg'}</p>
    </a>
    <a class="k15-rute" href="#/logg">
      <span class="k15-nummer">04</span>
      <span class="tall">{oversikt.utloper_i_dag.length}</span>
      <h3>Utløper i dag</h3>
      <p>Roller som slutter før midnatt</p>
    </a>
    <div class="passkey-flis">
      <a class="k15-rute flis" href="#/" aria-haspopup="dialog" onclick={apne_passkey}>
        <span class="tekst">
          <span class="k15-nummer">05</span>
          <span class="tall">{passkeys ?? '–'}</span>
          <h3>Passkey</h3>
          <p>
            {passkeys === 0
              ? 'Du har ingen ennå. Se hvordan du logger inn uten kode på SMS'
              : 'Slik logger du inn uten kode på SMS'}
          </p>
        </span>
        <span class="mini" aria-hidden="true"><PasskeyIllustrasjon /></span>
      </a>
      <!-- Vises når pekeren står over flisen. Det samme står i skuffen. -->
      <div class="mer k15-card" aria-hidden="true">
        <PasskeyForklaring />
        <p class="svak hint">Trykk på flisen for hele forklaringen.</p>
      </div>
    </div>
  </div>

  <div class="to-kol">
    <section class="k15-card">
      <h3>Utløper i dag</h3>
      {#if oversikt.utloper_i_dag.length === 0}
        <p class="svak">Ingen roller utløper i dag.</p>
      {:else}
        <ul class="liste">
          {#each oversikt.utloper_i_dag as t (t.id)}
            <li>
              <a class="linje" href={`#/personer/${t.person_id}`}>
                <span class="kl">{kl(t.gyldig_til!)}</span>
                <span class="hvem"><strong>{t.person_navn}</strong> <span class="svak">{t.rolle_navn} i {t.firma_navn}</span></span>
                <Merke merke={tildeling_merke(t.gyldig_til)} />
              </a>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section class="k15-card">
      <h3>Varsler</h3>
      {#if varsler.length === 0}
        <p class="svak">Ingen åpne varsler.</p>
      {:else}
        <ul class="liste">
          {#each varsler.slice(0, 4) as v (v.id)}
            <li>
              <a class="linje" href="#/varsler">
                <Merke merke={{ signal: 'rod', tekst: 'Varsel' }} />
                <span class="hvem">{v.tekst}</span>
                <span class="svak">{siden(v.tid)}</span>
              </a>
            </li>
          {/each}
        </ul>
        {#if varsler.length > 4}<a href="#/varsler">Alle {varsler.length} varsler</a>{/if}
      {/if}
    </section>
  </div>
{:else if !feil}
  <p>Laster …</p>
{/if}

{#if vis_passkey}
  <Skuff tittel="Slik virker passkey" kicker="Innlogging" onlukk={() => (vis_passkey = false)}>
    <section class="blokk">
      <PasskeyForklaring />
    </section>
    <section class="blokk">
      <h3>Kom i gang</h3>
      <p>
        Trykk på navnet ditt øverst og velg «Legg til passkey på denne enheten». Legg til én på hver enhet du
        bruker. Etter det står «Logg inn med passkey» først på innloggingssiden.
      </p>
      <button type="button" class="k15-btn k15-btn-primary liten" onclick={til_min_innlogging}>
        Åpne Min innlogging
      </button>
    </section>
    <section class="blokk">
      <h3>Når brukes den</h3>
      <ul class="punkter">
        <li><strong>Innlogging:</strong> i stedet for kode på SMS. Koden virker fortsatt, for eksempel på en ny enhet.</li>
        <li>
          <strong>Bekreftelse:</strong> før roller og rettigheter endres, og før en ny passkey legges til. For deg
          gjelder en bekreftelse i {varighet(app.meg?.bekreft_minutter ?? 15)}.
        </li>
      </ul>
    </section>
    <section class="blokk">
      <h3>Mistet enhet</h3>
      <p>
        Velg «Logg ut alle enheter» under Min innlogging. Super admin fjerner passkeyen på personkortet. En passkey
        kan ikke brukes uten fingeren, ansiktet eller PIN-koden din.
      </p>
    </section>
    <section class="blokk">
      <h3>Teknisk</h3>
      <p class="svak">
        Passkey er standarden WebAuthn. Passkeyene er bundet til kode15.app, så de virker bare her og kan ikke lures
        ut av en falsk side. Tjeneren bruker biblioteket webauthn-rs, og databasen har bare offentlige nøkler.
      </p>
    </section>
  </Skuff>
{/if}

<style>
  .ruter {
    margin-bottom: 20px;
  }
  .ruter h3 {
    font-size: 16px;
  }
  /* Flisen «Passkey» går over hele raden, med illustrasjonen til høyre. */
  .passkey-flis {
    grid-column: 1 / -1;
    position: relative;
  }
  .flis {
    display: flex;
    align-items: center;
    gap: 24px;
  }
  .flis .tekst {
    flex: 1;
    min-width: 0;
  }
  .flis .mini {
    flex: none;
    width: 290px;
  }
  .mer {
    position: absolute;
    left: 0;
    right: 0;
    top: calc(100% + 6px);
    z-index: 20;
    box-shadow: 0 14px 36px color-mix(in srgb, var(--k15-skifer) 16%, transparent);
    visibility: hidden;
    opacity: 0;
    transform: translateY(-6px);
    transition:
      opacity 0.2s,
      transform 0.2s,
      visibility 0.2s;
    /* Boksen skal ikke holde seg åpen eller dekke det under når pekeren går videre. */
    pointer-events: none;
  }
  .flis:focus-visible + .mer {
    visibility: visible;
    opacity: 1;
    transform: none;
  }
  @media (hover: hover) {
    /* Litt ventetid, så boksen ikke blaffer opp når pekeren bare passerer. */
    .passkey-flis:hover .mer {
      visibility: visible;
      opacity: 1;
      transform: none;
      transition-delay: 0.3s;
    }
    /* Tallet har fyllfargen til ruten ved hover, og må bli hvitt som resten. */
    .ruter :global(.k15-rute:hover .tall) {
      color: var(--k15-hvit);
    }
  }
  .ruter :global(.tall) {
    transition: color 0.25s;
  }
  .hint {
    margin: 12px 0 0;
  }
  .punkter {
    margin: 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .blokk p {
    margin: 0 0 10px;
  }
  .blokk p:last-child {
    margin-bottom: 0;
  }
  .to-kol {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
  .to-kol h3 {
    margin: 0 0 10px;
  }
  .linje {
    display: flex;
    align-items: center;
    gap: 12px;
    text-decoration: none;
    color: var(--k15-tekst);
  }
  .linje:hover .hvem {
    text-decoration: underline;
  }
  .hvem {
    flex: 1;
  }
  .kl {
    font-family: var(--k15-font-heading);
    color: var(--k15-blaagraa-mork);
    min-width: 46px;
  }
  @media (max-width: 800px) {
    .to-kol {
      grid-template-columns: 1fr;
    }
    .flis .mini {
      display: none;
    }
  }
</style>
