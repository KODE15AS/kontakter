<script lang="ts">
  import { api, melding } from '../lib/api'
  import { app } from '../lib/app.svelte'
  import { treff } from '../lib/sok'
  import { vis_tid } from '../lib/tid'
  import type { Hendelse } from '../lib/typer'

  let hendelser = $state<Hendelse[]>([])
  let lastet = $state(false)
  let feil = $state('')
  let sok = $state('')

  const TEKST: Record<string, string> = {
    'person.opprettet': 'Person lagt til',
    'person.endret': 'Person endret',
    'person.aktivert': 'Person aktivert',
    'person.deaktivert': 'Person deaktivert',
    'person.bekreftelse_endret': 'Tid mellom bekreftelser endret',
    'firma.opprettet': 'Firma laget',
    'firma.endret': 'Firma endret',
    'tilknytning.ny': 'Lagt til i firma',
    'tilknytning.fjernet': 'Fjernet fra firma',
    'tildeling.gitt': 'Rolle gitt',
    'tildeling.endret': 'Sluttid endret',
    'tildeling.avsluttet': 'Rolle avsluttet',
    'tildeling.angret': 'Rolle angret',
    'rolle.opprettet': 'Rolle laget',
    'rolle.endret': 'Rolle endret',
    'gruppe.opprettet': 'Gruppe laget',
    'gruppe.endret': 'Gruppe endret',
    'varsel.lost': 'Varsel løst',
    'fiken.synk': 'Synk med Fiken',
    'fiken.kontakt_laget': 'Lagt inn i Fiken',
    'fiken.kontaktperson_laget': 'Kontaktperson lagt inn i Fiken',
    'person.fra_fiken': 'Person hentet fra Fiken',
    'invitasjon.sendt': 'Nøkkelinvitasjon sendt',
    'invitasjon.feilet': 'Nøkkelinvitasjon feilet',
    'admin.opprettet': 'Super admin lagt inn fra kommandolinjen',
    innlogging: 'Logget inn',
    'rettigheter.meldt': 'Rettigheter meldt inn',
    'rettighet.opprettet': 'Rettighet laget',
    'rettighet.endret': 'Rettighet endret',
    'rettighet.slettet': 'Rettighet slettet',
    'passkey.lagt_til': 'Passkey lagt til',
    'passkey.fjernet': 'Passkey fjernet',
    'oidc.innlogging': 'Logget inn i en tjeneste',
    'klient.lagret': 'Tjeneste registrert for innlogging',
    'klient.av': 'Tjeneste slått av for innlogging',
  }

  function tekst(hva: string): string {
    return TEKST[hva] ?? hva
  }

  function lenke(gjelder: string | null): string | null {
    const m = gjelder?.match(/^(person|firma):(\d+)$/)
    if (!m) return null
    return m[1] === 'person' ? `#/personer/${m[2]}` : `#/firmaer/${m[2]}`
  }

  function felter(d: unknown): string {
    const f = (d as { felter?: unknown } | null)?.felter
    return Array.isArray(f) ? f.join(', ') : ''
  }

  function hvem(h: Hendelse): string {
    if (h.utfort_av_navn) return h.utfort_av_navn
    if (h.utfort_av) return `person ${h.utfort_av}`
    return h.agent ? `agenten i ${h.agent}` : 'systemet'
  }

  const vist = $derived(hendelser.filter((h) => treff(sok, [tekst(h.hva), h.hva, hvem(h), h.gjelder])))

  $effect(() => {
    void app.versjon
    api
      .hent<Hendelse[]>('api/logg')
      .then((h) => {
        hendelser = h
        lastet = true
      })
      .catch((x) => (feil = melding(x)))
  })
</script>

<div class="hode">
  <h2>Logg</h2>
  <span class="svak">De siste 500 hendelsene. Loggen har bare ID-er, aldri navn, mobil eller e-post på den det gjelder.</span>
</div>

<div class="filterlinje">
  <input type="search" placeholder="Søk i loggen" aria-label="Søk i loggen" bind:value={sok} />
</div>

{#if feil}<p class="feil" role="alert">{feil}</p>{/if}

<div class="k15-card kort-tabell">
  <table class="tabell">
    <thead>
      <tr><th>Tid</th><th>Utført av</th><th>Hva</th><th>Gjelder</th></tr>
    </thead>
    <tbody>
      {#each vist as h (h.id)}
        <tr>
          <td class="tid">{vis_tid(h.tid)}</td>
          <td>{hvem(h)}</td>
          <td>
            {tekst(h.hva)}
            {#if felter(h.detaljer)}<span class="svak">({felter(h.detaljer)})</span>{/if}
          </td>
          <td>
            {#if lenke(h.gjelder)}<a href={lenke(h.gjelder)}>{h.gjelder}</a>{:else}{h.gjelder ?? ''}{/if}
          </td>
        </tr>
      {:else}
        <tr><td colspan="4" class="tom">{lastet ? 'Ingen hendelser.' : 'Laster …'}</td></tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .tid {
    white-space: nowrap;
  }
  a {
    color: var(--k15-blaagraa-mork);
  }
</style>
