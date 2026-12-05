-- Reading phase: real passages of a course's target text that a learner can read at a
-- given point, the reading stages after the last lesson, and coverage of the text.
-- Built by colophon-ingest (ingest/src/reading.rs); see docs/pedagogy.md.

alter table public.curricula add column if not exists reading_order_source jsonb;

create table if not exists public.reading_stages (
  curriculum_id text not null references public.curricula on delete cascade,
  number        int  not null,
  title         text not null,
  explain       text,
  follows       text,
  words         jsonb not null default '[]',   -- reading vocabulary added at this stage
  intro_status  text not null default 'proposed'
                check (intro_status in ('proposed', 'approved', 'corrected', 'rejected')),
  primary key (curriculum_id, number)
);

create table if not exists public.readings (
  id            text primary key,
  curriculum_id text not null references public.curricula on delete cascade,
  phase         int  not null check (phase in (1, 2)),  -- 1: after a lesson, 2: a reading stage
  unit          int  not null,                          -- lesson number or stage number
  position      int  not null,
  segments      jsonb not null,                         -- source segment ids, e.g. ["mn1:3.1"]
  citation      text not null,
  url           text,
  pieces        jsonb not null,                         -- words with status, lemma, gloss, grammar
  tokens        int  not null,
  known         int  not null,
  glossed       int  not null,
  occurrences   int  not null default 1,
  status        text not null default 'proposed'
                check (status in ('proposed', 'approved', 'corrected', 'rejected'))
);
create index if not exists readings_unit on public.readings (curriculum_id, phase, unit, position);

create table if not exists public.coverage (
  curriculum_id     text not null references public.curricula on delete cascade,
  phase             int  not null,
  unit              int  not null,
  lemmas_known      int  not null,
  token_share       real not null,   -- share of the text's running words the learner can read
  readable_segments int  not null,
  segments          int  not null,
  primary key (curriculum_id, phase, unit)
);

alter table public.reading_stages enable row level security;
alter table public.readings       enable row level security;
alter table public.coverage       enable row level security;

grant select on public.reading_stages, public.readings, public.coverage to anon, authenticated;
grant insert, update, delete on public.reading_stages, public.readings, public.coverage to authenticated;

create policy "anyone reads" on public.reading_stages for select to anon, authenticated using (true);
create policy "anyone reads" on public.readings for select to anon, authenticated using (status <> 'rejected');
create policy "anyone reads" on public.coverage for select to anon, authenticated using (true);
create policy "editors write" on public.reading_stages for all to authenticated
  using (public.my_role() in ('editor', 'admin')) with check (public.my_role() in ('editor', 'admin'));
create policy "editors write" on public.readings for all to authenticated
  using (public.my_role() in ('editor', 'admin')) with check (public.my_role() in ('editor', 'admin'));
create policy "editors write" on public.coverage for all to authenticated
  using (public.my_role() in ('editor', 'admin')) with check (public.my_role() in ('editor', 'admin'));
