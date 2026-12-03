# What every language course needs

A course is a language pack (`ingest/languages/<id>.toml`) plus one curriculum per target
text (`ingest/curricula/*.toml`) and its build output (`ingest/items/<lang>/<course>/`).
Use this list when adding a language or a text. Items marked **enforced** make
`colophon-ingest check` (and `seed-sql`, which runs the same checks) fail; items marked
**warned** are printed but don't stop the build; the rest are checked by a person.

## 1. Sources

- [ ] **Target text**: one canonical, public text with stable segment ids (a citation
      scheme such as `mn1:1.2` or `bhg:2.47`). Pinned to a commit or version in a
      `scripts/fetch-<lang>.sh` script. The text itself is **never committed**; only
      a pointer (repo + commit) and our derived results are.
- [ ] **Licence recorded** in `SOURCES.md` (and `REUSE.toml` for derived items): licence,
      required attribution, and any extra requests from the publisher (e.g. SuttaCentral:
      no AI use of its text). The items' licence follows the most restrictive source.
- [ ] **Lemmatiser or annotated corpus**: something that maps every token of the text to
      a lemma (and ideally features). Report coverage in `report.md`; aim for >95%.
- [ ] **Forms**: a paradigm generator, or attested forms from an annotated corpus, or
      both (generate only classes regular enough to trust).
- [ ] **English glosses** with their own licence. Override senses the text doesn't use
      in the curriculum's `[glosses]` table (reviewed, by citation form).

## 2. Lesson order

- [ ] **Order source** (`[order_source]` in the curriculum: title, author, edition,
      licence status, note, optional url). **Enforced.** Prefer a public-domain primer.
      Take the **order of topics only**, restated in our own words; never copy text,
      vocabulary lists or exercises. Stored in `curricula.order_source` for the app's
      course credits, and listed in `SOURCES.md`.

## 3. Each lesson

- [ ] **Teaching section** before the exercises: `explain` (Markdown, original wording)
      and at least one `[[lesson.table]]` paradigm table generated from the morphology.
      **Enforced.** Explanations are proposals until a scholar approves them
      (`lessons.intro_status`).
- [ ] **New words**: about 10 per lesson, roughly half nouns and half verbs where the
      grammar allows, most frequent roots in the target text first (frequency bias,
      counting every form of the root). A root is only taught in a lesson whose taught
      forms of it occur in the text; otherwise it waits for a lesson that does.
      **Warned** outside 6–14.
      Shown as flashcards and a matching round before the exercises.
- [ ] **Exercises**: about 30 in each direction (English→target, target→English).
      **Warned** below 20 in either direction.
- [ ] **Attested forms only**: every word form in an exercise occurs in the target
      text. **Enforced** (a "form attested" check that fails stops `seed-sql`).
- [ ] **Cumulative vocabulary**: from lesson 2 on, every sentence exercise uses at
      least one new word and at least one word from an earlier lesson, so all vocabulary
      learnt keeps being practised (new-word-only sentences fill in only when the text
      supports fewer than 8 mixed ones).
- [ ] **Pure grammar drills**: each lesson adds "produce the form" (`grammar:produce`,
      headword + description → form) and "parse the form" (`grammar:parse`, form → choose
      the description) items for attested forms the lesson uses, new words first.
      Descriptions list features in the order person, case, number, gender, tense, mood,
      voice (e.g. "3rd person plural present", "nominative singular"); the studio uses
      the same order.
- [ ] **Distractor tiles** are near misses: other forms of the same word that differ
      in one or two features (case, number, person), never random words.

## 4. Language pack

- [ ] **Icon**: an SVG using `currentColor`. **Enforced.**
- [ ] **Catalogue entry**: name, native name, sort order, and a `[[text]]` entry for
      each target text with title, subtitle, icon, source and url. **Enforced** for
      the curriculum's own text.
- [ ] **Input**: tiles by default (`default_mode = "tiles"`), an in-app keyboard
      (`[input.keyboard]`), and normalisation folds for answers. **Enforced** (keyboard).
      Where learners may want to write the native script and answers are romanised, add
      `[input.script_keyboard]` with a `to_roman` table (Sanskrit: Devanāgarī → IAST);
      the app converts before grading.
- [ ] **Script or pronunciation lessons** (`[[script]]`): letters with their sounds, in
      groups, interleaved early in the path (the first before lesson 1). For scripts,
      drills go both ways (glyph↔romanisation); for romanised languages, sound→letter.
      **Enforced** (at least one, before lesson 1).
- [ ] **Teaching script**: where the language has its own script, set
      `[input] display_script = true`. The app then shows words, tables, tiles and
      prompts in the native script, with romanisation beneath as a help only. All script
      lessons, including clusters and whole-word reading, come before lesson 1.

## 5. Checks and review

- [ ] **Deterministic verification**: every generated form must re-analyse to the
      intended lemma and features; failures never become items. No AI at runtime; any
      AI-drafted text is a proposal, verified and scholar-reviewed at build time.
- [ ] **Scholar review** in Colophon for everything generated: items, glosses and
      explanations.
- [ ] **Generic app features need no per-language code**: the path with unlocks,
      spaced repetition, offline caching, teaching screens and script drills all run
      from the data above. If a new language needs app code, that's a bug in the spec.

## 6. Shipping

- [ ] `report.md` reviewed (coverage, flagged items, vocabulary).
- [ ] Seed SQL regenerated (`seed-sql`) and loaded into Supabase.
- [ ] The language appears in the app without a new APK.
