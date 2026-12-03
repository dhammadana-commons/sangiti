# Ingestion engine

Turns a target text and a lexicon into verified lesson items for Colophon. Build time only; no AI.

```
scripts/fetch-pali.sh            # sources into data/ (never committed), pinned versions
cargo run --release -p colophon-ingest -- pali \
  --curriculum curricula/pali-desilva-mn.toml \
  --suttacentral data/bilara-data --dpd data/dpd-db \
  --out items/pali/desilva-mn
```

Outputs (committed, CC BY-NC-SA 4.0 for Pāli): `items.jsonl` (one item per line), `review.csv`
(spreadsheet review with decision columns), `vocabulary.csv`, `lemma_frequency.csv`,
`unknown_tokens.csv`, `report.md` (sources, versions, coverage, per-lesson counts).

Assumptions about inputs and what the engine guarantees: [docs/ingestion-contract.md](docs/ingestion-contract.md).

## Layout

- `src/model.rs`, `text.rs`, `morph.rs`: language-neutral model, corpus/orthography and morphology traits.
- `src/freq.rs`: lemmatisation, frequency (EM over ambiguous tokens), noun–verb co-occurrence.
- `src/vocab.rs`: per-lesson vocabulary by frequency, limited to taught classes.
- `src/generate.rs`: template filling, verification, items in both directions.
- `src/english.rs`: minimal English inflection for glosses.
- `src/lang/<lang>.rs`: one adapter per language (sources, orthography, lexicon).
- `curricula/`: one TOML per course.

## Rules

- Never copy textbook text, vocabulary lists or exercises. Lesson order may follow a textbook, with credit.
- SuttaCentral text is used for counting only, and never sent to an AI.
- Every item records its sources and licence.
