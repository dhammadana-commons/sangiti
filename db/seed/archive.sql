-- Which texts learners see. Archived texts stay in the database with their courses,
-- reviews and history; learners (anon) no longer see them, editors and admins still do
-- (migration 0006). Restore one by moving it out of the list below and pushing.
--
-- 2026-12-05 (Thomas): show only the Majjhima, the Dhammapada and the Buddhist Sanskrit,
-- Classical Chinese and Classical Tibetan demos for now, so newcomers are not overwhelmed.
-- The other Pāli canon courses (and their Majjhima bridges) are kept, built and loaded,
-- but hidden. Listed last in live.txt so it runs after the seeds.
begin;
update public.texts set archived = true where id in (
  'suttacentral:dn', 'suttacentral:sn', 'suttacentral:an',
  'suttacentral:ud', 'suttacentral:iti', 'suttacentral:vinaya',
  'suttacentral:snp', 'suttacentral:thag', 'suttacentral:thig', 'suttacentral:kp'
);
update public.texts set archived = false where id in (
  'suttacentral:mn', 'suttacentral:dhp', 'cbeta:T0251', 'ctc:mdzangs_blun', 'dcs:boca'
);
commit;
