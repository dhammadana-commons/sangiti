# Sources and licences

Every generated item records which sources it came from, so credits and licence rules apply item by item.

| Source | Used for | Licence | Conditions and notes |
| --- | --- | --- | --- |
| [SuttaCentral bilara-data](https://github.com/suttacentral/bilara-data) (Mahāsaṅgīti Pāli, Sujato translations) | Target texts, frequencies, aligned English; reading extracts | CC0 | SuttaCentral asks that its work not be used for AI projects. Used for counting and for selecting reading extracts by deterministic rules only; never sent to an AI. Whether counting counts as "AI use" is an open question to them. The reading phase stores the Pāli words of the selected MN passages (825 passages over 919 segments since phase two became passage units, about 3% of the MN; passage exercises quote them too) in `readings.json` and the database, so the app works offline; CC0 allows this. Translations are linked on suttacentral.net, not copied. Dhammapada course (`kn/dhp`, same commit): counted and selected the same way, one verse per segment; `readings.json` stores 94 of the 423 verses (115 extracts). Its lesson and stage explanations quote 20 short Dhammapada phrases as examples (e.g. *tamahaṃ brūmi brāhmaṇaṃ*), written by the course author; each was verified by exact string comparison against the bilara text (punctuation and case ignored, ṁ = ṃ), not by an AI. While drafting them, a coding assistant did search the bilara files for a few of these lines; nothing was sent to a model for training or to generate content. Most of the phrases are also among DPD's example sentences. |
| [Digital Pāḷi Dictionary](https://github.com/digitalpalidictionary/dpd-db) | Lemmas, paradigms, sandhi, grammar | CC BY-NC-SA 4.0 (docs site says CC BY-NC 4.0) | All Pāli content inherits NC and SA. Credit DPD and Bhikkhu Bodhirasa. DPD's example sentences (`example_1/2`, with `source`/`sutta` references) are used in two ways: (1) phase-one lessons quote a few from the course's own text (MN, Dhp) as real sentences, labelled with their reference and DPD as the source, and only when every form also occurs in the SuttaCentral text; (2) all canonical examples are counted (never shown) to learn which verbs take living subjects. DPD's examples are quotations of the Chaṭṭha Saṅgāyana (VRI) edition, which has no public licence of its own; we use them as DPD publishes them, under DPD's licence, as short attributed quotations of the canon, and do not use the CST text itself. If DPD or VRI object, set `examples_per_lesson = 0` and rebuild. Animacy and verb-subject tags are derived from DPD's `family_set`, `meaning_1/2` and `trans` fields by fixed rules. |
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


## Pāli canon coverage

Every text is read from SuttaCentral's Mahāsaṅgīti edition (`root/pli/ms`, same pinned commit and CC0 terms as above), so one source and one set of conditions covers the whole canon. The VRI Chaṭṭha Saṅgāyana edition is not needed and stays unused. "Lemmatised" is the share of running words the engine resolves to a DPD headword (measured 2026-12-05 with DPD at the pinned commit). Below about 95% a course would teach from a skewed frequency count, so those texts are listed as gaps until the unknown forms are handled. The Dhammapada has its own course.

| Text | Folder | Words | Lemmatised | Distinct unknown forms | Status |
| --- | --- | ---: | ---: | ---: | --- |
| Majjhima Nikāya | `mn` | 239,565 | 99.0% | 710 | Course live |
| Dīgha Nikāya | `dn` | 139,930 | 99.1% | 484 | Course built, plus bridge from MN; hidden for now (docs/archive.md) |
| Saṃyutta Nikāya | `sn` | 253,349 | 99.2% | 855 | Course built, plus bridge from MN; hidden for now (docs/archive.md) |
| Aṅguttara Nikāya | `an` | 292,322 | 99.3% | 791 | Course built, plus bridge from MN; hidden for now (docs/archive.md) |
| Khuddakapāṭha | `kn/kp` | 1,117 | 95.7% | 33 | Verse: needs its own course like the Dhammapada's (a Majjhima graduate knows 45–50% of its words; no verse readable from a bridge) |
| Sutta Nipāta | `kn/snp` | 19,947 | 96.6% | 565 | Verse course built (pali-verse-base.toml: the Dhammapada sequence, read verse by verse); hidden for now (docs/archive.md) |
| Udāna | `kn/ud` | 19,472 | 99.1% | 105 | Course built, plus bridge from MN; hidden for now (docs/archive.md) |
| Itivuttaka | `kn/iti` | 11,287 | 98.7% | 119 | Course built, plus bridge from MN; hidden for now (docs/archive.md) |
| Theragāthā | `kn/thag` | 15,508 | 97.0% | 390 | Verse course built (pali-verse-base.toml: the Dhammapada sequence, read verse by verse); hidden for now (docs/archive.md) |
| Therīgāthā | `kn/thig` | 6,098 | 96.1% | 209 | Verse course built (pali-verse-base.toml: the Dhammapada sequence, read verse by verse); hidden for now (docs/archive.md) |
| Vimānavatthu | `kn/vv` | 12,363 | 87.3% | 924 | Gap: verse; unknown forms not yet inspected (likely sandhi and compounds) |
| Petavatthu | `kn/pv` | 10,384 | 91.3% | 681 | Gap: verse; unknown forms not yet inspected (likely sandhi and compounds) |
| Jātaka (verses) | `kn/ja` | 87,030 | 87.6% | 8089 | Gap: verse; unknown forms not yet inspected (likely sandhi and compounds) |
| Buddhavaṃsa | `kn/bv` | 10,426 | 88.0% | 860 | Gap: verse; unknown forms not yet inspected (likely sandhi and compounds) |
| Cariyāpiṭaka | `kn/cp` | 4,089 | 86.6% | 476 | Gap: verse; unknown forms not yet inspected (likely sandhi and compounds) |
| Apadāna (theras) | `kn/tha-ap` | 65,510 | 86.9% | 5866 | Gap: verse; unknown forms not yet inspected (likely sandhi and compounds) |
| Apadāna (therīs) | `kn/thi-ap` | 13,276 | 86.7% | 1351 | Gap: verse; unknown forms not yet inspected (likely sandhi and compounds) |
| Mahāniddesa | `kn/mnd` | 76,032 | 93.2% | 2446 | Gap: verse; unknown forms not yet inspected (likely sandhi and compounds) |
| Cūḷaniddesa | `kn/cnd` | 51,013 | 93.2% | 1741 | Gap: verse; unknown forms not yet inspected (likely sandhi and compounds) |
| Paṭisambhidāmagga | `kn/ps` | 72,358 | 91.5% | 2406 | Gap: exegetical prose; unknown forms not yet inspected |
| Nettippakaraṇa | `kn/ne` | 27,408 | 92.7% | 1267 | Gap: exegetical prose; unknown forms not yet inspected |
| Peṭakopadesa | `kn/pe` | 32,854 | 91.0% | 2227 | Gap: exegetical prose; unknown forms not yet inspected |
| Milindapañha | `kn/mil` | 70,317 | 91.9% | 4291 | Gap: exegetical prose; unknown forms not yet inspected |
| Vinaya Piṭaka (all) | `vinaya` | 409,978 | 98.8% | 2050 | Course built, plus bridge from MN; hidden for now (docs/archive.md) |
| Dhammasaṅgaṇī | `abhidhamma/ds` | 50,143 | 91.0% | 806 | Gap: Abhidhamma lists and abbreviated repetitions; reading model needs rethinking |
| Vibhaṅga | `abhidhamma/vb` | 74,692 | 90.6% | 1345 | Gap: Abhidhamma lists and abbreviated repetitions; reading model needs rethinking |
| Dhātukathā | `abhidhamma/dt` | 16,136 | 89.7% | 175 | Gap: Abhidhamma lists and abbreviated repetitions; reading model needs rethinking |
| Puggalapaññatti | `abhidhamma/pp` | 14,180 | 97.8% | 150 | Gap: Abhidhamma lists and abbreviated repetitions; reading model needs rethinking |
| Kathāvatthu | `abhidhamma/kv` | 73,563 | 94.0% | 1256 | Gap: Abhidhamma lists and abbreviated repetitions; reading model needs rethinking |
| Yamaka | `abhidhamma/ya` | 173,646 | 95.9% | 398 | Gap: Abhidhamma lists and abbreviated repetitions; reading model needs rethinking |
| Paṭṭhāna | `abhidhamma/patthana` | 376,794 | 80.5% | 2578 | Gap: Abhidhamma lists and abbreviated repetitions; reading model needs rethinking |

What the gaps are (from `unknown_tokens.csv`, written by `--reading-only`): the Jātaka and Apadāna verses fuse words by vowel sandhi (*adāsahaṃ* = *adāsiṃ ahaṃ*, *kadāhaṃ*, *buddhapūjāyidaṃ*); the Paṭṭhāna and other Abhidhamma books are mostly negated or *paccaya* compounds (*nahetu*, *atthipaccayena*). Both need a splitter that turns one written token into several words, e.g. from DPD's deconstructor. Bold markup (`<b>`) in the Niddesas, Paṭisambhidāmagga and Paṭṭhāna is now stripped (Niddesas 84–86% → 93%).

Fetched data goes in `data/` (git-ignored).

## SuttaCentral and AI

SuttaCentral releases its root texts as CC0 and asks that its work not be used for AI
projects: not scraped or used for generative-AI datasets, models or applications built on
them, and Bhante Sujato's translations not used in any project that uses AI
([licensing question, 2025](https://discourse.suttacentral.net/t/licensing-question-retrieval-over-cc0-texts-does-this-fall-under-your-ai-request/45514),
[Anything to say about AI](https://discourse.suttacentral.net/t/anything-to-say-about-ai/42240)).

Thomas decided (2026-12-05) to keep bilara-data as the Pāli source, because Saṅgīti and
Bahussuta are not AI applications: the build counts words and selects passages by
deterministic rules, and the apps show the text as published. AI coding assistants help
write the software, which is ordinary development; while debugging they see sample
passages in build output, but nothing they write from them ships as course content. The
line we hold:

- **No SuttaCentral text is ever sent to a language model** to generate glosses,
  explanations, sentences or translations, or used to train or fine-tune one. The build
  (`sangiti-ingest`, `scripts/`) makes no network calls to any model; audited 2026-12-05.
- **Sujato's translations are never copied or processed**: the apps only link to them on
  suttacentral.net.
- **Passage exercises** (phase-two units: decode, parse, gloss, lemma, cloze, translate)
  are computed by `ingest/src/reading/units.rs` from the analyser and DPD only: the
  passage is shown as published, glosses are DPD's, distractors are other attested forms
  or known words. No model sees the passages, and translation items are self-graded
  against the word-by-word decoding, not against Sujato's translation.
- Lesson explanations are original prose (scholar-reviewed proposals). When they quote a
  stock phrase (*evaṃ me sutaṃ*), it illustrates grammar and is not generated from the text.
- If SuttaCentral objects, the Pāli courses switch edition (the public-domain Sri Lanka
  Tripitaka Project is the fallback; VRI's Chaṭṭha Saṅgāyana has no public licence).

## Lesson order

Each curriculum names the grammar its lesson order follows in `[order_source]` (also
stored in `curricula.order_source` for the app's credits). Only the order of topics is
used, restated in our own words. See [docs/course-spec.md](docs/course-spec.md).

| Curriculum | Order follows | Status of that book |
| --- | --- | --- |
| `pli-desilva-mn` | Lily de Silva, *Pali Primer* (VRI, 2008 e-text) | All rights reserved: order only |
| `pli-desilva-dn` | Same sequence as `pli-desilva-mn` (inherited with `extends`) | All rights reserved: order only |
| `pli-bridge-mn-dn` | No lessons: a bridge for graduates of `pli-desilva-mn` | n/a |
| `pli-desilva-sn`, `pli-desilva-an` | Same sequence as `pli-desilva-mn` | All rights reserved: order only |
| `pli-desilva-ud`, `pli-desilva-iti` | Same sequence as `pli-desilva-mn` | All rights reserved: order only |
| `pli-desilva-vinaya` | Same sequence as `pli-desilva-mn` | All rights reserved: order only |
| `pli-bridge-mn-vinaya` | No lessons: a bridge for graduates of `pli-desilva-mn` | n/a |
| `pli-bridge-mn-ud`, `pli-bridge-mn-iti` | No lessons: bridges for graduates of `pli-desilva-mn` | n/a |
| `pli-bridge-mn-sn`, `pli-bridge-mn-an` | No lessons: bridges for graduates of `pli-desilva-mn` | n/a |
| `lzh-kieschnick-heart` | John Kieschnick, *A Primer in Chinese Buddhist Writings*, vol. 1 (Stanford, 2019 PDF) | Free PDF, no licence stated: order only. Lesson 8 (者) swapped for 即是/亦, which the Heart Sūtra uses |
| `xct-mdzangs-blun` | H. A. Jäschke, *Tibetan Grammar* (2nd ed., Trübner, 1883; [Project Gutenberg #69207](https://www.gutenberg.org/ebooks/69207)): phonology, article, substantive and cases, verb. The finished verb is brought forward to lesson 1 so every lesson has sentences | Public domain: order only |
| `pli-desilva-dhp` | Lily de Silva, *Pali Primer* (VRI, 2008 e-text), same order as `pli-desilva-mn`; reading stages after Gair & Karunatillake | All rights reserved: order only |
| `san-bodhicaryavatara` | E. D. Perry, *A Sanskrit Primer* (Ginn, 1885), lessons I–XIV; imperfect and passive skipped (the text barely uses them), optative and pronouns added after | Public domain: order only |

Script and pronunciation lessons (`[[script]]` in each language pack) and lesson
explanations are our own writing.
