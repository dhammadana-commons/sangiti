-- Lesson builder: scholars edit lessons directly in the studio, section by section, and add,
-- remove and reorder lessons and exercises. Every edit is attributed and versioned, and
-- re-seeding from the ingestion engine never overwrites a scholar's edit.
--
-- lessons.intro.sections is the lesson's teaching material in order, each a typed section:
--   {"id", "type": "explain", "explain": Markdown, "tables": [paradigm tables]}
--   {"id", "type": "words",   "words": [{headword, gloss, pos, count?, lemma?}]}
--   {"id", "type": "letters", "letters": [{glyph, roman, sound}]}
-- The exercises (items) always follow the sections. The older flat fields (explain, tables,
-- words, letters) are kept in step by a trigger, so earlier Stylus builds keep working, and so
-- the ingestion engine's seed SQL (which writes the flat fields) still fills the sections.

-- ---------------------------------------------------------------- columns
alter table public.lessons
  add column removed    boolean not null default false,  -- hidden from learners, kept here
  add column created_by uuid default auth.uid(),
  add column edited_by  uuid,          -- the last scholar to change the content (null: engine)
  add column edited_at  timestamptz,
  add column generated  jsonb;         -- the ingestion engine's latest intro, kept beside edits
update public.lessons set generated = intro;

alter table public.items
  add column created_by uuid default auth.uid(),
  add column edited_by  uuid,
  add column edited_at  timestamptz;

-- ---------------------------------------------------------------- sections
-- The flat fields, derived from the sections in order.
create function public.intro_from_sections(intro jsonb) returns jsonb
language sql immutable set search_path = '' as $$
  select intro || jsonb_build_object(
    'explain', coalesce((select string_agg(s->>'explain', E'\n\n' order by n)
                         from jsonb_array_elements(intro->'sections') with ordinality x(s, n)
                         where s->>'type' = 'explain' and coalesce(s->>'explain', '') <> ''), ''),
    'tables',  coalesce((select jsonb_agg(t order by n, m)
                         from jsonb_array_elements(intro->'sections') with ordinality x(s, n),
                              jsonb_array_elements(coalesce(s->'tables', '[]')) with ordinality y(t, m)
                         where s->>'type' = 'explain'), '[]'),
    'words',   coalesce((select jsonb_agg(w order by n, m)
                         from jsonb_array_elements(intro->'sections') with ordinality x(s, n),
                              jsonb_array_elements(coalesce(s->'words', '[]')) with ordinality y(w, m)
                         where s->>'type' = 'words'), '[]'),
    'letters', coalesce((select jsonb_agg(l order by n, m)
                         from jsonb_array_elements(intro->'sections') with ordinality x(s, n),
                              jsonb_array_elements(coalesce(s->'letters', '[]')) with ordinality y(l, m)
                         where s->>'type' = 'letters'), '[]'))
$$;

-- Sections from the flat fields (what the engine writes): notes and tables, letters, words.
create function public.sections_from_intro(intro jsonb) returns jsonb
language sql immutable set search_path = '' as $$
  select intro || jsonb_build_object('sections', coalesce(jsonb_agg(s order by n), '[]'))
  from (
    select 1 n, jsonb_build_object('id', 'explain', 'type', 'explain', 'explain', coalesce(intro->>'explain', ''), 'tables', coalesce(intro->'tables', '[]')) s
      where coalesce(intro->>'explain', '') <> '' or jsonb_array_length(coalesce(intro->'tables', '[]')) > 0
    union all
    select 2, jsonb_build_object('id', 'letters', 'type', 'letters', 'letters', intro->'letters')
      where jsonb_array_length(coalesce(intro->'letters', '[]')) > 0
    union all
    select 3, jsonb_build_object('id', 'words', 'type', 'words', 'words', intro->'words')
      where jsonb_array_length(coalesce(intro->'words', '[]')) > 0
  ) x
$$;

create function public.flat_intro(intro jsonb) returns jsonb
language sql immutable set search_path = '' as $$
  select jsonb_build_object('explain', coalesce(intro->'explain', '""'), 'tables', coalesce(intro->'tables', '[]'),
    'words', coalesce(intro->'words', '[]'), 'letters', coalesce(intro->'letters', '[]'))
$$;

-- ---------------------------------------------------------------- lesson writes
create function public.lessons_before_write() returns trigger
language plpgsql security definer set search_path = '' as $$
declare uid uuid := auth.uid();
begin
  -- Sections and flat fields: whichever the writer changed is the source of the other.
  if jsonb_typeof(new.intro->'sections') = 'array'
     and (tg_op = 'INSERT' or new.intro->'sections' is distinct from old.intro->'sections') then
    new.intro := public.intro_from_sections(new.intro);
  elsif tg_op = 'INSERT' or jsonb_typeof(new.intro->'sections') is distinct from 'array'
     or public.flat_intro(new.intro) is distinct from public.flat_intro(old.intro) then
    new.intro := public.sections_from_intro(new.intro);
  end if;

  if uid is null then
    -- Written by the ingestion engine (seed SQL, no signed-in user): keep its version beside
    -- the lesson. If a scholar has edited the lesson, their edit stays; to hand a lesson back
    -- to the engine, set edited_by to null in the same statement.
    new.generated := new.intro;
    if tg_op = 'UPDATE' and old.edited_by is not null and new.edited_by is not distinct from old.edited_by then
      new.topic := old.topic; new.sort := old.sort; new.kind := old.kind; new.intro := old.intro;
      new.intro_status := old.intro_status; new.removed := old.removed;
    end if;
    return new;
  end if;

  -- A scholar's change to the content: attribute it, and mark the notes as human-written.
  if tg_op = 'INSERT' then
    new.created_by := uid;
    new.edited_by := uid; new.edited_at := now();
    new.generated := null;
    new.intro_status := 'corrected';
  elsif (new.topic, new.sort, new.kind, new.intro, new.removed) is distinct from (old.topic, old.sort, old.kind, old.intro, old.removed) then
    new.edited_by := uid; new.edited_at := now();
    if public.flat_intro(new.intro) is distinct from public.flat_intro(old.intro) and new.intro_status = old.intro_status then
      new.intro_status := 'corrected';
    end if;
  else
    new.edited_by := old.edited_by; new.edited_at := old.edited_at;
  end if;
  new.created_by := coalesce(old.created_by, new.created_by);
  new.generated := old.generated;
  return new;
end $$;
-- Runs before the (after) history trigger, so the history keeps the version this replaced.
create trigger lessons_before_write before insert or update on public.lessons
  for each row execute function public.lessons_before_write();
-- Give every existing lesson its sections (not a content change, so not in the history).
alter table public.lessons disable trigger content_history;
update public.lessons set intro = public.sections_from_intro(intro);
alter table public.lessons enable trigger content_history;

-- ---------------------------------------------------------------- item writes
create function public.items_before_write() returns trigger
language plpgsql security definer set search_path = '' as $$
declare uid uuid := auth.uid();
begin
  if uid is null then
    if tg_op = 'UPDATE' and old.edited_by is not null and new.edited_by is not distinct from old.edited_by then
      return old;  -- re-seeding never overwrites a scholar's edit
    end if;
    return new;
  end if;
  if tg_op = 'INSERT' then
    new.created_by := uid; new.edited_by := uid; new.edited_at := now();
  elsif (new.lesson, new.direction, new.prompt, new.answer, new.accepted_answers, new.tiles, new.slots)
        is distinct from (old.lesson, old.direction, old.prompt, old.answer, old.accepted_answers, old.tiles, old.slots) then
    new.edited_by := uid; new.edited_at := now();
  else
    new.edited_by := old.edited_by; new.edited_at := old.edited_at;
  end if;
  new.created_by := case when tg_op = 'INSERT' then uid else old.created_by end;
  return new;
end $$;
create trigger items_before_write before insert or update on public.items
  for each row execute function public.items_before_write();

-- ---------------------------------------------------------------- history of new rows
-- Creating a lesson is a change too: keep it in the history (previous is empty).
create function public.record_content_insert() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  insert into public.content_history (table_name, row_key, operation, previous)
    values (tg_table_name, new.curriculum_id || '/' || new.number, 'INSERT', '{}');
  return null;
end $$;
create trigger content_history_insert after insert on public.lessons
  for each row when (auth.uid() is not null) execute function public.record_content_insert();

-- ---------------------------------------------------------------- access
-- Scholars build lessons: they add and change lessons and exercises. Removing is a flag
-- (lessons.removed, items.status = 'rejected'), so nothing is lost and re-seeding can't bring
-- a removed lesson back. Deleting rows stays with editors.
create policy "scholars build" on public.lessons for insert to authenticated
  with check (public.my_role() in ('scholar', 'editor', 'admin'));
create policy "scholars edit" on public.lessons for update to authenticated
  using (public.my_role() in ('scholar', 'editor', 'admin')) with check (public.my_role() in ('scholar', 'editor', 'admin'));
create policy "scholars build" on public.items for insert to authenticated
  with check (public.my_role() in ('scholar', 'editor', 'admin'));
create policy "scholars edit" on public.items for update to authenticated
  using (public.my_role() in ('scholar', 'editor', 'admin')) with check (public.my_role() in ('scholar', 'editor', 'admin'));

-- What learners see: a lesson is live once it isn't removed and has at least one exercise
-- (so a lesson being built never shows up empty in Stylus). Scholars see everything.
-- (Two SECURITY DEFINER helpers, so the lesson and item policies don't recurse.)
create function public.lesson_has_items(cur text, n int) returns boolean
language sql stable security definer set search_path = '' as $$
  select exists (select 1 from public.items i where i.curriculum_id = cur and i.lesson = n and i.status <> 'rejected')
$$;
create function public.lesson_removed(cur text, n int) returns boolean
language sql stable security definer set search_path = '' as $$
  select coalesce((select l.removed from public.lessons l where l.curriculum_id = cur and l.number = n), false)
$$;
grant execute on function public.lesson_has_items(text, int), public.lesson_removed(text, int) to anon, authenticated;
drop policy "anyone reads" on public.lessons;
create policy "anyone reads" on public.lessons for select to anon, authenticated
  using (not removed and public.lesson_has_items(curriculum_id, number));
create policy "scholars read all" on public.lessons for select to authenticated
  using (public.my_role() in ('scholar', 'editor', 'admin'));
drop policy "anyone reads" on public.items;
create policy "anyone reads" on public.items for select to anon, authenticated
  using (status <> 'rejected' and not public.lesson_removed(curriculum_id, lesson));

-- ---------------------------------------------------------------- verifier
-- Forms Colophon has verified for a course, with what they are: the forms in exercises the
-- engine generated and verified (and no one has changed since), the cells of the engine's
-- paradigm tables, and the vocabulary's headwords. The studio checks what a scholar types
-- against these and warns (never blocks) about anything unknown.
create function public.fold_form(input jsonb, w text) returns text
language plpgsql immutable set search_path = '' as $$
declare k text; v text; r text := lower(normalize(w, NFC));
begin
  for k, v in select * from jsonb_each_text(coalesce(input->'fold', '{}')) loop
    r := replace(r, lower(k), lower(v));
  end loop;
  return r;
end $$;

create view public.known_forms with (security_invoker = on) as
  select i.curriculum_id, f.form, s->>'headword' as headword, coalesce(s->'features', '{}') as features, 'exercise' as source
    from public.items i, jsonb_array_elements(i.slots) s,
         jsonb_array_elements_text(coalesce(s->'accepted_forms', '[]') || jsonb_build_array(s->'form')) f(form)
    where i.edited_by is null and i.status <> 'rejected' and i.verification->>'status' = 'pass'
  union
  select l.curriculum_id, trim(f.form), t->>'headword',
         jsonb_strip_nulls(jsonb_build_object(t->>'row_feature', t->'rows'->>(r.n - 1)::int, t->>'col_feature', t->'cols'->>(c.n - 1)::int)),
         'table'
    from public.lessons l,
         jsonb_array_elements(coalesce(l.generated, case when l.edited_by is null then l.intro end)->'tables') t,
         jsonb_array_elements(coalesce(t->'cells', '[]')) with ordinality r(row_cells, n),
         jsonb_array_elements_text(r.row_cells) with ordinality c(cell, n),
         regexp_split_to_table(c.cell, '\s*/\s*') f(form)
    where trim(f.form) not in ('', '–', '-')
  union
  select v.curriculum_id, regexp_replace(v.headword, '\s+\d+$', ''), v.headword, jsonb_build_object('pos', v.pos), 'vocabulary'
    from public.vocabulary v;
grant select on public.known_forms to anon, authenticated;

-- For each word: whether Colophon knows it for this course, and its analyses.
create function public.check_forms(cur text, words text[])
returns table (word text, known boolean, analyses jsonb)
language sql stable set search_path = '' as $$
  with lang as (
    select g.input from public.curricula c join public.languages g on g.id = c.language_id where c.id = cur
  ), forms as (
    select public.fold_form((select input from lang), k.form) as folded, k.headword, k.features, k.source
    from public.known_forms k where k.curriculum_id = cur
  )
  select w, count(f.folded) > 0,
         coalesce(jsonb_agg(distinct jsonb_build_object('headword', f.headword, 'features', f.features, 'source', f.source))
                  filter (where f.folded is not null), '[]')
  from unnest(words) w
  left join forms f on f.folded = public.fold_form((select input from lang), w)
  group by w
$$;
grant execute on function public.check_forms(text, text[]) to anon, authenticated;
