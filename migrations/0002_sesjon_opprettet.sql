-- Sesjonen varer 12 timer etter siste bruk og høyst 7 dager fra innlogging.
alter table sesjon add column opprettet timestamptz not null default now();
