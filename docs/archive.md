# Archived courses

On 2026-12-05 the project became Buddhist-only (its mission is Dhammadāna, the gift of
the Dhamma). The non-Buddhist courses were removed from `main`. Nothing was hard-deleted:
they are all in the history at commit `8bbe7e2` (the last `main` before the removal), and
the branches `ingest/latin`, `ingest/greek` and `lang/sanskrit` still exist.

| Course | Language | Files at 8bbe7e2 |
| --- | --- | --- |
| Caesar, *De Bello Gallico* | Latin | `ingest/curricula/latin-caesar-dbg.toml`, `ingest/items/latin/`, `ingest/languages/lat.toml`, `ingest/src/lang/latin.rs`, `ingest/scripts/fetch-latin.sh`, `db/seed/lat-caesar-dbg.sql` |
| Xenophon, *Anabasis* | Ancient Greek | `ingest/curricula/greek-xenophon-anabasis.toml`, `ingest/items/greek/`, `ingest/languages/grc.toml`, `ingest/src/lang/greek.rs`, `ingest/scripts/fetch-greek.sh`, `db/seed/grc-xenophon-anabasis.sql` |
| Bhagavad Gītā | Sanskrit | `ingest/curricula/sanskrit-bhagavad-gita.toml`, `ingest/items/sanskrit/bhagavad-gita/`, `db/seed/san-bhagavad-gita.sql` |
| Yoga Sūtras | Sanskrit | `ingest/curricula/sanskrit-yoga-sutra.toml`, `ingest/items/sanskrit/yoga-sutra/`, `db/seed/san-yoga-sutra.sql` |

Restore any of them with `git checkout 8bbe7e2 -- <paths>`.

Kept on purpose, because Buddhist texts in other languages will reuse them:

- The Sanskrit language pack (`ingest/languages/san.toml`), Devanāgarī script lessons and
  keyboard, and the DCS CoNLL-U pipeline. They now serve Śāntideva's
  *Bodhicaryāvatāra* (`ingest/curricula/sanskrit-bodhicaryavatara.toml`).
- The generic TEI (`ingest/src/tei.rs`) and treebank (`ingest/src/treebank.rs`) readers.
  CBETA's Classical Chinese canon is TEI P5, so the TEI reader is a likely starting point
  for Chinese; Tibetan is planned too.

The live database still has rows for the archived courses until they are hidden or
removed there (see `db/README.md`).

## Hidden but kept (2026-12-05)

Later the same day, Thomas asked to show newcomers only the strongest courses: the
Majjhima, the Dhammapada, and the Buddhist Sanskrit (Bodhicaryāvatāra), Classical Chinese
(Heart Sūtra) and Classical Tibetan (Mdzangs blun) demos. Everything else stays on `main`, built and loaded into the live
database, but its text is archived, so learners don't see it (editors and admins still do):

- Pāli: Dīgha, Saṃyutta, Aṅguttara, Udāna, Itivuttaka, Vinaya (each with its Majjhima
  bridge), and the verse courses for the Sutta Nipāta, Theragāthā and Therīgāthā

The list lives in `db/seed/archive.sql`, which runs after the seeds in `live.txt`. To bring a
course back, move its text id into the "archived = false" list and push to `main`.
