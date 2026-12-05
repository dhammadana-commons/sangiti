-- 0007: problem reports from Bahussuta and the Saṅgīti studio.
--
-- Anyone can send a report (no account needed), nobody but the server can read one.
-- The apps insert with the publishable key; a scheduled GitHub Action reads new reports
-- with the secret key (which bypasses row-level security), opens an issue in the right
-- repository and marks the report as filed (.github/workflows/reports.yml).
--
-- No personal data is collected beyond what the reporter types: no account, IP address
-- or device id. `id` is a random UUID made by the app, so a report queued offline and
-- sent twice is stored once.

create table public.reports (
  id           uuid primary key,
  created_at   timestamptz not null default now(),
  app          text not null check (app in ('bahussuta', 'studio')),
  app_version  text check (length(app_version) <= 40),
  platform     text check (length(platform) <= 20),
  -- content: an exercise, lesson note, word or reading is wrong; app: the app misbehaves.
  kind         text not null check (kind in ('content', 'app', 'other')),
  language_id  text check (length(language_id) <= 40),
  text_id      text check (length(text_id) <= 80),
  curriculum_id text check (length(curriculum_id) <= 80),
  lesson       integer check (lesson between 0 and 10000),
  item_id      text check (length(item_id) <= 200),
  screen       text check (length(screen) <= 80),
  answer       text check (length(answer) <= 500),
  message      text not null check (length(btrim(message)) between 1 and 2000),
  -- What the reporter was looking at: prompt, expected answer, direction, studio route.
  context      jsonb not null default '{}' check (jsonb_typeof(context) = 'object' and pg_column_size(context) <= 4000),
  -- Set by the filing job only.
  filed_at     timestamptz,
  issue_url    text
);
create index reports_created on public.reports (created_at);
create index reports_unfiled on public.reports (created_at) where filed_at is null;

alter table public.reports enable row level security;

-- Supabase grants everything on new public tables to anon and authenticated by default.
revoke all on public.reports from anon, authenticated;
grant insert (id, app, app_version, platform, kind, language_id, text_id, curriculum_id,
              lesson, item_id, screen, answer, message, context)
  on public.reports to anon, authenticated;
create policy "anyone reports" on public.reports for insert to anon, authenticated
  with check (true);
-- No select, update or delete policy: reports can't be read back through the API.

-- Flood guard. Nobody's address is stored, so the limit is global: at most 30 reports a
-- minute and 500 a day across everyone. Well above any honest rate for a small app; it
-- only caps how much junk a script could pour in before someone notices.
create function public.reports_rate_limit() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  if (select count(*) from public.reports where created_at > now() - interval '1 minute') >= 30
     or (select count(*) from public.reports where created_at > now() - interval '1 day') >= 500 then
    raise exception 'too many reports right now, please try again later'
      using errcode = '54000';
  end if;
  new.created_at := now();
  new.filed_at := null;
  new.issue_url := null;
  return new;
end $$;
create trigger reports_rate_limit before insert on public.reports
  for each row execute function public.reports_rate_limit();
