-- Offentlige klienter (OAuth 2.1): en side i nettleseren som ikke kan holde
-- på en hemmelighet, og som bare har PKCE. Feltet og regelen sammen gjør at
-- en klient enten er offentlig uten hemmelighet, eller har en hemmelighet.
alter table klient add column offentlig boolean not null default false;
alter table klient alter column hemmelighet_hash drop not null;
alter table klient add constraint klient_offentlig_eller_hemmelighet check (
  (offentlig and hemmelighet_hash is null) or (not offentlig and hemmelighet_hash is not null)
);
