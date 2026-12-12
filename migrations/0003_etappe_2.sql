-- Etappe 2: personer i flere firmaer, rettigheter, roller, grupper og
-- tildelinger med sluttid (design spec Rev 2). Data fra etappe 1 overføres
-- her, og tabellene som erstattes, fjernes til slutt.

alter table firma add column fiken_kontakt_id bigint;
alter table firma add column privat boolean not null default false;
create unique index firma_fiken_unik on firma (fiken_kontakt_id) where fiken_kontakt_id is not null;

create table tilknytning (
    id                     bigserial primary key,
    person_id              bigint not null references person (id),
    firma_id               bigint not null references firma (id),
    fiken_kontaktperson_id bigint,
    opprettet              timestamptz not null default now(),
    unique (person_id, firma_id)
);
create index tilknytning_firma_idx on tilknytning (firma_id);
create unique index tilknytning_fiken_unik on tilknytning (fiken_kontaktperson_id)
    where fiken_kontaktperson_id is not null;

-- En rettighet er «<drengr>:<navn>», meldt inn av Drengen selv.
create table rettighet (
    slug   text primary key,
    drengr text not null,
    navn   text not null,
    aktiv  boolean not null default true,
    meldt  timestamptz not null default now(),
    constraint rettighet_form check (slug ~ '^[a-z0-9-]+:[a-z0-9-]+$'),
    constraint rettighet_drengr check (split_part(slug, ':', 1) = drengr)
);

create table rolle (
    id             bigserial primary key,
    slug           text not null unique,
    navn           text not null,
    krever_sluttid boolean not null default false,
    -- Roller som berører regnskapet: personen legges i Fiken.
    fiken          boolean not null default false,
    opprettet      timestamptz not null default now(),
    constraint rolle_slug_form check (slug ~ '^[a-z0-9-]+$')
);

create table rolle_rettighet (
    rolle_id  bigint not null references rolle (id) on delete cascade,
    rettighet text not null references rettighet (slug),
    primary key (rolle_id, rettighet)
);

create table gruppe (
    id   bigserial primary key,
    slug text not null unique,
    navn text not null,
    constraint gruppe_slug_form check (slug ~ '^[a-z0-9-]+$')
);

create table gruppe_firma (
    gruppe_id bigint not null references gruppe (id) on delete cascade,
    firma_id  bigint not null references firma (id),
    primary key (gruppe_id, firma_id)
);

create table gruppe_drengr (
    gruppe_id bigint not null references gruppe (id) on delete cascade,
    drengr    text not null,
    primary key (gruppe_id, drengr)
);

create table gruppe_rolle (
    gruppe_id bigint not null references gruppe (id) on delete cascade,
    rolle_id  bigint not null references rolle (id) on delete cascade,
    primary key (gruppe_id, rolle_id)
);

create table tildeling (
    id         bigserial primary key,
    person_id  bigint not null references person (id),
    firma_id   bigint not null references firma (id),
    rolle_id   bigint not null references rolle (id),
    gyldig_til timestamptz,
    gitt_av    bigint references person (id),
    gitt       timestamptz not null default now()
);
create index tildeling_person_idx on tildeling (person_id);
create index tildeling_firma_idx on tildeling (firma_id);

-- Meldingen «endret» til Nøkkel, til den er levert.
create table utgaende (
    id        bigserial primary key,
    person_id bigint not null references person (id),
    gitt_av   bigint references person (id),
    opprettet timestamptz not null default now(),
    neste     timestamptz not null default now(),
    forsok    integer not null default 0,
    sist_feil text,
    varslet   boolean not null default false,
    levert    timestamptz
);
create index utgaende_venter_idx on utgaende (neste) where levert is null;

-- Det som venter på en person: avvik fra Fiken og meldinger som ikke kom frem.
create table varsel (
    id        bigserial primary key,
    tid       timestamptz not null default now(),
    type      text not null,
    firma_id  bigint references firma (id),
    person_id bigint references person (id),
    tekst     text not null,
    lost      timestamptz,
    lost_av   bigint references person (id)
);
create index varsel_apne_idx on varsel (tid desc) where lost is null;

-- Rettighetene som gjelder nå: aktiv person, aktivt firma, aktiv rettighet og
-- tildeling uten sluttid eller med sluttid fram i tid.
create view gjeldende_rettighet as
    select t.id as tildeling_id, t.person_id, t.firma_id, t.rolle_id, rr.rettighet,
           r.drengr, t.gyldig_til
    from tildeling t
    join person p on p.id = t.person_id and p.aktiv
    join firma f on f.id = t.firma_id and f.aktiv
    join rolle_rettighet rr on rr.rolle_id = t.rolle_id
    join rettighet r on r.slug = rr.rettighet and r.aktiv
    where t.gyldig_til is null or t.gyldig_til > now();

alter table invitasjon add column kanal text not null default 'sms';
alter table invitasjon add constraint invitasjon_kanal check (kanal in ('sms', 'epost', 'begge'));

alter table hendelse add column firma_id bigint references firma (id);

-- --- Overføring fra etappe 1 -------------------------------------------------

insert into tilknytning (person_id, firma_id) select id, firma_id from person;

insert into rettighet (slug, drengr, navn) values
    ('kontakter:alt', 'kontakter', 'Forvalte hele Kontakter'),
    ('kontakter:eget-firma', 'kontakter', 'Forvalte personene i eget firma');

insert into rettighet (slug, drengr, navn)
    select 'nokkel:' || slug, 'nokkel', navn from adgangsgruppe;

insert into rolle (slug, navn, krever_sluttid, fiken) values
    ('super-admin', 'Super admin', false, false),
    ('firma-admin', 'Firma-admin', false, false),
    ('ansatt', 'Ansatt', false, true),
    ('student', 'Student', false, true),
    ('leietager', 'Leietager', false, true),
    ('leverandor', 'Leverandør', true, true),
    ('gjest', 'Gjest', true, false);

insert into rolle_rettighet (rolle_id, rettighet)
    select id, 'kontakter:alt' from rolle where slug = 'super-admin';
insert into rolle_rettighet (rolle_id, rettighet)
    select id, 'kontakter:eget-firma' from rolle where slug = 'firma-admin';

-- Hver adgangsgruppe blir en rolle med én rettighet hos Nøkkel.
insert into rolle (slug, navn)
    select 'adgang-' || slug, 'Adgang: ' || navn from adgangsgruppe;
insert into rolle_rettighet (rolle_id, rettighet)
    select r.id, 'nokkel:' || g.slug from adgangsgruppe g join rolle r on r.slug = 'adgang-' || g.slug;

-- Roller uten sluttid. admin i KODE15 AS blir super admin, ellers firma-admin.
insert into tildeling (person_id, firma_id, rolle_id)
    select p.id, p.firma_id, r.id
    from person_rolle x
    join person p on p.id = x.person_id
    join firma f on f.id = p.firma_id
    join rolle r on r.slug = case
        when x.rolle = 'admin' and f.navn = 'KODE15 AS' then 'super-admin'
        when x.rolle = 'admin' then 'firma-admin'
        when x.rolle = 'leverandør' then 'leverandor'
        else x.rolle end;

-- Adgangene med sin sluttid, også de utløpte, så historikken står.
insert into tildeling (person_id, firma_id, rolle_id, gyldig_til, gitt_av, gitt)
    select a.person_id, p.firma_id, r.id, a.gyldig_til, a.gitt_av, a.gitt
    from person_adgang a
    join person p on p.id = a.person_id
    join rolle r on r.slug = 'adgang-' || a.gruppe;

-- Gruppene: KODE15 kan gi alle roller; Leietagere kan gi gjest, ansatt og firma-admin.
insert into gruppe (slug, navn) values ('kode15', 'KODE15'), ('leietagere', 'Leietagere');
insert into gruppe_firma (gruppe_id, firma_id)
    select g.id, f.id from gruppe g, firma f where g.slug = 'kode15' and f.navn = 'KODE15 AS';
insert into gruppe_drengr (gruppe_id, drengr)
    select g.id, d from gruppe g, unnest(array['kontakter', 'nokkel']) d;
insert into gruppe_rolle (gruppe_id, rolle_id)
    select g.id, r.id from gruppe g, rolle r where g.slug = 'kode15';
insert into gruppe_rolle (gruppe_id, rolle_id)
    select g.id, r.id from gruppe g, rolle r
    where g.slug = 'leietagere' and r.slug in ('gjest', 'ansatt', 'firma-admin');

drop table person_adgang;
drop table person_rolle;
drop table adgangsgruppe;
drop index person_firma_idx;
alter table person drop column firma_id;
