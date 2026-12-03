# Ingestion engine

Turns source texts and dictionaries into candidate lesson items, checks each one with the morphological verifier, and loads the survivors into Colophon's database for review. Runs at build time only. This is the only place AI is used, and only to propose sentences and English renderings.

## Current milestone: Pāli lessons 1–3

1. **Frequencies:** count lemmas in the Majjhima Nikāya (SuttaCentral text, lemmatised with DPD).
2. **Templates:** sentence templates unlocked by lessons 1–3, with verb case frames mined from the corpus.
3. **Verifier:** reject any form DPD's paradigms can't parse.
4. **Review:** export candidate items to a spreadsheet until the studio UI exists.

DPD ships as SQLite (read with `rusqlite`). Upstream data is downloaded into `data/` and never committed.

## Rules

- Never copy textbook text, vocabulary lists or exercises. Lesson order follows de Silva's *Pali Primer*, with credit.
- SuttaCentral text is used for counting only, and kept out of AI prompts unless SuttaCentral agrees.
- Every item records the sources it came from.
