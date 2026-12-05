-- 0006: archive languages and texts without deleting them.
-- The project became Buddhist-only on 2026-12-05 (docs/archive.md). Archived rows stay
-- in the database with their reviews and history, but learners (anon) no longer see
-- them; editors and admins still do, so a course can be restored by flipping the flag.

alter table public.languages add column if not exists archived boolean not null default false;
alter table public.texts     add column if not exists archived boolean not null default false;

drop policy if exists "anyone reads" on public.languages;
drop policy if exists "anyone reads" on public.texts;
create policy "anyone reads" on public.languages for select to anon, authenticated
  using (not archived or public.my_role() in ('editor', 'admin'));
create policy "anyone reads" on public.texts for select to anon, authenticated
  using (not archived or public.my_role() in ('editor', 'admin'));

-- Non-Buddhist courses: Latin (Caesar), Greek (Xenophon), Bhagavad Gītā, Yoga Sūtras.
-- Sanskrit itself stays in the engine for Buddhist Sanskrit (Bodhicaryāvatāra next); its
-- language row is hidden until that course is seeded, so learners never see an empty
-- language. Un-hide with: update public.languages set archived = false where id = 'san';
update public.languages set archived = true where id in ('lat', 'grc', 'san');
update public.texts set archived = true
  where language_id in ('lat', 'grc') or id in ('dcs:bhg', 'dcs:ys');
