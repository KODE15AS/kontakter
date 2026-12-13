-- Kontakter er identitetstilbyderen (IdP) og fasiten for tilgang. Tjenestene
-- spør Kontakter; Kontakter skyver ingenting ut. Passkey og ny bekreftelse
-- for de farligste handlingene.

-- Køen med «endret» til Nøkkel fjernes.
drop table utgaende;
update varsel set lost = now() where type = 'nokkel-endret' and lost is null;

-- Rettighetskatalogen forvaltes i Kontakter, ikke av Drengene.
alter table rettighet rename column meldt to endret;

-- Hvordan sesjonen ble logget inn, og når den sist ble bekreftet.
alter table sesjon
    add column metode    text not null default 'sms',
    add column bekreftet timestamptz not null default now(),
    add constraint sesjon_metode check (metode in ('sms', 'passkey'));

create table passkey (
    id            bigserial primary key,
    person_id     bigint not null references person (id),
    navn          text not null,
    credential_id text not null unique,
    nokkel        jsonb not null,
    opprettet     timestamptz not null default now(),
    sist_brukt    timestamptz
);
create index passkey_person_idx on passkey (person_id);

-- Tilstanden mellom start og fullfør. Brukes én gang.
create table passkey_utfordring (
    hash      text primary key,
    formal    text not null check (formal in ('ny', 'inn', 'bekreft')),
    person_id bigint references person (id),
    tilstand  jsonb not null,
    utloper   timestamptz not null
);

-- Tjenestene som logger inn brukerne sine gjennom Kontakter (OIDC-klienter).
create table klient (
    id               text primary key,
    navn             text not null,
    adresser         text[] not null,
    hemmelighet_hash text not null,
    aktiv            boolean not null default true,
    opprettet        timestamptz not null default now(),
    constraint klient_id_form check (id ~ '^[a-z0-9-]+$')
);

-- Nøkkelen som signerer ID-tokenene (ES256). Den offentlige delen står i JWKS.
create table signeringsnokkel (
    kid       text primary key,
    pkcs8     bytea not null,
    opprettet timestamptz not null default now()
);

create table autorisasjonskode (
    hash       text primary key,
    klient_id  text not null references klient (id),
    person_id  bigint not null references person (id),
    adresse    text not null,
    utfordring text not null,
    nonce      text,
    metode     text not null,
    innlogget  timestamptz not null,
    utloper    timestamptz not null
);

create table tilgangstoken (
    hash      text primary key,
    klient_id text not null references klient (id),
    person_id bigint not null references person (id),
    utloper   timestamptz not null
);
