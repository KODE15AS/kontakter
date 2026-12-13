-- Innstillinger som super admin setter i flaten, og som Drengir leser.
create table innstilling (
  navn    text primary key,
  verdi   text not null,
  endret  timestamptz not null default now()
);

-- Hvor lenge en Drengr kan stole på et svar fra Kontakter (egen økt eller
-- hurtigbuffer) før den spør på nytt.
insert into innstilling (navn, verdi) values ('sjekk_minutter', '5');
