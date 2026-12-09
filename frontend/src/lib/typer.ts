export type Firma = {
  id: number
  navn: string
  orgnr: string | null
  aktiv: boolean
  antall_personer?: number
  personer?: PersonRad[]
}

export type PersonRad = {
  id: number
  navn: string
  mobil: string | null
  epost: string | null
  aktiv: boolean
  roller: string[]
}

export type Person = PersonRad & {
  firma_id: number
  firma: Firma
  mobil_bekreftet: boolean
  epost_bekreftet: boolean
  endret: string
  adgang_utloper_i_dag?: string | null
  adgang?: {
    id: number
    gruppe: string
    gruppe_navn: string
    gyldig_til: string | null
    lopende: boolean
  }[]
  invitasjoner?: { id: number; tid: string; status: string; melding: string | null }[]
}

export type Invitasjonssvar = { id: number; tid: string; status: string; melding: string | null }

export type Gruppe = { slug: string; navn: string }

export type Hendelse = {
  id: number
  tid: string
  hva: string
  gjelder: string | null
  detaljer: unknown
  utfort_av: number | null
  utfort_av_navn: string | null
}

export const ROLLER = ['admin', 'ansatt', 'student', 'leietager', 'leverandør', 'gjest']
