# Sources and licences

Every generated item records which sources it came from, so credits and licence rules apply item by item.

| Source | Used for | Licence | Conditions and notes |
| --- | --- | --- | --- |
| [SuttaCentral bilara-data](https://github.com/suttacentral/bilara-data) (Mahāsaṅgīti Pāli, Sujato translations) | Target texts, frequencies, aligned English; reading extracts | CC0 | SuttaCentral asks that its work not be used for AI projects. Used for counting and for selecting reading extracts by deterministic rules only; never sent to an AI. Whether counting counts as "AI use" is an open question to them. The reading phase stores the Pāli words of the selected MN passages (a few hundred segments, about 2% of MN) in `readings.json` and the database, so the app works offline; CC0 allows this. Translations are linked on suttacentral.net, not copied. Dhammapada course (`kn/dhp`, same commit): counted and selected the same way, one verse per segment; `readings.json` stores 94 of the 423 verses (115 extracts). Its lesson explanations quote eight short Dhammapada lines as examples (e.g. *tamahaṃ brūmi brāhmaṇaṃ*); their spelling was checked against the bilara text by Claude while writing them, which is the one place SuttaCentral text was read by an AI in this course. |
| [Digital Pāḷi Dictionary](https://github.com/digitalpalidictionary/dpd-db) | Lemmas, paradigms, sandhi, grammar | CC BY-NC-SA 4.0 (docs site says CC BY-NC 4.0) | All Pāli content inherits NC and SA. Credit DPD and Bhikkhu Bodhirasa. |
| de Silva, *Pali Primer* (VRI) | Lesson order only | All rights reserved | Sequence credited; no text, vocabulary or exercises copied. |
| Gair & Karunatillake, *A New Course in Reading Pali* (Motilal Banarsidass, 1998) | Order of the Pāli reading stages only | All rights reserved | The grammar each chapter's readings first use was computed with `sangiti-ingest pali-profile` from the readings in John Kelly's free answer key (2003, "for free distribution only"), which is not committed. Stage texts, themes and vocabulary are our own; no text, vocabulary, exercises or explanations copied. |
| VRI Chaṭṭha Saṅgāyana (tipitaka.org XML) | Not used | Unclear | Avoid unless the licence is clarified. |
| [Digital Corpus of Sanskrit](https://github.com/OliverHellwig/sanskrit) (Oliver Hellwig; CoNLL-U, pinned commit 8aeed5a) | Sanskrit target texts (Bodhicaryāvatāra, all 10 chapters), lemmas, morphology; reading extracts | CC BY 4.0 | Credit Oliver Hellwig, DCS. Fetched by `ingest/scripts/fetch-sanskrit.sh`; never committed as a whole. The reading phase stores the pada (pre-sandhi) words of 37 selected half-verses in `readings.json` and the database, so the app works offline; CC BY allows this with credit. |
| [Cologne Digital Sanskrit Dictionaries](https://github.com/sanskrit-lexicon/csl-orig): Macdonell, *A Practical Sanskrit Dictionary* (1893), `v02/md` (pinned commit cf53a42) | Sanskrit English glosses | Digitisation CC BY-NC-SA 3.0 (© The Sanskrit Library and Thomas Malten; repo CC BY-SA 4.0); the 1893 book is public domain | Sanskrit items carry NC and SA. Credit as the header asks. |
| [CBETA](https://cbeta.org/en/copyright) TEI P5 edition ([cbeta-org/xml-p5](https://github.com/cbeta-org/xml-p5), pinned commit 7a838f6): Taishō no. 251, Xuanzang's Heart Sūtra | Classical Chinese target text, frequencies, reading extracts | CC BY-NC-SA 4.0 | Non-profit use only. Credit CBETA and keep its notice and version information with anything redistributed. The editorial punctuation is CBETA's. Reading extracts store the clauses of the sūtra (the whole text is 260 characters), which the licence allows with attribution. Fetched by `ingest/scripts/fetch-chinese.sh`; never committed. Some CBETA collections (e.g. Yin Shun, Taixu) are outside CC: check before adding texts. |
| [UD-Kanbun](https://github.com/KoichiYasuoka/UD-Kanbun) 3.4.9 (Koichi Yasuoka) | Chinese word segmentation and part-of-speech tags, English glosses as a fallback | MIT (code); model trained on UD Classical Chinese Kyoto (CC BY-SA 4.0) | Build time only (Python, `ingest/scripts/lzh-annotate.py`). Its output is corrected by our terms file; the treebank itself is not used. |
| [pypinyin](https://github.com/mozillazg/python-pinyin) 0.55.0 | Mandarin readings (pinyin) as a fallback | MIT | Build time only. Readings for every taught word are set in `ingest/languages/lzh-terms.toml`. |
| Saṅgīti terms file `ingest/languages/lzh-terms.toml` | Chinese word merges, parts of speech, readings, English glosses, semantic classes | Ours (CC BY-NC-SA 4.0 with the items) | AI-drafted, own wording, nothing copied from a dictionary. Proposals until a scholar reviews them. |
| [Classical Tibetan Corpus](https://github.com/tibetan-nlp/classical-tibetan-corpus) (Edward Garrett, Nathan Hill, Samyo Rode, Nikolai Solmsdorf, Sonam Wangyal; SOAS projects *Tibetan in Digital Communication* and *Lexicography in Motion*, AHRC), `conllu/mdzangs_blun.conllu`, pinned commit ef1be0a | Classical Tibetan target text (the *Sutra of the Wise and the Foolish*, Derge Kangyur), segmentation, lemmas, parts of speech and tense tags; reading extracts | CC BY 4.0 | Credit the authors and projects as their README asks. Tagged by hand (2012–2015). Fetched by `ingest/scripts/fetch-tibetan.sh`; never committed. The reading phase stores the words of 57 selected sentences in `readings.json` and the database; CC BY allows this with credit. Its aligned English (Frye 1981) is copyrighted and not used. |
| Saṅgīti Tibetan glosses and word facts (`[glosses]`, `[meta]` in `ingest/curricula/tibetan-mdzangs-blun.toml`) | English glosses, animacy and verb object types for templates | Ours (CC BY 4.0 with the items) | AI-drafted, own wording, nothing copied from a dictionary. Proposals until a scholar reviews them. Wylie romanisation is computed (`lang/tibetan.rs`), not copied. |
| [Tibetan Verbs Database](https://github.com/tibetan-nlp/tibetan-verbs-database) | Not used yet | CC0 | Candidate for complete four-stem tables in later lessons. |
| Nathan Hill, *A Lexicon of Tibetan Verb Stems* (2010), digital version in tibetan-nlp | Not used | No licence (published book) | Avoid. |
| Pāli Practice (QotoQot / DhammaBytes) | Not used; prior art only | CC BY-NC-SA (to confirm) | Don't reuse its code. |

Fetched data goes in `data/` (git-ignored).

## Lesson order

Each curriculum names the grammar its lesson order follows in `[order_source]` (also
stored in `curricula.order_source` for the app's credits). Only the order of topics is
used, restated in our own words. See [docs/course-spec.md](docs/course-spec.md).

| Curriculum | Order follows | Status of that book |
| --- | --- | --- |
| `pli-desilva-mn` | Lily de Silva, *Pali Primer* (VRI, 2008 e-text) | All rights reserved: order only |
| `lzh-kieschnick-heart` | John Kieschnick, *A Primer in Chinese Buddhist Writings*, vol. 1 (Stanford, 2019 PDF) | Free PDF, no licence stated: order only. Lesson 8 (者) swapped for 即是/亦, which the Heart Sūtra uses |
| `xct-mdzangs-blun` | H. A. Jäschke, *Tibetan Grammar* (2nd ed., Trübner, 1883; [Project Gutenberg #69207](https://www.gutenberg.org/ebooks/69207)): phonology, article, substantive and cases, verb. The finished verb is brought forward to lesson 1 so every lesson has sentences | Public domain: order only |
| `pli-desilva-dhp` | Lily de Silva, *Pali Primer* (VRI, 2008 e-text), same order as `pli-desilva-mn`; reading stages after Gair & Karunatillake | All rights reserved: order only |
| `san-bodhicaryavatara` | E. D. Perry, *A Sanskrit Primer* (Ginn, 1885), lessons I–XIV; imperfect and passive skipped (the text barely uses them), optative and pronouns added after | Public domain: order only |

Script and pronunciation lessons (`[[script]]` in each language pack) and lesson
explanations are our own writing.
