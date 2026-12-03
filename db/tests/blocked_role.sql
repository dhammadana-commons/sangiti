-- Tests for 0010_blocked_role.sql. Run after supabase_stub.sql, all migrations and
-- seed/pli-desilva-mn.sql on a scratch local Postgres. Prints "ok: ..." or stops at "FAIL".
\set ON_ERROR_STOP 1
create or replace function pg_temp.ok(c boolean, m text) returns void language plpgsql as $$ begin if not coalesce(c,false) then raise exception 'FAIL: %', m; end if; raise notice 'ok: %', m; end $$;
insert into auth.users values ('00000000-0000-0000-0000-0000000000d1'), ('00000000-0000-0000-0000-0000000000d2') on conflict do nothing;
insert into scholars (user_id, display_name, role) values ('00000000-0000-0000-0000-0000000000d1', 'Admin D', 'admin'),
  ('00000000-0000-0000-0000-0000000000d2', 'Blocked E', 'scholar') on conflict (user_id) do update set role = excluded.role;
-- an admin blocks E
set role authenticated; select set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000d1', false);
update scholars set role = 'blocked' where user_id = '00000000-0000-0000-0000-0000000000d2';
reset role;
select pg_temp.ok((select role = 'blocked' from scholars where user_id = '00000000-0000-0000-0000-0000000000d2'), 'admin sets blocked');
-- E can read but not write
set role authenticated; select set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000d2', false);
select pg_temp.ok((select count(*) > 0 from lessons), 'blocked can read');
update scholars set display_name = 'x' where user_id = '00000000-0000-0000-0000-0000000000d2';
update lessons set topic = 'x' where curriculum_id = 'pli-desilva-mn' and number = 1;
\set ON_ERROR_STOP 0
insert into reviews (item_id, decision) select id, 'accept' from items limit 1;
insert into lesson_reviews (curriculum_id, lesson, decision) values ('pli-desilva-mn', 1, 'accept');
insert into lessons (curriculum_id, number, topic) values ('pli-desilva-mn', 9999, 'x');
\set ON_ERROR_STOP 1
reset role;
select pg_temp.ok((select display_name = 'Blocked E' from scholars where user_id = '00000000-0000-0000-0000-0000000000d2'), 'blocked cannot edit own profile');
select pg_temp.ok((select topic <> 'x' from lessons where curriculum_id = 'pli-desilva-mn' and number = 1), 'blocked cannot edit lessons');
select pg_temp.ok((select count(*) = 0 from reviews r where r.reviewer = '00000000-0000-0000-0000-0000000000d2'), 'blocked cannot review items');
select pg_temp.ok((select count(*) = 0 from lesson_reviews r where r.reviewer = '00000000-0000-0000-0000-0000000000d2'), 'blocked cannot review lessons');
select pg_temp.ok((select count(*) = 0 from lessons where number = 9999), 'blocked cannot add lessons');
-- admin cannot change own role; admin can unblock
set role authenticated; select set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000d1', false);
\set ON_ERROR_STOP 0
update scholars set role = 'blocked' where user_id = '00000000-0000-0000-0000-0000000000d1';
\set ON_ERROR_STOP 1
update scholars set role = 'scholar' where user_id = '00000000-0000-0000-0000-0000000000d2';
reset role;
select pg_temp.ok((select role = 'admin' from scholars where user_id = '00000000-0000-0000-0000-0000000000d1'), 'admin cannot change own role');
set role authenticated; select set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-0000000000d2', false);
update lessons set topic = topic || ' (unblocked)' where curriculum_id = 'pli-desilva-mn' and number = 1;
reset role;
select pg_temp.ok((select topic like '%(unblocked)' from lessons where curriculum_id = 'pli-desilva-mn' and number = 1), 'unblocked scholar can edit again');
