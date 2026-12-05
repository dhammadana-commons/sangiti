-- 0007: mark courses ready for the app stores.
-- Bahussuta ships in two channels. Preview builds (the APKs on GitHub releases) show the
-- whole library, work in progress included. Store builds (Play Store, App Store) ask only
-- for courses an admin has marked store_ready, so store users download finished courses
-- only. Every course starts unflagged; flipping the flag is a manual admin decision in the
-- studio, recorded with who and when. course_readiness shows how much of a course scholars
-- have reviewed, to inform that decision; it does not gate it.
--
-- The publishable key is public and identical in both channels, so this is not access
-- control: content is free and preview builds read everything. Store builds filter on the
-- flag in their queries (curricula.store_ready=is.true), so nothing unflagged is fetched.

alter table public.curricula add column if not exists store_ready    boolean not null default false;
alter table public.curricula add column if not exists store_ready_by uuid references auth.users on delete set null;
alter table public.curricula add column if not exists store_ready_at timestamptz;

-- Only admins change the flag. Editors can still edit everything else about a course.
-- Seed SQL and the SQL editor run without a signed-in user (auth.uid() is null) and are
-- allowed through, like the rest of the schema; seed-sql never writes this column.
create or replace function public.guard_store_ready() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if tg_op = 'INSERT' then
    if new.store_ready and auth.uid() is not null and coalesce(public.my_role(), '') <> 'admin' then
      raise exception 'only an admin can mark a course store-ready';
    end if;
    new.store_ready_by := case when new.store_ready then auth.uid() end;
    new.store_ready_at := case when new.store_ready then now() end;
    return new;
  elsif new.store_ready is distinct from old.store_ready then
    if auth.uid() is not null and coalesce(public.my_role(), '') <> 'admin' then
      raise exception 'only an admin can mark a course store-ready';
    end if;
  else
    -- Who and when follow the flag; nobody sets them directly.
    new.store_ready_by := old.store_ready_by;
    new.store_ready_at := old.store_ready_at;
    return new;
  end if;
  new.store_ready_by := auth.uid();
  new.store_ready_at := case when new.store_ready then now() end;
  return new;
end $$;
drop trigger if exists guard_store_ready on public.curricula;
create trigger guard_store_ready before insert or update on public.curricula
  for each row execute function public.guard_store_ready();

create index if not exists curricula_store_ready on public.curricula (text_id) where store_ready;

-- Review coverage per course, for the admin's decision. security_invoker, so each reader
-- counts what their policies let them see (learners never see rejected items).
create or replace view public.course_readiness with (security_invoker = on) as
  select c.id as curriculum_id, c.store_ready, c.store_ready_at,
    coalesce(i.total, 0) as items, coalesce(i.reviewed, 0) as items_reviewed,
    coalesce(i.proposed, 0) as items_proposed,
    coalesce(l.total, 0) as lessons, coalesce(l.reviewed, 0) as lesson_notes_reviewed,
    coalesce(r.total, 0) as readings, coalesce(r.reviewed, 0) as readings_reviewed
  from public.curricula c
  left join (select curriculum_id, count(*) filter (where status <> 'rejected') as total,
      count(*) filter (where status in ('approved', 'corrected')) as reviewed,
      count(*) filter (where status = 'proposed') as proposed
    from public.items group by 1) i on i.curriculum_id = c.id
  left join (select curriculum_id, count(*) as total,
      count(*) filter (where intro_status in ('approved', 'corrected')) as reviewed
    from public.lessons group by 1) l on l.curriculum_id = c.id
  left join (select curriculum_id, count(*) filter (where status <> 'rejected') as total,
      count(*) filter (where status in ('approved', 'corrected')) as reviewed
    from public.readings group by 1) r on r.curriculum_id = c.id;
grant select on public.course_readiness to anon, authenticated;
