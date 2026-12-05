-- Phase two as passage units: each reading stage (unit) gets a lesson of kind 'reading',
-- numbered 1000 + the unit's number, that holds its exercises on the unit's real passages
-- (templates passage:decode, passage:translate, passage:parse, passage:gloss,
-- passage:lemma, passage:cloze). Built by sangiti-ingest (ingest/src/reading/units.rs);
-- see docs/pedagogy.md. The unit's teaching text and new words stay in reading_stages.

alter table public.lessons drop constraint if exists lessons_kind_check;
alter table public.lessons add constraint lessons_kind_check check (kind in ('grammar', 'script', 'reading'));
