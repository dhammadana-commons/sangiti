-- Behaviour checks for 0009_lesson_builder.sql. Run from the repo root against a scratch
-- database: supabase_stub.sql, migrations 0001-0009, seed/pli-desilva-mn.sql, then this file,
-- Each check prints "ok: ..." or stops with "FAIL: ...".
\set ON_ERROR_STOP 1
create or replace function pg_temp.ok(c boolean, m text) returns void language plpgsql as $$ begin if not coalesce(c,false) then raise exception 'FAIL: %', m; end if; raise notice 'ok: %', m; end $$;
insert into scholars (user_id, display_name, role) values ('00000000-0000-0000-0000-00000000000a', 'Admin A', 'admin'),
  ('00000000-0000-0000-0000-00000000000b', 'Scholar B', 'scholar'), ('00000000-0000-0000-0000-00000000000c', 'Pending C', 'pending');
-- scholar B edits lesson 1 sections
set role authenticated; select set_config('request.jwt.claim.sub','00000000-0000-0000-0000-00000000000b',false);
update lessons set intro = jsonb_set(intro, '{sections}', jsonb_build_array(
  jsonb_build_object('id','w','type','words','words', intro->'words'),
  jsonb_build_object('id','e','type','explain','explain','Hand-written notes.','tables','[]'::jsonb))), topic='Edited topic'
 where curriculum_id='pli-desilva-mn' and number=1;
reset role;
select pg_temp.ok((select edited_by='00000000-0000-0000-0000-00000000000b' and intro->>'explain'='Hand-written notes.' and jsonb_array_length(intro->'tables')=0 and intro_status='corrected' from lessons where curriculum_id='pli-desilva-mn' and number=1), 'scholar edit attributed, flat fields derived');
select pg_temp.ok((select count(*)=1 from content_history where row_key='pli-desilva-mn/1' and changed_by='00000000-0000-0000-0000-00000000000b'), 'history kept');
-- pending C and anon cannot edit
set role authenticated; select set_config('request.jwt.claim.sub','00000000-0000-0000-0000-00000000000c',false);
update lessons set topic='x' where curriculum_id='pli-desilva-mn' and number=2;
reset role; set role anon; select set_config('request.jwt.claim.sub','',false);
\set ON_ERROR_STOP 0
update lessons set topic='x' where curriculum_id='pli-desilva-mn' and number=2;
\set ON_ERROR_STOP 1
reset role;
select pg_temp.ok((select topic<>'x' from lessons where curriculum_id='pli-desilva-mn' and number=2), 'pending and anon cannot edit');
-- scholar adds a lesson: hidden from learners until it has an exercise
set role authenticated; select set_config('request.jwt.claim.sub','00000000-0000-0000-0000-00000000000b',false);
insert into lessons (curriculum_id, number, topic, kind, sort, intro) values ('pli-desilva-mn', 1001, 'New lesson', 'grammar', 2.5,
  '{"sections":[{"id":"a","type":"explain","explain":"Hi *sāvako*.","tables":[]}]}');
reset role;
select pg_temp.ok((select intro->>'explain'='Hi *sāvako*.' and created_by is not null from lessons where number=1001), 'scholar creates lesson');
set role anon; select pg_temp.ok((select count(*)=0 from lessons where number=1001), 'empty lesson not live'); reset role;
set role authenticated; select set_config('request.jwt.claim.sub','00000000-0000-0000-0000-00000000000b',false);
insert into items (id, curriculum_id, lesson, direction, template, prompt, answer, accepted_answers, tiles, slots, licence, status)
  values ('pli-desilva-mn-s-1', 'pli-desilva-mn', 1001, 'pli->en', 'studio:into-english', 'Sāvako viharati.', 'The disciple lives.', '["The disciple lives."]', '["the","disciple","lives"]', '[]', 'CC-BY-NC-SA-4.0', 'corrected');
-- scholar edits a generated item
update items set prompt = 'The disciple dwells.' where id = (select id from items where curriculum_id='pli-desilva-mn' and lesson=1 order by id limit 1);
reset role;
set role anon; select set_config('request.jwt.claim.sub','',false); select pg_temp.ok((select count(*)=1 from lessons where number=1001), 'lesson live with an exercise'); reset role;
-- re-seed: edits kept, engine version stored
\i db/seed/pli-desilva-mn.sql
select pg_temp.ok((select topic='Edited topic' and intro->>'explain'='Hand-written notes.' and generated->>'explain' like 'Pāli shows%' from lessons where curriculum_id='pli-desilva-mn' and number=1), 're-seed keeps lesson edit');
select pg_temp.ok((select prompt='The disciple dwells.' from items where curriculum_id='pli-desilva-mn' and lesson=1 order by id limit 1), 're-seed keeps item edit');
select pg_temp.ok((select count(*)=1 from lessons where number=1001), 're-seed keeps scholar lesson');
select pg_temp.ok((select intro_status='proposed' and edited_by is null from lessons where curriculum_id='pli-desilva-mn' and number=2), 'unedited lesson still re-seeds');
-- remove lesson 1001
set role authenticated; select set_config('request.jwt.claim.sub','00000000-0000-0000-0000-00000000000b',false);
update lessons set removed = true where number = 1001;
reset role; set role anon; select set_config('request.jwt.claim.sub','',false);
select pg_temp.ok((select count(*)=0 from lessons where number=1001) and (select count(*)=0 from items where lesson=1001), 'removed lesson and its items hidden');
reset role;
-- review correction still works with sections
set role authenticated; select set_config('request.jwt.claim.sub','00000000-0000-0000-0000-00000000000b',false);
insert into lesson_reviews (curriculum_id, lesson, decision, correction) values ('pli-desilva-mn', 2, 'correct', '{"explain":"Corrected."}');
reset role;
select pg_temp.ok((select intro->'sections'->0->>'explain'='Corrected.' and intro_status='corrected' and edited_by is not null from lessons where curriculum_id='pli-desilva-mn' and number=2), 'review correction updates sections');
-- scholar cannot delete
set role authenticated; delete from lessons where number=1001; reset role;
select pg_temp.ok((select count(*)=1 from lessons where number=1001), 'scholar cannot delete');
-- stylus query shape as anon
set role anon; select set_config('request.jwt.claim.sub','',false);
select pg_temp.ok((select count(*)>0 from lessons where curriculum_id='pli-desilva-mn' and intro ? 'explain' and intro ? 'words'), 'stylus still gets flat fields');
reset role;
