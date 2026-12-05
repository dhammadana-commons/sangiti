# What every language course needs

A course is a language pack (`ingest/languages/<id>.toml`) plus one curriculum per target
text (`ingest/curricula/*.toml`) and its build output (`ingest/items/<lang>/<course>/`).
Use this list when adding a language or a text. Items marked **enforced** make
`sangiti-ingest check` (and `seed-sql`, which runs the same checks) fail; items marked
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
- [ ] **No form that is really another word**: a generated form also spelt like an
      unrelated indeclinable (Pāli optative *ve* / particle *ve* "indeed") or like a
      form of an unrelated noun or verb (*munī*: aorist of *munāti*, or plural of *muni*
      "sage") is rejected, since a learner would read it as the other word.
      **Enforced** (the sentence is never proposed).
- [ ] **Sentences that make sense**: templates are filled only with words that fit
      their roles. Nouns carry `animacy` (animate / inanimate) and verbs may carry
      `select_subject` / `select_object` (`"animacy=animate"`); the engine reads subject
      and object roles off the template (nominative or vocative = subject of an active
      verb; with a passive participle the instrumental is the doer, the agreeing noun
      the thing done; accusative = object of its `object_of` verb). Vocatives require
      `animacy = "animate"`. Pāli tags are derived from DPD, never hand-drawn by a
      model: `family_set` (people, animals, gods, agent nouns…) or the head noun of the
      first English glosses; transitive verbs (DPD `trans`) want living subjects, and so
      does any verb whose nominative companions in the text plus DPD's canon-wide
      example sentences are at least 70% animate (4+ cases). A curriculum's reviewed
      `[meta]` overrides any tag. **Enforced** in generation.
- [ ] **Practice sentences are labelled**: a sentence made from a template is shown as a
      "Practice sentence"; an exercise on a quotation of the text carries its reference
      (`verification.citation`, e.g. "Dhp 120 (pāpavaggo)" or "mn10:3.1") and the app
      shows it as real Pāli with a link. Learners always know which is which.
- [ ] **Real sentences in phase one**: `[reading] examples_per_lesson` mixes a
      dictionary's example sentences from the target text (Pāli: DPD's examples) into
      the first lesson after which every word in them is taught (at most one glossed),
      as gloss / parse / cloze / decode items; every form must occur in the target text.
      `phase_one_exercises` adds gloss / parse / cloze items on each lesson's own
      extracts, so its reading words (*ta* "that", *bhikkhu*…) are drilled when they are
      introduced, not only shown as flashcards.
- [ ] **Cumulative vocabulary**: from lesson 2 on, every sentence exercise uses at
      least one new word and at least one word from an earlier lesson, so all vocabulary
      learnt keeps being practised. Earlier words are drawn least-practised first across
      the whole course, and earlier lessons' templates keep coming back. **Enforced**: a
      lesson fails `check` when fewer than 8 of its sentences (or all of them, if it has
      fewer) mix new and earlier words.
- [ ] **Word forms of one verb belong to it**: absolutives, infinitives, participles and
      past tenses that a dictionary lists as headwords of their own are folded into their
      verb (frequency counts the whole root; lessons teach them as forms of it).
- [ ] **Pure grammar drills**: each lesson adds "produce the form" (`grammar:produce`,
      headword + description → form) and "parse the form" (`grammar:parse`, form → choose
      the description) items for attested forms the lesson uses, new words first.
      Descriptions list features in the order person, case, number, gender, tense, mood,
      voice (e.g. "3rd person plural present", "nominative singular"); the studio uses
      the same order.
- [ ] **Distractor tiles** are near misses: other forms of the same word that differ
      in one or two features (case, number, person), never random words.

## 4. Reading the text (phase two)

Exercises use sentences we build; the reading phase shows the target text itself. Set it
up in the curriculum's `[reading]` table (`ingest/src/reading/`, rationale in
[pedagogy.md](pedagogy.md)):

- [ ] **Extracts after each lesson**: the engine offers the text's segments that have
      just become readable. A segment is readable when no word is unanalysable, at least
      `known_share` (default 90%) of its words are known (lemma taught **and** only taught
      grammar in its form), and at most `max_glossed` (default 2) are glossed. Repeated
      wordings are offered once, with their count.
- [ ] **Phase two is passage units, not a fixed number of stages.** After the last lesson,
      units continue until the learner can read `target_coverage` (default 0.9) of the
      text's running words, or `max_units` (default 150) is reached. **Enforced**: a course
      or bridge whose last unit is below its target must have used every allowed unit.
      - The first units may be configured stages (`[[reading.stage]]`), in the order of a
        graded reader where one exists (`[reading.order_source]`, order only, derived with
        `pali-profile` or equivalent): reading vocabulary that unlocks the most passages,
        newly unlocked grammar (`unlock = ["tense=cond"]`), longer passages (`segments`),
        and passages showing the stage's theme (`prefer`).
      - Generated units follow: each picks real passages that are nearly readable, where
        the missing words are the commonest in the text, and pre-teaches exactly those words
        (`unit_words`, default 25, of which `frequency_share_pct`, default 34%, are simply
        the commonest words still unknown). The passages are the unit's anchors.
- [ ] **Every unit teaches, then reads, then drills the passages.** Its notes and new
      words come first (flashcards and matching), then its passages in the reader, then
      exercises built on those passages (lesson `1000 + unit`, kind `reading`):
      `passage:decode` (the words' glosses in passage order, tiles), `passage:translate`
      (free translation, self-graded against the word-by-word decoding),
      `passage:parse`, `passage:gloss`, `passage:lemma` and `passage:cloze` (multiple
      choice). **Enforced**: each unit with passages has passage exercises, and every form
      in them is attested (the passage is the text itself; cloze distractors are other
      attested forms of the same word). Where a form is ambiguous out of context, the
      options hold only one of its readings and no other reading is a distractor.
      Earlier words keep coming back through spaced review, as in the lessons.
- [ ] **No AI on the source text.** Passage exercises are built deterministically from the
      analyser and the dictionary. Where a publisher asks that its text not be used for AI
      (SuttaCentral), no passage is ever sent to a language model, and its translations are
      only linked, never used as answers.
- [ ] **Coverage**: `report.md` and the `coverage` table record, after each lesson and
      unit, the share of the text's running words the learner can read (proper names count
      as known, as in lexical coverage research) and the number of readable segments. The
      app shows it on the path.
- [ ] **Verse texts**: a segment is one whole verse (`--verses` for bilara-data), not a
      half-line. Keep `known_share` at 0.9: a verse is short, so this already allows only
      one or two unknown words, and verse is harder than prose at the same coverage
      (metrical lengthening, elision, compressed syntax). A lexically dense text may need
      more reading words per lesson (`lesson_words`) and per stage (`new_words`) instead.
- [ ] **Link to a translation**: `url` with `{text}` and `{segment}` placeholders, so the
      learner can check their reading.
- [ ] **Source text in extracts**: extracts store the words of the passages they show.
      Only do this for a text whose licence allows redistribution (check `SOURCES.md`).

## 4a. More texts in the same language

- [ ] **Reuse the lesson sequence**: a curriculum for another text of a language that
      already has a course sets `extends = "<other>.toml"` and overrides only `id`,
      `title`, `target_text` and `text_name`. Tables merge key by key, anything else is
      replaced. Vocabulary, sentences and readings still come from the new text's own
      frequencies. Teaching text names the text with `{text_name}` / `{Text_name}`, so
      write explanations that hold for every text that inherits them (check a claim like
      "X is common in {text_name}" against each new text before inheriting it).
- [ ] **Bridge for graduates**: a learner who finished one course doesn't redo 32
      lessons for the next text. A bridge curriculum (`[bridge]`: prior course id, title
      and build directory) has no lessons of its own: it starts from everything the prior
      course taught and adds units of the new text's commonest unknown words (frequency
      first, homonyms counted together, no names or sandhi entries), each followed by
      readings and passage exercises, then generated passage units up to the coverage
      target like a full course. It is built and seeded like a course and shown in the app as a second
      choice for the text. **Enforced**: a bridge must have reading units.
- [ ] **Coverage first**: check the new text's lemmatisation share before building
      (`SOURCES.md`, "Pāli canon coverage"); below about 95%, fix the unknown forms first.

## 5. Language pack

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

## 5a. Languages without inflection (Chinese, Tibetan)

The engine was built for inflected languages. These generic extension points cover
languages whose words don't change form; use them rather than per-language code:

- [ ] **Word spacing**: the orthography's `sentence()` / `join_words()` write generated
      sentences and phrases without spaces where the script has none. Tiles are always the
      sentence's slot forms, never the sentence split on spaces.
- [ ] **Function words taught with their construction**: a `[[lesson.vocab]]` rule with
      `words = ["無", "不"]` teaches those named words in that lesson (most frequent first),
      so a negative is learnt in the negation lesson, not wherever its frequency puts it.
      Content words still follow frequency. `classes` may be left out (any class).
- [ ] **Constructions as literals**: a template `literal` may be a word of any part of
      speech (無 "there is no", 是 "this"), not only a particle.
- [ ] **English without articles**: `bare = true` on a noun slot renders it without "the"
      ("there is no form").
- [ ] **Usage tables instead of paradigms**: `[[lesson.table]]` with `kind = "usage"` and
      `example = "<word>"` shows the text's commonest phrases containing the word, each
      with a word-by-word gloss (`after`, `before`, `limit` set the window and length).
      This meets the "at least one table" rule.
- [ ] **Pure grammar drills** are skipped automatically when words have no features;
      **distractor tiles** fall back to other taught words of the same part of speech.
- [ ] **Pairing checks** count noun and verb in the same segment when nouns have no case.
- [ ] **Reading aid**: a lemma's `meta.reading` (pinyin, Wylie) is shown with new words.
- [ ] **Sentences that make sense**: with no case or agreement to filter combinations,
      give words semantic classes in the lexicon (`meta`, e.g. `affliction = "yes"`, verbs
      `takes = "goal"`) and select them in slots with `require_meta`. Without this, small
      vocabularies produce nonsense such as "the ear is precisely the path".
- [ ] **English verb form**: `english_form = "base"` or `"ing"` on a verb slot when the
      template supplies the auxiliary ("does not {V}").
- [ ] **Particles as forms (Tibetan)**: where a language marks roles with particles that
      change spelling after the word they follow, the adapter folds word + particle into
      one form with a `case` (or `mood`) feature, and generates the spellings by rule
      (`lang/tibetan.rs`: noun + case particle, verb + statement ending -o, verb + ཅིག).
      Report how many corpus spellings the rules predict (Tibetan: 98.8%).
- [ ] **Reviewed word facts**: a curriculum's `[meta]` table (citation form or headword →
      `{ key = "value" }`) adds facts no source gives, such as `being = "yes"` or a verb's
      `obj_thing = "yes"`, for `require_meta` in slots and vocabulary rules. `[glosses]` and
      `[meta]` keys may be a headword (`"མི་√neg"`) to tell homographs apart.
- [ ] **Native-script items**: `[input] native_items = true` when items are stored in the
      script (Tibetan, Chinese) rather than romanised. The aid comes from
      `[input.romanise]` (longest match; keys may be several characters), which `seed-sql`
      merges with a generated `romanise.json` from the course's build when there is one.
- [ ] **Named function words are reserved**: a word listed in any lesson's `words` is never
      picked earlier by frequency.
- [ ] **Signs that carry meaning**: script letters may have a `meaning`, drilled with
      `drill = ["glyph->meaning", "meaning->glyph"]` (Chinese radicals and characters).
- [ ] **Small texts give few exercises**: a 260-character text can't yield 30 sensible
      sentences per direction in its first lessons. Accept the warning rather than widen
      the templates into nonsense.

## 6. Checks and review

- [ ] **Deterministic verification**: every generated form must re-analyse to the
      intended lemma and features; failures never become items. No AI at runtime; any
      AI-drafted text is a proposal, verified and scholar-reviewed at build time.
- [ ] **Scholar review** in Saṅgīti for everything generated: items, glosses and
      explanations. Scholars can also edit lessons directly in the studio's lesson
      builder (sections, word lists, tables, new exercises from templates); their edits
      are attributed, versioned and kept when the course is re-seeded.
- [ ] **Generic app features need no per-language code**: the path with unlocks,
      spaced repetition, offline caching, teaching screens and script drills all run
      from the data above. If a new language needs app code, that's a bug in the spec.

## 7. Shipping

- [ ] `report.md` reviewed (coverage, flagged items, vocabulary).
- [ ] Seed SQL regenerated (`seed-sql`, includes readings when `readings.json` exists)
      and loaded into Supabase (migrations up to `0005_readings.sql` applied first).
- [ ] The language appears in the app without a new APK.
