-- Colophon database: languages, target texts, curricula, lessons, items, and scholar review.
--
-- Read access: everyone (content is always free). Stylus queries with the public key.
-- Write access: signed-in scholars by role. A new account starts as 'pending' and an admin
-- promotes it, so writes only ever come from vetted credentials.

-- ---------------------------------------------------------------- content
create table public.languages (
  id          text primary key,              -- ISO 639-3: pli, san, lat, grc, egy, sux
  name        text not null,
  native_name text,
  icon        text,                          -- a glyph (or later an asset path)
  sort        int  not null default 0,
  input       jsonb not null default '{}'    -- scripts, keyboard, folds: see ingest/languages/*.toml
);

create table public.texts (
  id          text primary key,              -- e.g. suttacentral:mn
  language_id text not null references public.languages on delete cascade,
  title       text not null,
  subtitle    text,
  icon        text,
  source      text,
  url         text
);

create table public.curricula (
  id          text primary key,
  language_id text not null references public.languages on delete cascade,
  text_id     text not null references public.texts on delete cascade,
  title       text not null,
  credit      text,
  licence     text not null,
  status      text not null default 'draft' check (status in ('draft', 'review', 'published')),
  updated_at  timestamptz not null default now()
);

create table public.lessons (
  curriculum_id text not null references public.curricula on delete cascade,
  number        int  not null,
  topic         text not null,
  primary key (curriculum_id, number)
);

create table public.vocabulary (
  curriculum_id text not null references public.curricula on delete cascade,
  lesson        int  not null,
  lemma_id      text not null,
  headword      text not null,
  pos           text not null,
  gloss         text,
  frequency     real,
  primary key (curriculum_id, lemma_id),
  foreign key (curriculum_id, lesson) references public.lessons on delete cascade
);

create table public.items (
  id               text primary key,
  curriculum_id    text not null references public.curricula on delete cascade,
  lesson           int  not null,
  direction        text not null,            -- en->pli | pli->en
  template         text,
  prompt           text not null,
  answer           text not null,
  accepted_answers jsonb not null default '[]',
  tiles            jsonb not null default '[]',
  slots            jsonb not null default '[]',
  verification     jsonb not null default '{}',
  sources          jsonb not null default '[]',
  licence          text not null,
  status           text not null default 'proposed'
                   check (status in ('proposed', 'approved', 'corrected', 'rejected')),
  foreign key (curriculum_id, lesson) references public.lessons on delete cascade
);
create index items_lesson on public.items (curriculum_id, lesson);

-- ---------------------------------------------------------------- people
create table public.scholars (
  user_id      uuid primary key references auth.users on delete cascade,
  display_name text not null,
  affiliation  text,
  role         text not null default 'pending'
               check (role in ('pending', 'scholar', 'editor', 'admin')),
  created_at   timestamptz not null default now()
);

create table public.reviews (
  id         bigint generated always as identity primary key,
  item_id    text not null references public.items on delete cascade,
  reviewer   uuid not null default auth.uid() references auth.users,
  decision   text not null check (decision in ('accept', 'reject', 'correct')),
  correction jsonb,
  notes      text,
  created_at timestamptz not null default now()
);
create index reviews_item on public.reviews (item_id);

-- Role of the signed-in user, or null. SECURITY DEFINER so policies can read scholars
-- without recursing through its own RLS.
create function public.my_role() returns text
language sql stable security definer set search_path = '' as $$
  select role from public.scholars where user_id = auth.uid()
$$;

-- ---------------------------------------------------------------- access
alter table public.languages  enable row level security;
alter table public.texts      enable row level security;
alter table public.curricula  enable row level security;
alter table public.lessons    enable row level security;
alter table public.vocabulary enable row level security;
alter table public.items      enable row level security;
alter table public.scholars   enable row level security;
alter table public.reviews    enable row level security;

grant usage on schema public to anon, authenticated;
grant select on public.languages, public.texts, public.curricula, public.lessons,
  public.vocabulary, public.items to anon, authenticated;
grant insert, update, delete on public.languages, public.texts, public.curricula,
  public.lessons, public.vocabulary, public.items to authenticated;
grant select, insert, update on public.scholars to authenticated;
grant select, insert on public.reviews to authenticated;
grant execute on function public.my_role() to anon, authenticated;

-- Content: anyone reads; editors and admins write.
do $$
declare t text;
begin
  foreach t in array array['languages', 'texts', 'curricula', 'lessons', 'vocabulary', 'items'] loop
    execute format('create policy "anyone reads" on public.%I for select to anon, authenticated using (%s)', t,
      case when t = 'items' then $c$status <> 'rejected'$c$ else 'true' end);
    execute format($p$create policy "editors write" on public.%I for all to authenticated
      using (public.my_role() in ('editor', 'admin')) with check (public.my_role() in ('editor', 'admin'))$p$, t);
  end loop;
end $$;

-- Scholars: you can register yourself as pending and read your own row; admins see and
-- promote everyone.
create policy "register self" on public.scholars for insert to authenticated
  with check (user_id = auth.uid() and role = 'pending');
create policy "read self or admin" on public.scholars for select to authenticated
  using (user_id = auth.uid() or public.my_role() = 'admin');
create policy "admin promotes" on public.scholars for update to authenticated
  using (public.my_role() = 'admin') with check (public.my_role() = 'admin');

-- Reviews: approved scholars read all and add their own; reviews are append-only.
create policy "scholars read" on public.reviews for select to authenticated
  using (public.my_role() in ('scholar', 'editor', 'admin'));
create policy "scholars review" on public.reviews for insert to authenticated
  with check (reviewer = auth.uid() and public.my_role() in ('scholar', 'editor', 'admin'));

-- ---------------------------------------------------------------- history
-- Every change to an item keeps the previous version, who made it and when.
create table public.item_history (
  id         bigint generated always as identity primary key,
  item_id    text not null,
  changed_by uuid default auth.uid(),
  changed_at timestamptz not null default now(),
  operation  text not null,
  previous   jsonb not null
);
alter table public.item_history enable row level security;
grant select on public.item_history to authenticated;
create policy "scholars read" on public.item_history for select to authenticated
  using (public.my_role() in ('scholar', 'editor', 'admin'));

create function public.record_item_history() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if tg_op = 'UPDATE' and new is not distinct from old then
    return null;  -- re-seeding unchanged content isn't a change
  end if;
  insert into public.item_history (item_id, operation, previous) values (old.id, tg_op, to_jsonb(old));
  return null;
end $$;
create trigger item_history after update or delete on public.items
  for each row execute function public.record_item_history();
