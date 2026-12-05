-- Tests for 0007_store_ready.sql on a local Postgres with db/tests/supabase_stub.sql loaded.
-- psql -v ON_ERROR_STOP=1 -f supabase_stub.sql -f ../migrations/000*.sql -f store_ready.sql
\set ON_ERROR_STOP 1
begin;
insert into public.languages (id, name) values ('pli', 'Pāli'), ('lzh', 'Classical Chinese');
insert into public.texts (id, language_id, title) values ('t:mn', 'pli', 'MN'), ('t:hs', 'lzh', 'Heart Sūtra');
insert into public.curricula (id, language_id, text_id, title, licence) values
  ('c:mn', 'pli', 't:mn', 'MN', 'x'), ('c:hs', 'lzh', 't:hs', 'HS', 'x');
insert into public.lessons (curriculum_id, number, topic) values ('c:mn', 1, 'a'), ('c:mn', 2, 'b');
insert into public.items (id, curriculum_id, lesson, direction, prompt, answer, licence, status) values
  ('i1', 'c:mn', 1, 'x', 'p', 'a', 'x', 'approved'), ('i2', 'c:mn', 1, 'x', 'p', 'a', 'x', 'proposed'),
  ('i3', 'c:mn', 2, 'x', 'p', 'a', 'x', 'rejected');
insert into public.scholars (user_id, display_name, role) values
  ('00000000-0000-0000-0000-00000000000a', 'Admin', 'admin'),
  ('00000000-0000-0000-0000-00000000000b', 'Editor', 'editor');

-- Every course starts unflagged.
do $$ begin assert (select count(*) from public.curricula where store_ready) = 0; end $$;

-- An editor can edit a course but not flag it.
set local role authenticated;
set local "request.jwt.claim.sub" = '00000000-0000-0000-0000-00000000000b';
update public.curricula set title = 'MN course' where id = 'c:mn';
do $$ begin
  update public.curricula set store_ready = true where id = 'c:mn';
  raise exception 'editor flagged a course';
exception when raise_exception then
  if sqlerrm = 'editor flagged a course' then raise; end if;
end $$;
-- Nor fake who flagged it.
update public.curricula set store_ready_by = auth.uid(), store_ready_at = now() where id = 'c:mn';
do $$ begin assert (select store_ready_by is null and store_ready_at is null from public.curricula where id = 'c:mn'); end $$;

-- An admin flags it; who and when are recorded.
set local "request.jwt.claim.sub" = '00000000-0000-0000-0000-00000000000a';
update public.curricula set store_ready = true where id = 'c:mn';
do $$ begin assert (select store_ready and store_ready_by = '00000000-0000-0000-0000-00000000000a' and store_ready_at is not null
  from public.curricula where id = 'c:mn'); end $$;
-- Readiness, as the admin sees it: 2 live items (1 reviewed, 1 proposed), 2 lessons, 0 notes reviewed.
do $$ begin assert (select (items, items_reviewed, items_proposed, lessons, lesson_notes_reviewed)
  = (2::bigint, 1::bigint, 1::bigint, 2::bigint, 0::bigint) from public.course_readiness where curriculum_id = 'c:mn'); end $$;

-- What a store build asks for (the queries Bahussuta sends, as SQL): only flagged courses.
set local role anon;
set local "request.jwt.claim.sub" = '';
do $$ begin
  assert (select array_agg(l.id) from public.languages l where exists (select 1 from public.texts t
    join public.curricula c on c.text_id = t.id where t.language_id = l.id and c.store_ready)) = array['pli'];
  assert (select count(*) from public.curricula where store_ready) = 1;
  assert (select count(*) from public.curricula) = 2;  -- preview builds still see everything
end $$;
reset role;

-- Re-seeding (no signed-in user) keeps the flag: seed-sql never writes it.
insert into public.curricula (id, language_id, text_id, title, credit, licence) values ('c:mn', 'pli', 't:mn', 'MN', null, 'y')
  on conflict (id) do update set title = excluded.title, licence = excluded.licence;
do $$ begin assert (select store_ready from public.curricula where id = 'c:mn'); end $$;

-- An admin unflags it.
set local role authenticated;
set local "request.jwt.claim.sub" = '00000000-0000-0000-0000-00000000000a';
update public.curricula set store_ready = false where id = 'c:mn';
do $$ begin assert (select not store_ready and store_ready_at is null from public.curricula where id = 'c:mn'); end $$;
reset role;
rollback;
\echo 'store_ready: all tests passed'
