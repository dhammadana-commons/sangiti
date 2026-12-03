-- Studio: scholar review of lessons as well as items, every edit attributed, and reviews
-- that take effect.
--
-- Roles (scholars.role): 'pending' until an admin approves the account; 'scholar' reviews
-- (accept, reject or correct items and lesson notes); 'editor' also edits curricula and
-- lessons directly; 'admin' also manages accounts.

-- ---------------------------------------------------------------- people
alter table public.scholars add column orcid text check (orcid ~ '^\d{4}-\d{4}-\d{4}-\d{3}[\dX]$');
alter table public.scholars add column email text;

-- Approved scholars see each other's names, so every review and edit shows who made it.
create policy "colleagues read" on public.scholars for select to authenticated
  using (public.my_role() in ('scholar', 'editor', 'admin'));
-- You can update your own name, affiliation and ORCID iD, but not your role.
create function public.guard_scholar_role() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if new.role is distinct from old.role and coalesce(public.my_role(), '') <> 'admin' then
    raise exception 'only an admin can change a role';
  end if;
  if new.user_id is distinct from old.user_id then
    raise exception 'user_id is fixed';
  end if;
  return new;
end $$;
create trigger guard_scholar_role before update on public.scholars
  for each row execute function public.guard_scholar_role();
create policy "edit self" on public.scholars for update to authenticated
  using (user_id = auth.uid()) with check (user_id = auth.uid());

-- ---------------------------------------------------------------- lesson reviews
alter table public.lessons drop constraint lessons_intro_status_check;
alter table public.lessons add constraint lessons_intro_status_check
  check (intro_status in ('proposed', 'approved', 'corrected', 'rejected'));

-- Decisions on a lesson's teaching notes (the explanation shown before its exercises).
-- A correction is {"explain": "..."}; append-only like item reviews.
create table public.lesson_reviews (
  id            bigint generated always as identity primary key,
  curriculum_id text not null,
  lesson        int  not null,
  reviewer      uuid not null default auth.uid() references auth.users,
  decision      text not null check (decision in ('accept', 'reject', 'correct')),
  correction    jsonb,
  notes         text,
  created_at    timestamptz not null default now(),
  foreign key (curriculum_id, lesson) references public.lessons on delete cascade,
  check (decision <> 'correct' or jsonb_typeof(correction->'explain') = 'string')
);
create index lesson_reviews_lesson on public.lesson_reviews (curriculum_id, lesson);
alter table public.lesson_reviews enable row level security;
grant select, insert on public.lesson_reviews to authenticated;
create policy "scholars read" on public.lesson_reviews for select to authenticated
  using (public.my_role() in ('scholar', 'editor', 'admin'));
create policy "scholars review" on public.lesson_reviews for insert to authenticated
  with check (reviewer = auth.uid() and public.my_role() in ('scholar', 'editor', 'admin'));

-- Item corrections carry the fields to change: any of prompt, answer, accepted_answers, tiles.
alter table public.reviews add constraint reviews_correction_shape
  check (decision <> 'correct' or jsonb_typeof(correction) = 'object');

-- ---------------------------------------------------------------- reviews take effect
-- A review is the record; these triggers apply it. They run as the table owner, so a
-- scholar can review without being able to edit content directly, and the change lands in
-- the history with the scholar's id (auth.uid() comes from the request, not the role).
create function public.apply_item_review() returns trigger
language plpgsql security definer set search_path = '' as $$
declare c jsonb := coalesce(new.correction, '{}');
begin
  if new.decision = 'accept' then
    update public.items set status = 'approved' where id = new.item_id;
  elsif new.decision = 'reject' then
    update public.items set status = 'rejected' where id = new.item_id;
  else
    update public.items set
      prompt = coalesce(c->>'prompt', prompt),
      answer = coalesce(c->>'answer', answer),
      accepted_answers = coalesce(c->'accepted_answers', accepted_answers),
      tiles = coalesce(c->'tiles', tiles),
      status = 'corrected'
    where id = new.item_id;
  end if;
  return null;
end $$;
create trigger apply_item_review after insert on public.reviews
  for each row execute function public.apply_item_review();

create function public.apply_lesson_review() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if new.decision = 'accept' then
    update public.lessons set intro_status = 'approved' where curriculum_id = new.curriculum_id and number = new.lesson;
  elsif new.decision = 'reject' then
    update public.lessons set intro_status = 'rejected' where curriculum_id = new.curriculum_id and number = new.lesson;
  else
    update public.lessons set intro = intro || jsonb_build_object('explain', new.correction->'explain'), intro_status = 'corrected'
      where curriculum_id = new.curriculum_id and number = new.lesson;
  end if;
  return null;
end $$;
create trigger apply_lesson_review after insert on public.lesson_reviews
  for each row execute function public.apply_lesson_review();

-- ---------------------------------------------------------------- history
-- Every update or delete of a language, text, curriculum, lesson or vocabulary row keeps
-- the previous version with who and when (items keep theirs in item_history).
create table public.content_history (
  id         bigint generated always as identity primary key,
  table_name text not null,
  row_key    text not null,               -- e.g. 'pli-desilva-mn/3' for a lesson
  changed_by uuid default auth.uid(),
  changed_at timestamptz not null default now(),
  operation  text not null,
  previous   jsonb not null
);
create index content_history_row on public.content_history (table_name, row_key);
alter table public.content_history enable row level security;
grant select on public.content_history to authenticated;
create policy "scholars read" on public.content_history for select to authenticated
  using (public.my_role() in ('scholar', 'editor', 'admin'));

create function public.record_content_history() returns trigger
language plpgsql security definer set search_path = '' as $$
declare j jsonb := to_jsonb(old); k text;
begin
  if tg_op = 'UPDATE' and new is not distinct from old then
    return null;
  end if;
  k := case tg_table_name
    when 'lessons' then (j->>'curriculum_id') || '/' || (j->>'number')
    when 'vocabulary' then (j->>'curriculum_id') || '/' || (j->>'lemma_id')
    else j->>'id' end;
  insert into public.content_history (table_name, row_key, operation, previous)
    values (tg_table_name, k, tg_op, j);
  return null;
end $$;
create trigger content_history after update or delete on public.languages
  for each row execute function public.record_content_history();
create trigger content_history after update or delete on public.texts
  for each row execute function public.record_content_history();
create trigger content_history after update or delete on public.curricula
  for each row execute function public.record_content_history();
create trigger content_history after update or delete on public.lessons
  for each row execute function public.record_content_history();
create trigger content_history after update or delete on public.vocabulary
  for each row execute function public.record_content_history();

-- ---------------------------------------------------------------- review access
-- Learners never see rejected items; approved scholars see everything, to review it.
create policy "scholars read all" on public.items for select to authenticated
  using (public.my_role() in ('scholar', 'editor', 'admin'));

-- Item counts per lesson and status, for the studio's progress view. security_invoker, so
-- each reader counts only the items their policies let them see.
create view public.item_counts with (security_invoker = on) as
  select curriculum_id, lesson, status, count(*)::int as n from public.items group by 1, 2, 3;
grant select on public.item_counts to anon, authenticated;
