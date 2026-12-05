# How a Bahussuta course teaches someone to read a text

This is the reasoning behind the course design, using the Pāli course for the Majjhima
Nikāya (MN) as the worked example. The mechanisms are generic: every language course is
built the same way (see [course-spec.md](course-spec.md)). Where something is a guess
rather than an established result, it says so.

## The goal

The learner's goal is narrow and measurable: **read this text**. Not "know Pāli" in
general, but read the 152 suttas of the Majjhima, with a dictionary for the rare words.
Every design choice is judged by whether it moves the learner towards that, and the
course reports progress in the text's own terms: how much of the MN the learner can read.

## Phase one: grammar and core vocabulary (32 lessons)

Lesson order follows Lily de Silva's *Pali Primer* (order only; the explanations are our
own). Each lesson runs **teach → learn words → practise**:

1. **Teach before testing.** A short explanation and a paradigm table generated from the
   dictionary, so a learner is never tested on something they have not been shown.
2. **New words**: about ten nouns and verbs, two particles and three *reading words*
   (below), shown as flashcards and a matching round before any exercise.
3. **Exercises**: about 30 sentences each way (Pāli→English and English→Pāli), plus
   "produce the form" and "parse the form" drills for the forms the sentences used.

### Why frequency first

Word frequencies in real texts are extremely skewed (Zipf's law): a few hundred lemmas
make up most of the running words. So the course teaches the MN's **most frequent
lemmas first**, counting every form of a word together (*gacchati*, *gantvā*, *gata* and
*agamāsi* all count for "go"). The reading coverage table in
`ingest/items/pali/desilva-mn/report.md` shows the effect after each lesson: the share of
the MN's running words the learner can read rises fastest early, which is when
motivation is most fragile.

A word is only taught in a lesson whose grammar lets the learner meet it in forms the
text actually uses. Every word form in an exercise occurs in the MN (the build fails
otherwise), so learners never practise forms they will not meet.

### Why every exercise mixes old and new words

From lesson 2 on, every sentence uses at least one word from the current lesson **and**
at least one from an earlier lesson (`check` enforces this). The earlier words are the
ones practised least so far across the course, so the whole vocabulary keeps coming
back. This is *interleaving* and *spaced retrieval*: recalling a word after a delay, in
a new combination, is what moves it into long-term memory, while blocked practice of
one lesson's words feels fluent but fades. The app adds spaced repetition (SM-2) on top,
mixing due items from earlier lessons into each session.

### Why both directions and grammar drills

Pāli→English is the skill the goal needs (reading). English→Pāli is included because
producing a form forces attention to its ending, which is exactly what reading
inflected Pāli depends on. The drills isolate the endings: "produce *gacchati* in the
3rd person plural aorist" and "what is *gacchiṃsu*?". Distractor tiles are near misses
(the same word in a neighbouring case or person), so a correct answer means the learner
read the ending, not that they eliminated nonsense.

### Reading words: the text's commonest words, early

Following de Silva strictly would hold back the words a Majjhima reader meets most:
*bhikkhu* is an u-stem (lesson 27), *so / taṃ / te* and *ahaṃ* are pronouns (lessons
31–32), *hoti* "is" never fits a sentence template. With strict order, after ten lessons
a learner could read almost no real MN sentence. So each lesson also adds three
**reading words** for recognition only: flashcards and reading, not drilled exercises.
They are chosen greedily: the word that would make the most nearly-readable MN sentences
readable comes first (weighted by how often each sentence recurs). In practice the first
picks are *ta* "that", *bhavant* "sir", *ima* "this", *bhikkhave* "monks", *hoti* "is",
*bhikkhu*, *bhagavant* "the Blessed One"… The grammar lessons still teach these words'
paradigms in de Silva's order later; the reading words just let the learner recognise
them first. This is the one place the course departs from the primer's order, and it is
the change that makes phase two possible early: readable MN sentences after lesson 9
went from 1 to 73.

## Phase two: reading the real text

Exercises only ever show sentences we built. Phase two shows **the MN itself**.

### Readable extracts after every lesson

After each lesson the engine scans every sentence (segment) of the MN and offers the
ones that have just become readable. A segment is readable when:

- every word has a dictionary analysis (no unanalysed compounds or sandhi);
- at least **90%** of its words are *known*: the word was taught **and** its form uses
  only grammar taught so far (the ablative isn't "known" before lesson 4, the aorist
  before lesson 17);
- at most **2** words are not known; the reader shows those with a gloss and their
  grammar;
- it has at least 4 words (and at most 30).

Repeated wordings are offered once, with how often they occur ("this sentence appears 12
times in the Majjhima"). Among the newly readable sentences the engine prefers ones that
use the lesson's new words, longer ones, and ones that recur, at most two per sutta.

Why these thresholds: research on reading in a second language (Hu & Nation 2000;
Schmitt, Jiang & Grabe 2011) finds that comprehension without help needs roughly 95–98%
of running words known, and falls off below that. Our extracts are not unassisted: the
up-to-10% of unknown words are glossed inline, with their grammar, so the learner meets
no word they have no help with. The sentences are short, so "2 unknown words" is never
a wall. These numbers come from modern-language research on English
readers; whether they transfer to a classical language read slowly, with a grammar in
hand, is an open question (see below). They are curriculum settings
(`[reading]` in the curriculum), not code, so they can be tuned.

### Reading stages after the last lesson

After lesson 32 come twelve reading stages. Their order follows Gair and Karunatillake's
*New Pali Course*: we computed which grammar each chapter's readings first use
(`sangiti-ingest pali-profile`), and unlock it at the matching stage (for example the
imperfect at stage 9, the conditional at stage 11). Each stage:

- adds about 15 **reading words** chosen greedily for what they unlock: the word that
  makes the most nearly-readable passages readable comes first. This is frequency-first
  again, but measured in passages gained rather than raw counts;
- offers longer passages: one segment at first, five consecutive segments by the end,
  with the gloss allowance growing from 2 to 6 words;
- has a theme (questions, lists, relative clauses, narrative, similes…) and prefers
  passages that show it, using marker words such as *seyyathāpi* for similes.

The stage themes and texts are ours; only the stage order comes from the New Pali Course.

### What the learner does with an extract

Read it, tap only the words they can't decode (each shows its dictionary form, gloss and
grammar), and then check their understanding against Bhikkhu Sujato's translation on
SuttaCentral via the extract's link. Words marked as taught in the current lesson are
highlighted, so the learner sees the lesson pay off in the real text. This is the
"I'm learning to read the actual text" moment that keeps people going.

## The coverage metric

Each lesson and stage records:

- **running words readable**: the share of all word tokens in the MN that the learner
  knows (lemma and grammar);
- **readable sentences**: how many distinct MN sentences pass the extract rule above.

The app shows these on the path ("You can read 41% of the Majjhima's words and 1,240 of
its sentences"). It is the honest version of a progress bar: it only moves when the
learner can read more of the text.

## How we will know it works

The design rests on claims we can test once people use it:

| Claim | Measure |
| --- | --- |
| Mixed exercises keep old words alive | SRS recall rate for words from lessons ≥ 5 back, compared with the current lesson's words |
| Teaching before testing helps | First-attempt accuracy on a lesson's first ten exercises |
| Extracts are actually readable at the threshold | Taps per extract (gloss lookups) and self-rated comprehension after the SuttaCentral check; if most learners tap more than the two glossed words, the threshold is too lax |
| Coverage predicts reading ability | Correlate coverage with success on unseen MN passages at the same threshold |
| The course is finishable | Lesson completion and drop-off per lesson |

All of these can be logged on the device; anything sent off it needs opt-in and must
follow the brief's minimum-data rule.

## Weak spots and open questions

- **Ambiguity.** A token counts as known if *any* of its analyses is known. Pāli is
  highly syncretic (65% of MN tokens have more than one possible lemma or form), so
  coverage is an upper bound: a learner may "know" *dhammā* as nominative plural when
  here it is ablative singular. A disambiguated corpus (e.g. DPD's sutta-level
  analyses, if licensed) would fix this.
- **Compounds and sandhi.** Segments containing a word the analyser can't split are
  never offered. That excludes many of the MN's richest sentences and biases extracts
  towards simple ones. Better compound splitting is the biggest single gain available.
- **Glosses are dictionary senses, picked without context.** The reader shows one DPD
  meaning per word, which is not always the sense in that sutta, and for a homograph it
  can pick the wrong word altogether (*sutan*ti glossed "son" where it is "heard";
  *channo* "please" where it is the monk Channa). The commonest words have reviewed
  glosses in the curriculum's `[glosses]` table; the rest need scholar review per
  passage, which the studio doesn't support yet.
- **Reading words are recognised before their grammar is taught.** A learner meets
  *bhikkhūnaṃ* as "of the monks" before the u-stem lesson; the reader shows the
  grammar on tap, but this is recognition, not mastery.
- **Sentence-level English is generated.** Exercise English comes from templates and a
  small English inflector. It is reviewed, but it will sometimes read stiffly
  ("Having seen the world, the monk lives.").
- **Thresholds are borrowed.** The 90% / 2-word rule comes from modern-language
  research; the right numbers for a classical text read with a grammar are unknown.
- **Particles are only taught as flashcards.** The 64 commonest particles (*ca*, *na*,
  *ti*, *kho*…) are introduced two per lesson but not drilled in sentences, because the
  templates don't yet place them; reading is where they get practised.
- **Relative clauses and compounds** are left to the reading stages; De Silva covers
  them only briefly and the sentence engine can't generate them yet.
- **No listening or speaking.** Pāli is read aloud in chanting traditions; audio would
  help memory but is out of scope for now.
