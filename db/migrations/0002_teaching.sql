-- Teaching sections, script lessons and lesson-order credits.
--
-- lessons.kind: 'grammar' lessons come from a curriculum; 'script' lessons (writing
-- system and pronunciation) come from the language pack and are numbered from 101.
-- lessons.sort places every lesson on the learner's path (a script lesson sorts just
-- before the grammar lesson it prepares for). lessons.intro holds the teaching section
-- shown before the exercises: {explain (Markdown), tables, words, letters}. The
-- explanation is a proposal until a scholar approves it (intro_status).
alter table public.lessons add column kind text not null default 'grammar' check (kind in ('grammar', 'script'));
alter table public.lessons add column sort real;
alter table public.lessons add column intro jsonb not null default '{}';
alter table public.lessons add column intro_status text not null default 'proposed'
  check (intro_status in ('proposed', 'approved', 'corrected'));
update public.lessons set sort = number where sort is null;

-- The grammar a curriculum's lesson order follows: {title, author, edition, licence,
-- note, url}. Only the order is used, restated in our own words.
alter table public.curricula add column order_source jsonb;
