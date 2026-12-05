# Ingestion engine

Turns a target text and a lexicon into verified lesson items for Colophon. Build time only; no AI.

```
scripts/fetch-pali.sh            # sources into data/ (never committed), pinned versions
cargo run --release -p colophon-ingest -- pali \
  --curriculum curricula/pali-desilva-mn.toml \
  --suttacentral data/bilara-data --dpd data/dpd-db \
  --out items/pali/desilva-mn
```

Sanskrit (two courses share the lexicon; see `scripts/fetch-sanskrit.sh`):

```
D=data/sanskrit/dcs/dcs/data/conllu/files
cargo run --release -p colophon-ingest -- sanskrit --curriculum curricula/sanskrit-bhagavad-gita.toml \
  --target "$D/Mahābhārata" --target-filter BhaGī --text-id bhg \
  --lexicon-dir "$D/Yogasūtra" --lexicon-dir "$D/Yogasūtrabhāṣya" --lexicon-dir "$D/Haṭhayogapradīpikā" \
  --md data/sanskrit/csl-orig/v02/md/md.txt --out items/sanskrit/bhagavad-gita
cargo run --release -p colophon-ingest -- check --language languages/san.toml \
  --curriculum curricula/sanskrit-bhagavad-gita.toml --items items/sanskrit/bhagavad-gita
```

Every course must meet [docs/course-spec.md](../docs/course-spec.md); `check` and
`seed-sql` enforce what they can.

Outputs (committed, CC BY-NC-SA 4.0 for Pāli): `items.jsonl` (one item per line), `review.csv`
(spreadsheet review with decision columns), `vocabulary.csv`, `lemma_frequency.csv`,
`unknown_tokens.csv`, `lessons.json` (teaching sections: explanation, paradigm tables, new words), `readings.json` (reading extracts, reading stages and coverage, when the curriculum has `[reading]`), `report.md` (sources, versions, coverage, per-lesson counts, reading coverage).

The Pāli reading stages follow the New Pali Course's order, profiled from its readings (kept outside the repo):

```
cargo run --release -p colophon-ingest -- pali-profile --text npc-readings.txt --dpd data/dpd-db
```

Assumptions about inputs and what the engine guarantees: [docs/ingestion-contract.md](docs/ingestion-contract.md).

## Layout

- `src/model.rs`, `text.rs`, `morph.rs`: language-neutral model, corpus/orthography and morphology traits.
- `src/freq.rs`: lemmatisation, frequency (EM over ambiguous tokens), noun–verb co-occurrence.
- `src/vocab.rs`: per-lesson vocabulary by frequency, limited to taught classes.
- `src/generate.rs`: template filling, verification, items in both directions.
- `src/reading.rs`: reading extracts the learner can read after each lesson and stage, and coverage.
- `src/english.rs`: minimal English inflection for glosses.
- `src/lang/<lang>.rs`: one adapter per language (sources, orthography, lexicon).
- `curricula/`: one TOML per course.

## Rules

- Never copy textbook text, vocabulary lists or exercises. Lesson order may follow a textbook, with credit.
- SuttaCentral text is used for counting only, and never sent to an AI.
- Every item records its sources and licence.
