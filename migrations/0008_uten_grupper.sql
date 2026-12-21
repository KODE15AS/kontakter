-- Gruppene fjernes (Jørn 21.12.2026). De bestemte bare hvilke roller en
-- firma-admin kunne gi. Regelen som står igjen: ingen kan gi en rolle med
-- en rettighet de ikke har selv. Tilgangen er rettighet, rolle og tildeling.
drop table gruppe_rolle;
drop table gruppe_drengr;
drop table gruppe_firma;
drop table gruppe;
