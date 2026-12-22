-- Hvor lenge en innlogging eller bekreftelse gjelder for personen, før de
-- farligste handlingene krever en ny (Jørn 22.12.2026). Super admin velger
-- på personkortet. Standard er 15 minutter, som før.
alter table person add column bekreft_minutter integer not null default 15
    constraint person_bekreft_minutter check (bekreft_minutter in (15, 60, 240, 720));
