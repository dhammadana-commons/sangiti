-- A "blocked" role: the account can still sign in and read what any signed-in reader can,
-- but can't write anything. An admin sets it on the studio's People page.
--
-- Roles, lowest to highest:
--   blocked  signed in, read only, can't even edit their own profile
--   pending  new account waiting for an admin; reads like a learner, writes nothing but
--            their own profile
--   scholar  reviews (accept, reject, correct) and builds lessons and exercises
--   editor   also edits languages, texts, curricula, vocabulary and readings, deletes rows,
--            and sees archived courses
--   admin    also manages accounts and marks courses store-ready

alter table public.scholars drop constraint scholars_role_check;
alter table public.scholars add constraint scholars_role_check
  check (role in ('blocked', 'pending', 'scholar', 'editor', 'admin'));

-- Enforced with a RESTRICTIVE policy on every write to every public table: whatever other
-- policy would allow a write, a blocked account's write is refused. Reads are untouched.
-- A table added later needs the same three policies (see db/README.md).
create function public.not_blocked() returns boolean
language sql stable security definer set search_path = '' as $$
  select coalesce((select role from public.scholars where user_id = auth.uid()), '') <> 'blocked'
$$;
grant execute on function public.not_blocked() to anon, authenticated;

do $$
declare t text;
begin
  for t in select tablename from pg_tables where schemaname = 'public' loop
    execute format('create policy "not blocked" on public.%I as restrictive for insert to authenticated with check (public.not_blocked())', t);
    execute format('create policy "not blocked update" on public.%I as restrictive for update to authenticated using (public.not_blocked()) with check (public.not_blocked())', t);
    execute format('create policy "not blocked delete" on public.%I as restrictive for delete to authenticated using (public.not_blocked())', t);
  end loop;
end $$;

-- Admins can't change their own role, so the last admin can't lock everyone out by
-- blocking or demoting themselves by mistake.
create or replace function public.guard_scholar_role() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if new.role is distinct from old.role and coalesce(public.my_role(), '') <> 'admin' then
    raise exception 'only an admin can change a role';
  end if;
  if new.role is distinct from old.role and new.user_id = auth.uid() then
    raise exception 'you can''t change your own role';
  end if;
  if new.user_id is distinct from old.user_id then
    raise exception 'user_id is fixed';
  end if;
  return new;
end $$;
