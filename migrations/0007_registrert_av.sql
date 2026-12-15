-- Hvem som registrerte eller sist endret en rettighet eller en tjeneste
-- (Jørn 15.12.2026). Enten en person i flaten (`endret_av`, navnet slås opp
-- ved visning) eller en agent på kommandolinjen (`endret_agent`: Drengr'en
-- agenten arbeider i, oppgitt med --av). Loggen får samme opplysning.

alter table hendelse add column agent text;

alter table rettighet add column endret_av bigint references person (id);
alter table rettighet add column endret_agent text;
alter table rettighet add constraint rettighet_en_utforer
    check (endret_av is null or endret_agent is null);

-- Rettighetene som alt finnes: den som sist laget eller endret dem i flaten.
update rettighet r set endret_av = (
    select h.utfort_av from hendelse h
    where h.gjelder = 'rettighet:' || r.slug and h.hva in ('rettighet.opprettet', 'rettighet.endret')
    order by h.tid desc, h.id desc limit 1);

-- Tjenestene som alt finnes, ble registrert fra kommandolinjen uten at det
-- ble skrevet ned av hvem. `endret_agent` står derfor tom for dem.
alter table klient add column endret timestamptz;
update klient set endret = opprettet;
alter table klient alter column endret set not null;
alter table klient alter column endret set default now();
alter table klient add column endret_agent text;
