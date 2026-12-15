// Formene fra API-et (se src/*.rs).

export type Meg = {
  innlogget: true
  id: number
  navn: string
  /** Super admin eller firma-admin: når flaten. Andre er bare innlogget. */
  admin: boolean
  metode: 'sms' | 'passkey'
  passkey_mulig: boolean
  super_admin: boolean
  firmaer: { id: number; navn: string }[]
  nokkel_koblet: boolean
  fiken_koblet: boolean
}

export type PasskeyRad = {
  id: number
  navn: string
  opprettet: string
  sist_brukt: string | null
}

export type FirmaRad = {
  id: number
  navn: string
  orgnr: string | null
  aktiv: boolean
  privat: boolean
  fiken_kontakt_id: number | null
  antall_personer: number
  grupper: string[]
}

export type RolleValg = { id: number; slug: string; navn: string; krever_sluttid: boolean }

export type Firma = Omit<FirmaRad, 'antall_personer' | 'grupper'> & {
  opprettet: string
  endret: string
  grupper: { id: number; navn: string }[]
  personer: {
    id: number
    navn: string
    mobil: string | null
    epost: string | null
    aktiv: boolean
    fiken_kontaktperson_id: number | null
    roller: string[]
  }[]
  roller_kan_gis: RolleValg[]
}

export type PersonFirma = {
  id: number
  navn: string
  privat: boolean
  fiken_kontaktperson_id: number | null
  fiken_kontakt_id: number | null
}

export type PersonRad = {
  id: number
  navn: string
  mobil: string | null
  epost: string | null
  mobil_bekreftet: boolean
  epost_bekreftet: boolean
  aktiv: boolean
  firmaer: PersonFirma[]
  roller: string[]
  rolle_ider: number[]
  utloper_i_dag: string | null
  opprettet: string
  endret: string
}

export type Tildeling = {
  id: number
  person_id: number
  firma_id: number
  firma_navn: string
  rolle_id: number
  rolle_slug: string
  rolle_navn: string
  krever_sluttid: boolean
  gyldig_til: string | null
  gitt: string
  gitt_av: number | null
  lopende: boolean
}

export type Invitasjon = {
  id: number
  tid: string
  status: string
  melding: string | null
  kanal: Kanal
  sendt_av: number | null
}

export type Kanal = 'sms' | 'epost' | 'begge'

export type Person = PersonRad & {
  tildelinger: Tildeling[]
  invitasjoner: Invitasjon[]
  kan_endre: boolean
}

export type Gitt = {
  tildeling: Tildeling
  ny: boolean
  forrige_gyldig_til: string | null
}

/** 409 når mobilen eller e-posten alt finnes i et annet firma. */
export type Finnes = { id: number; navn: string; firmaer: string[] }

export type Oversikt = {
  utloper_i_dag: (Tildeling & { person_navn: string })[]
  personer: number
  firmaer: number
  varsler: number
}

export type Rettighet = {
  slug: string
  drengr: string
  navn: string
  aktiv: boolean
  endret: string
  /** Personen som sist laget eller endret den i flaten. */
  endret_av_navn: string | null
  /** Drengr'en agenten som registrerte den fra kommandolinjen, arbeider i. */
  endret_agent: string | null
  antall_roller: number
}

/** En tjeneste (Drengr) som logger inn gjennom Kontakter. */
export type Tjeneste = {
  id: string
  navn: string
  adresser: string[]
  aktiv: boolean
  offentlig: boolean
  opprettet: string
  endret: string
  endret_agent: string | null
}

export type Rolle = {
  id: number
  slug: string
  navn: string
  krever_sluttid: boolean
  fiken: boolean
  fast: boolean
  rettigheter: string[]
  grupper: string[]
  antall_lopende: number
}

export type Gruppe = {
  id: number
  slug: string
  navn: string
  firmaer: { id: number; navn: string }[]
  drengr: string[]
  roller: { id: number; navn: string }[]
}

export type Grupper = { grupper: Gruppe[]; drengr: string[] }

export type Varsel = {
  id: number
  tid: string
  type: string
  tekst: string
  firma_id: number | null
  firma_navn: string | null
  person_id: number | null
  person_navn: string | null
}

export type Hendelse = {
  id: number
  tid: string
  hva: string
  gjelder: string | null
  firma_id: number | null
  detaljer: unknown
  utfort_av: number | null
  utfort_av_navn: string | null
  /** Drengr'en agenten arbeider i, når hendelsen kom fra kommandolinjen. */
  agent: string | null
}

export type Synkresultat = {
  kontakter: number
  firmaer_laget: number
  personer_laget: number
  koblet: number
  lagt_i_fiken: number
  varsler: number
}
