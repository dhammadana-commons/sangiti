# Ingestion contract

What the engine assumes about its inputs, and where each assumption is checked. The core
(`src/` outside `lang/`) knows nothing about any one language; an adapter in `src/lang/`
turns a language's sources into the neutral model below. When an assumption fails, the
adapter must fail loudly with the file and the reason, never guess.

## 1. Sources are pointers, not copies

- Source texts and lexicons are fetched into `data/` (git-ignored) by `scripts/fetch-<lang>.sh`,
  pinned to an exact commit or release. They are never committed.
- Every run records each source's id, version, licence and conditions in `report.md`,
  and every item lists its sources. Licence of the output = the most restrictive input
  (Pāli: CC BY-NC-SA 4.0 via DPD).
- Requests beyond the licence are honoured (SuttaCentral: no AI use; the engine only counts).

## 2. Corpus (the target text)

**Answer to "should MN be UTF-8 Markdown?": no.** The canonical corpus form is *segments with
stable ids*, not a document format:

| Field | Requirement |
| --- | --- |
| `text_id` | Work id, e.g. `mn1`. |
| `segment_id` | Stable, citable id from the source (`mn1:1.2`). Coverage, examples and attribution all point at it. |
| `text` | One sentence or verse line, UTF-8, Unicode NFC, in one declared orthography. |

Markdown loses segment ids and mixes markup into text, so it is never an input format. Each
adapter converts its source's native format (bilara JSON, TEI XML, CoNLL-U, ATF…) into segments.
Checked: files must decode as UTF-8 (`String::from_utf8`, error names the file); segment ids
must have the source's shape; headings (bilara `x:0.n`) are dropped.

## 3. Orthography

One `Orthography` per language, used for corpus, lexicon, generated output and (later)
learner answers, so all comparisons are exact string matches after normalisation:

- `normalise`: NFC, lower case, spelling-variant unification (Pāli: ṁ/ŋ → ṃ).
- `tokenise`: split on whitespace and dashes, drop punctuation.
- `unsandhi`: candidate underlying forms for tokens the lexicon doesn't know (Pāli: quotation `ti`).

## 4. Lexicon and morphology

The core needs, per lemma: a stable id, citation form, coarse part of speech, inflection class,
inherent features (e.g. gender), English glosses (first = default), and metadata curricula can
filter on (transitivity, compound, not-a-word). Morphology must answer two questions:

- `generate(lemma, features)` → all forms (alternatives allowed);
- `analyse(form)` → all (lemma, features) readings across the whole lexicon.

`ParadigmMorphology` implements both for stem + ending languages from paradigm tables (DPD's
inflection templates). Features are open key/value strings (`case=instr`, `person=3rd`), so a
language with different categories needs no core change.

Pāli/DPD specifics, all checked in `lang/pali.rs`: headwords that are themselves inflected forms
of another lemma (`nom pl of bhikkhu`), compound-initial forms (`in comps`), letters, roots and
affixes are not treated as words; `!`/`*` stem markers are handled; proper names are excluded
from vocabulary, and so is any citation form shared with a name (ānanda).

## 5. Curriculum

A TOML file per course (`curricula/`): lesson order (credited, order only), per-lesson vocabulary
rules (part of speech, count, allowed classes, metadata filters) and sentence templates (slots with
required features; `$n` variables for agreement; literal words such as postpositions; canonical
target word order; an English pattern). Validated on load: every slot is named in the word order
and the English pattern.

## 6. What the engine guarantees about each item

- Every form re-analyses to its intended lemma and features against the whole lexicon (else the
  sentence is rejected and never becomes an item).
- Agreement holds by construction (shared `$` variables) and is re-checked by that parse.
- Flags, not rejections, for: form not attested in the target text; noun–verb pairing not attested
  in the target text (by case, within a segment); a form that also belongs to a word with a
  different meaning (Pāli→English only). Flagged items still need a scholar's decision.
- Nothing is AI-generated. Sentences come from templates; English from dictionary glosses with
  small, rule-based English inflection (`english.rs`), which reviewers should check.

## Known limits

- The verifier checks against the same paradigm tables the generator uses; corpus attestation is
  the independent evidence, which is why unattested forms are flagged.
- Frequency splits ambiguous tokens between candidate lemmas by EM from unambiguous occurrences;
  DPD's many homonyms (e.g. `hoti 1/2/3`) make 65% of MN tokens ambiguous at the lemma level.
- Pairing attestation is co-occurrence in a segment, not a parse; it filters nonsense but is not
  proof of a subject–verb relation.
- English prepositions for objects (`goes to`) come from a short verb list.
