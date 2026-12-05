# Sources and licences

Every generated item records which sources it came from, so credits and licence rules apply item by item.

| Source | Used for | Licence | Conditions and notes |
| --- | --- | --- | --- |
| [SuttaCentral bilara-data](https://github.com/suttacentral/bilara-data) (Mahāsaṅgīti Pāli, Sujato translations) | Target texts, frequencies, aligned English; reading extracts | CC0 | SuttaCentral asks that its work not be used for AI projects. Used for counting and for selecting reading extracts by deterministic rules only; never sent to an AI. Whether counting counts as "AI use" is an open question to them. The reading phase stores the Pāli words of the selected MN passages (a few hundred segments, about 2% of MN) in `readings.json` and the database, so the app works offline; CC0 allows this. Translations are linked on suttacentral.net, not copied. |
| [Digital Pāḷi Dictionary](https://github.com/digitalpalidictionary/dpd-db) | Lemmas, paradigms, sandhi, grammar | CC BY-NC-SA 4.0 (docs site says CC BY-NC 4.0) | All Pāli content inherits NC and SA. Credit DPD and Bhikkhu Bodhirasa. |
| de Silva, *Pali Primer* (VRI) | Lesson order only | All rights reserved | Sequence credited; no text, vocabulary or exercises copied. |
| Gair & Karunatillake, *A New Course in Reading Pali* (Motilal Banarsidass, 1998) | Order of the Pāli reading stages only | All rights reserved | The grammar each chapter's readings first use was computed with `sangiti-ingest pali-profile` from the readings in John Kelly's free answer key (2003, "for free distribution only"), which is not committed. Stage texts, themes and vocabulary are our own; no text, vocabulary, exercises or explanations copied. |
| VRI Chaṭṭha Saṅgāyana (tipitaka.org XML) | Not used | Unclear | Avoid unless the licence is clarified. |
| [Digital Corpus of Sanskrit](https://github.com/OliverHellwig/sanskrit) (Oliver Hellwig; CoNLL-U, pinned commit 8aeed5a) | Sanskrit target texts (Bodhicaryāvatāra, all 10 chapters), lemmas, morphology; reading extracts | CC BY 4.0 | Credit Oliver Hellwig, DCS. Fetched by `ingest/scripts/fetch-sanskrit.sh`; never committed as a whole. The reading phase stores the pada (pre-sandhi) words of about 60 selected half-verses in `readings.json` and the database, so the app works offline; CC BY allows this with credit. |
| [Cologne Digital Sanskrit Dictionaries](https://github.com/sanskrit-lexicon/csl-orig): Macdonell, *A Practical Sanskrit Dictionary* (1893), `v02/md` (pinned commit cf53a42) | Sanskrit English glosses | Digitisation CC BY-NC-SA 3.0 (© The Sanskrit Library and Thomas Malten; repo CC BY-SA 4.0); the 1893 book is public domain | Sanskrit items carry NC and SA. Credit as the header asks. |
| Pāli Practice (QotoQot / DhammaBytes) | Not used; prior art only | CC BY-NC-SA (to confirm) | Don't reuse its code. |

Fetched data goes in `data/` (git-ignored).

## Lesson order

Each curriculum names the grammar its lesson order follows in `[order_source]` (also
stored in `curricula.order_source` for the app's credits). Only the order of topics is
used, restated in our own words. See [docs/course-spec.md](docs/course-spec.md).

| Curriculum | Order follows | Status of that book |
| --- | --- | --- |
| `pli-desilva-mn` | Lily de Silva, *Pali Primer* (VRI, 2008 e-text) | All rights reserved: order only |
| `san-bodhicaryavatara` | E. D. Perry, *A Sanskrit Primer* (Ginn, 1885), lessons I–XIV; imperfect and passive skipped (the text barely uses them), optative and pronouns added after | Public domain: order only |

Script and pronunciation lessons (`[[script]]` in each language pack) and lesson
explanations are our own writing.
