-- Hele skjemaet for Kontakter (spesifikasjonen §4).

create table firma (
    id        bigserial primary key,
    navn      text not null,
    orgnr     text,
    aktiv     boolean not null default true,
    opprettet timestamptz not null default now(),
    endret    timestamptz not null default now()
);
create unique index firma_orgnr_unik on firma (orgnr) where orgnr is not null;

create table person (
    id              bigserial primary key,
    navn            text not null,
    firma_id        bigint not null references firma (id),
    mobil           text unique,
    epost           text unique,
    mobil_bekreftet boolean not null default false,
    epost_bekreftet boolean not null default false,
    aktiv           boolean not null default true,
    opprettet       timestamptz not null default now(),
    endret          timestamptz not null default now(),
    constraint person_mobil_eller_epost check (mobil is not null or epost is not null)
);
create index person_firma_idx on person (firma_id);

create table person_rolle (
    person_id bigint not null references person (id),
    rolle     text not null,
    primary key (person_id, rolle),
    constraint person_rolle_kjent check (rolle in ('admin', 'ansatt', 'student', 'leietager', 'leverandør', 'gjest'))
);

create table adgangsgruppe (
    slug text primary key,
    navn text not null,
    constraint adgangsgruppe_slug_form check (slug ~ '^[a-z0-9-]+$')
);

create table person_adgang (
    id         bigserial primary key,
    person_id  bigint not null references person (id),
    gruppe     text not null references adgangsgruppe (slug),
    gyldig_til timestamptz,
    gitt_av    bigint references person (id),
    gitt       timestamptz not null default now()
);
create index person_adgang_person_idx on person_adgang (person_id);

create table invitasjon (
    id        bigserial primary key,
    person_id bigint not null references person (id),
    sendt_av  bigint references person (id),
    tid       timestamptz not null default now(),
    status    text not null,
    melding   text,
    constraint invitasjon_status check (status in ('sendt', 'feilet'))
);
create index invitasjon_person_idx on invitasjon (person_id);

-- Bare ID-er, feltnavn, roller og slugger. Aldri navn, mobil eller e-post.
create table hendelse (
    id        bigserial primary key,
    tid       timestamptz not null default now(),
    utfort_av bigint references person (id),
    hva       text not null,
    gjelder   text,
    detaljer  jsonb
);
create index hendelse_tid_idx on hendelse (tid desc);

create table engangskode (
    hash      text primary key,
    person_id bigint not null references person (id),
    utloper   timestamptz not null,
    forsok    integer not null default 0
);

create table sesjon (
    hash      text primary key,
    person_id bigint not null references person (id),
    utloper   timestamptz not null
);
