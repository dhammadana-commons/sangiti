# Ingestion engine

Turns a target text and a lexicon into verified lesson items for Saṅgīti. Build time only; no AI.

```
scripts/fetch-pali.sh            # sources into data/ (never committed), pinned versions
cargo run --release -p sangiti-ingest -- pali \
  --curriculum curricula/pali-desilva-mn.toml \
  --suttacentral data/bilara-data --dpd data/dpd-db \
  --out items/pali/desilva-mn
```

Other Pāli texts reuse the Majjhima lesson sequence (`extends`) and read any folder of
the canon with `--collection` (a path under `root/pli/ms`: `dn`, `sn`, `kn/snp`,
`vinaya`, `abhidhamma/ds`). A bridge for Majjhima graduates is built the same way:

```
cargo run --release -p sangiti-ingest -- pali --curriculum curricula/pali-desilva-dn.toml \
  --suttacentral data/bilara-data --collection dn --dpd data/dpd-db --out items/pali/desilva-dn
cargo run --release -p sangiti-ingest -- pali --curriculum curricula/pali-bridge-mn-dn.toml \
  --suttacentral data/bilara-data --collection dn --dpd data/dpd-db --out items/pali/bridge-mn-dn
```


The Dhammapada course has its own copy of the lesson sequence (with Dhammapada examples). Verse texts need `--verses`:
bilara-data splits each verse into half-lines, and the engine joins them so one verse is one
segment (the unit that is counted, checked for readability and offered as an extract).
Chapter colophons ("Yamakavaggo paṭhamo.") and story titles are dropped. Any Khuddaka verse
text (`kn/thag`, `kn/thig`, `kn/snp`…) can use the same flag.

```
cargo run --release -p sangiti-ingest -- pali \
  --curriculum curricula/pali-desilva-dhp.toml \
  --suttacentral data/bilara-data --collection kn/dhp --verses --dpd data/dpd-db \
  --out items/pali/desilva-dhp
```

A curriculum's `[vocabulary]` table records reviewed corrections where a small text's
counts mislead: `allow_name_homonyms` (common nouns DPD also lists as proper names, such as
*dhamma* and *citta*, which are otherwise skipped) and `exclude` (lemmas credited with
another word's tokens, such as *vāti* "blow" for *vā* "or").

Sanskrit (Buddhist texts; the Bodhicaryāvatāra demo course, 11 lessons and 3 reading stages; sources from `scripts/fetch-sanskrit.sh`):

```
D=data/sanskrit/dcs/dcs/data/conllu/files
cargo run --release -p sangiti-ingest -- sanskrit --curriculum curricula/sanskrit-bodhicaryavatara.toml \
  --target "$D/Bodhicaryāvatāra" --text-id boca \
  --lexicon-dir "$D/Śikṣāsamuccaya" \
  --md data/sanskrit/csl-orig/v02/md/md.txt --out items/sanskrit/bodhicaryavatara
```

Every course must meet [docs/course-spec.md](../docs/course-spec.md); `check` and
`seed-sql` enforce what they can.

Outputs (committed, CC BY-NC-SA 4.0 for Pāli): `items.jsonl` (one item per line), `review.csv`
(spreadsheet review with decision columns), `vocabulary.csv`, `lemma_frequency.csv`,
`unknown_tokens.csv`, `lessons.json` (teaching sections: explanation, paradigm tables, new words), `readings.json` (reading extracts, reading stages and coverage, when the curriculum has `[reading]`), `report.md` (sources, versions, coverage, per-lesson counts, reading coverage).

The Pāli reading stages follow the New Pali Course's order, profiled from its readings (kept outside the repo):

```
cargo run --release -p sangiti-ingest -- pali-profile --text npc-readings.txt --dpd data/dpd-db
```

Assumptions about inputs and what the engine guarantees: [docs/ingestion-contract.md](docs/ingestion-contract.md).

Classical Chinese (Heart Sūtra, T251). `scripts/fetch-chinese.sh` fetches the pinned CBETA
text and runs the build-time annotator (UD-Kanbun + pypinyin, Python) to make CoNLL-U:

```sh
scripts/fetch-chinese.sh
cargo run --release -p sangiti-ingest -- chinese --curriculum curricula/lzh-kieschnick-heart.toml \
  --conllu data/chinese/t251.conllu --terms languages/lzh-terms.toml --text-id t251 \
  --cbeta-id T08n0251 --source-version 7a838f655fbcc8232caccf9c155857e658452779 \
  --out items/chinese/heart-sutra
```

## Layout

- `src/model.rs`, `text.rs`, `morph.rs`: language-neutral model, corpus/orthography and morphology traits.
- `src/freq.rs`: lemmatisation, frequency (EM over ambiguous tokens), noun–verb co-occurrence.
- `src/vocab.rs`: per-lesson vocabulary by frequency, limited to taught classes.
- `src/generate.rs`: template filling, verification, items in both directions.
- `src/reading/`: reading extracts the learner can read after each lesson, phase-two passage units until the coverage target (`mod.rs`), the exercises on their passages (`units.rs`), and coverage.
- `src/english.rs`: minimal English inflection for glosses.
- `src/lang/<lang>.rs`: one adapter per language (sources, orthography, lexicon).
- `curricula/`: one TOML per course.

## Rules

- Never copy textbook text, vocabulary lists or exercises. Lesson order may follow a textbook, with credit.
- SuttaCentral text is used for counting only, and never sent to an AI.
- Every item records its sources and licence.

Classical Tibetan (the *Sutra of the Wise and the Foolish*, mdzangs blun; 9 lessons and 2
reading stages after Jäschke's *Tibetan Grammar*). Source: the SOAS Classical Tibetan Corpus,
segmented and tagged by hand. Writes `romanise.json` (syllable → Wylie) beside the items:

```sh
scripts/fetch-tibetan.sh
cargo run --release -p sangiti-ingest -- tibetan --curriculum curricula/tibetan-mdzangs-blun.toml \
  --conllu data/tibetan/ctc/conllu/mdzangs_blun.conllu --text-id mdzangs_blun \
  --out items/tibetan/mdzangs-blun
```
