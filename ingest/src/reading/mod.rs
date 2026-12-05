//! Reading extracts: real passages of the target text that a learner can read at their
//! current level, and the coverage numbers that go with them. Language-neutral.
//!
//! A learner's state after a lesson is (a) the lemmas taught so far and (b) the grammar
//! taught so far, as `key=value` pairs from the lessons' templates (case=gen, tense=aor,
//! form=abs, person=1st…). A token is **known** when one of its analyses has a known lemma
//! and only taught grammar; **glossable** when it has some analysis (the reader shows the
//! gloss and the grammar); **opaque** when the analyser has none (compounds, sandhi). A
//! segment is readable when it has no opaque tokens, at most `max_glossed` glossed ones, and
//! at least `known_share` of its tokens known.
//!
//! Phase one: after each lesson, the segments that have just become readable.
//! Phase two (`[[reading.stage]]`): stages after the last lesson that add reading
//! vocabulary, chosen greedily to unlock the most passages, and longer passages.

use crate::curriculum::{bind, Curriculum, OrderSource};
use crate::freq::CorpusStats;
use crate::generate::{bindings, describe, variables};
use crate::model::Analysis;
use crate::morph::Morphology;
use crate::text::{Corpus, Orthography};
use crate::vocab::LessonVocab;
use serde::{Deserialize, Serialize};

mod units;
pub use units::UNIT_LESSON_BASE;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Grammar categories a learner has to have been taught to read a form.
pub const GRAMMAR_KEYS: &[&str] = &["case", "tense", "form", "person", "mood", "voice"];

fn d_share() -> f64 { 0.9 }
fn d_glossed() -> usize { 2 }
fn d_min() -> usize { 5 }
fn d_max() -> usize { 40 }
fn d_per() -> usize { 6 }
fn d_words() -> usize { 15 }
fn d_segs() -> usize { 1 }

/// `[reading]` in a curriculum.
#[derive(Debug, Deserialize, Clone)]
pub struct ReadingSpec {
    /// Share of a passage's tokens that must be known (the rest are glossed).
    #[serde(default = "d_share")]
    pub known_share: f64,
    /// Most tokens a phase-one extract may gloss.
    #[serde(default = "d_glossed")]
    pub max_glossed: usize,
    #[serde(default = "d_min")]
    pub min_tokens: usize,
    #[serde(default = "d_max")]
    pub max_tokens: usize,
    /// Extracts offered after each lesson.
    #[serde(default = "d_per")]
    pub per_lesson: usize,
    /// Reading words added to each lesson for recognition (see `greedy_words`).
    #[serde(default)]
    pub lesson_words: usize,
    /// Link for a segment: `{text}` and `{segment}` are replaced.
    #[serde(default)]
    pub url: String,
    /// Where the phase-two stage order comes from (order only, like `[order_source]`).
    #[serde(default)]
    pub order_source: Option<OrderSource>,
    #[serde(default)]
    pub stage: Vec<ReadingStage>,
    /// Phase two keeps adding passage units after the configured stages until the learner
    /// can read this share of the text's running words (or `max_units` is reached).
    #[serde(default = "d_target")]
    pub target_coverage: f64,
    /// Most phase-two units in all (configured stages plus generated ones).
    #[serde(default = "d_max_units")]
    pub max_units: usize,
    /// Words a generated unit pre-teaches (about; a unit's passages decide the exact set).
    #[serde(default = "d_unit_words")]
    pub unit_words: usize,
    /// Anchor passages a generated unit is built on.
    #[serde(default = "d_unit_passages")]
    pub unit_passages: usize,
    /// Share (percent) of a generated unit's words taken by frequency alone rather than from
    /// its anchor passages.
    #[serde(default = "d_freq_share")]
    pub frequency_share_pct: usize,
    /// Exercises on the real passages of each phase-two unit (see `units.rs`).
    #[serde(default = "d_true")]
    pub exercises: bool,
    /// Dictionary example sentences (real quotations of the text, with their reference)
    /// mixed into each phase-one lesson once every word in them is taught: at most this
    /// many per lesson. 0 = none.
    #[serde(default)]
    pub examples_per_lesson: usize,
    /// Exercises (gloss, parse, cloze) on each phase-one lesson's own extracts, so its
    /// reading words are practised, not only shown. 0 = none.
    #[serde(default)]
    pub phase_one_exercises: usize,
}

/// A dictionary's example sentence quoted from the target text (Pāli: DPD's examples),
/// with its reference. Phase-one lessons mix a few in once every word in them is taught.
#[derive(Debug, Clone)]
pub struct Example {
    /// SuttaCentral collection and number within it (`mn`, `91`; `dhp`, `408`).
    pub collection: String,
    pub number: String,
    /// Reference as learners see it ("MN 91", "Dhp 408").
    pub citation: String,
    /// The dictionary's name for the sutta or chapter, when it gives one.
    pub work: String,
    /// Normalised text, as the corpus is.
    pub text: String,
    /// The quotation as the dictionary prints it.
    pub display: String,
    /// The dictionary it was taken from.
    pub source: String,
}

/// How a collection is cited ("mn" -> "MN", "dhp" -> "Dhp").
pub fn collection_label(c: &str) -> String {
    match c {
        "mn" | "dn" | "sn" | "an" => c.to_uppercase(),
        "iti" => "Iti".into(),
        "snp" => "Snp".into(),
        "thag" => "Thag".into(),
        "thig" => "Thig".into(),
        _ => crate::english::capitalise(c),
    }
}

fn d_target() -> f64 { 0.9 }
fn d_max_units() -> usize { 150 }
fn d_unit_words() -> usize { 25 }
fn d_unit_passages() -> usize { 6 }
fn d_true() -> bool { true }
fn d_freq_share() -> usize { 34 }

/// A short path into this text for a learner who finished another course of the same
/// language (`prior`): no grammar lessons, only the words of this text that the prior
/// course didn't teach, in units that each unlock the most passages, with readings.
/// Built as a curriculum of its own whose reading stages are the units.
#[derive(Debug, Deserialize, Clone)]
pub struct BridgeSpec {
    /// Id and title of the course whose graduates this serves.
    pub prior: String,
    pub prior_title: String,
    /// That course's build output (vocabulary.csv, readings.json), relative to this file.
    pub prior_items: String,
    #[serde(default = "d_units")]
    pub units: usize,
    #[serde(default = "d_words")]
    pub new_words: usize,
    #[serde(default = "d_per")]
    pub passages: usize,
    /// Lemma ids the prior course teaches (filled in by `Curriculum::load`).
    #[serde(skip)]
    pub known: Vec<String>,
    /// `prior_items` resolved (filled in by `Curriculum::load`).
    #[serde(skip)]
    pub prior_dir: std::path::PathBuf,
}

fn d_units() -> usize { 8 }

impl BridgeSpec {
    /// Read the lemma ids a graduate of the prior course knows: its lesson vocabulary,
    /// its reading words and its reading stages' words.
    pub fn load_known(&mut self, dir: &std::path::Path) -> anyhow::Result<()> {
        use anyhow::Context;
        self.prior_dir = dir.to_path_buf();
        let vocab = std::fs::read_to_string(dir.join("vocabulary.csv")).with_context(|| format!("reading {}/vocabulary.csv", dir.display()))?;
        let mut rdr = csv::Reader::from_reader(vocab.trim_start_matches('\u{feff}').as_bytes());
        let col = rdr.headers()?.iter().position(|h| h == "lemma id").context("vocabulary.csv has no 'lemma id' column")?;
        for r in rdr.records() {
            self.known.push(r?[col].to_string());
        }
        let readings: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("readings.json")).with_context(|| format!("reading {}/readings.json", dir.display()))?)?;
        let words = readings["lesson_words"].as_object().into_iter().flat_map(|m| m.values()).chain(readings["stages"].as_array().into_iter().flatten().map(|s| &s["words"]));
        for list in words {
            for w in list.as_array().into_iter().flatten() {
                if let Some(id) = w["lemma"].as_str() {
                    self.known.push(id.to_string());
                }
            }
        }
        if self.known.is_empty() {
            anyhow::bail!("{}: prior course teaches no words", dir.display());
        }
        Ok(())
    }

    /// The units as reading stages: single sentences first, two-segment passages later.
    pub fn stages(&self, text_name: &str) -> Vec<ReadingStage> {
        (1..=self.units)
            .map(|n| {
                let explain = if n == 1 {
                    format!("You have finished {} and know its grammar and words. {} uses most of them, plus words of its own. Each unit here teaches the {} words of {} that open up the most passages you can now read, then gives you those passages.\n\nRead each passage before tapping a word. New words are marked; tap one to see its meaning and grammar.", self.prior_title, crate::english::capitalise(text_name), self.new_words, text_name)
                } else {
                    format!("{} more words of {}, chosen for the passages they open up.", self.new_words, text_name)
                };
                ReadingStage {
                    number: n as u32,
                    title: format!("New words {n}"),
                    explain,
                    follows: None,
                    new_words: self.new_words,
                    unlock: Vec::new(),
                    segments: if 2 * n > self.units { 2 } else { 1 },
                    max_glossed: None,
                    known_share: None,
                    passages: self.passages,
                    prefer: Vec::new(),
                    pick: Some("frequency".into()),
                }
            })
            .collect()
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct ReadingStage {
    pub number: u32,
    pub title: String,
    /// Teaching text for the stage (original wording, reviewed like lesson explanations).
    #[serde(default)]
    pub explain: String,
    /// Chapter of the order source this stage follows.
    #[serde(default)]
    pub follows: Option<String>,
    /// Reading vocabulary added: the words that unlock the most passages.
    #[serde(default = "d_words")]
    pub new_words: usize,
    /// Grammar newly treated as known, `key=value` (e.g. "tense=cond").
    #[serde(default)]
    pub unlock: Vec<String>,
    /// Consecutive segments per passage.
    #[serde(default = "d_segs")]
    pub segments: usize,
    #[serde(default)]
    pub max_glossed: Option<usize>,
    #[serde(default)]
    pub known_share: Option<f64>,
    #[serde(default = "d_per")]
    pub passages: usize,
    /// Word forms that mark the stage's theme (e.g. "seyyathāpi" for similes): passages
    /// containing one are chosen first.
    #[serde(default)]
    pub prefer: Vec<String>,
    /// How new words are chosen: "unlock" (default; the words that open the most
    /// near-readable passages) or "frequency" (the commonest words of the text not yet
    /// known, counting all homonyms of a headword together).
    #[serde(default)]
    pub pick: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Piece {
    /// Text as shown (with its punctuation).
    pub text: String,
    /// The word read, normalised; empty for punctuation.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub form: String,
    /// known | gloss | name | none (punctuation)
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lemma: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headword: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gloss: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub grammar: String,
    /// Every dictionary sense this spelling can have (all its readings' glosses, main
    /// reading first), when there is more than one: the engine can't pick by context.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub senses: Vec<String>,
    /// Taught in the lesson or stage this extract belongs to.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub new: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Extract {
    pub id: String,
    pub phase: u32,
    /// Lesson (phase one) or stage (phase two) after which it unlocks.
    pub unit: u32,
    pub position: u32,
    pub segments: Vec<String>,
    pub citation: String,
    pub url: String,
    pub pieces: Vec<Piece>,
    pub tokens: usize,
    pub known: usize,
    pub glossed: usize,
    /// How many times this exact wording occurs in the target text.
    pub occurrences: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Coverage {
    pub phase: u32,
    pub unit: u32,
    pub lemmas_known: usize,
    /// Share of all running words in the target text the learner can read.
    pub token_share: f64,
    /// Distinct segments (sentences) readable under the extract rules.
    pub readable_segments: usize,
    pub segments: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct StageOut {
    pub number: u32,
    pub title: String,
    pub explain: String,
    pub follows: Option<String>,
    pub words: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Readings {
    /// Reading words added to each lesson (recognition only), by lesson number.
    pub lesson_words: BTreeMap<u32, Vec<serde_json::Value>>,
    pub extracts: Vec<Extract>,
    pub coverage: Vec<Coverage>,
    pub stages: Vec<StageOut>,
    /// Exercises on phase-two passages (written to items.jsonl, not readings.json).
    #[serde(skip)]
    pub exercises: Vec<crate::generate::Item>,
}

struct Tok {
    form: String,
    analyses: Vec<Analysis>,
    /// Its likeliest reading is a proper name (ānandena: Ānanda, not "joy").
    name: bool,
}

struct Seg {
    idx: usize,
    toks: Vec<Tok>,
    opaque: bool,
}

struct State {
    lemmas: HashSet<usize>,
    grammar: HashSet<(String, String)>,
    /// Homonyms (DPD's dhamma 1.01, 1.02…): learning the word means knowing all of them,
    /// since a reader can't tell them apart by form.
    groups: HashMap<String, Vec<usize>>,
}

impl State {
    fn learn(&mut self, l: usize, morph: &dyn Morphology) {
        let x = &morph.lemmas()[l];
        let g = self.groups.get(&x.citation).cloned().unwrap_or_else(|| vec![l]);
        self.lemmas.extend(g);
        self.lemmas.insert(l);
    }
    fn knows(&self, a: &Analysis, _morph: &dyn Morphology) -> bool {
        self.lemmas.contains(&a.lemma) && self.grammar_ok(a)
    }

    /// The reading's grammar has been taught (whatever its word).
    fn grammar_ok(&self, a: &Analysis) -> bool {
        match &a.features {
            None => true,
            Some(f) => f.iter().filter(|(k, _)| GRAMMAR_KEYS.contains(&k.as_str())).all(|(k, v)| self.grammar.contains(&(k.clone(), v.clone()))),
        }
    }
}

/// Grammar taught by a lesson's templates: every key=value a slot asks for, with `$person`
/// variables expanded; agreeing slots take the case of the noun they agree with.
fn lesson_grammar(lesson: &crate::curriculum::Lesson) -> HashSet<(String, String)> {
    let mut out = HashSet::new();
    for t in &lesson.template {
        for b in bindings(&variables(t)) {
            for s in &t.slots {
                let mut f = bind(&s.features, &b);
                if let Some(head) = s.agree.as_deref().and_then(|h| t.slots.iter().find(|x| x.name == h)) {
                    if let Some(c) = bind(&head.features, &b).get("case") {
                        f.insert("case".into(), c.clone());
                    }
                }
                for (k, v) in f {
                    if GRAMMAR_KEYS.contains(&k.as_str()) {
                        out.insert((k, v));
                    }
                }
            }
        }
    }
    out
}

fn analyse_token(tok: &str, orth: &dyn Orthography, morph: &dyn Morphology) -> Vec<Analysis> {
    let a = morph.analyse(tok);
    if !a.is_empty() {
        return a.to_vec();
    }
    for c in orth.unsandhi(tok) {
        let a = morph.analyse(&c);
        if !a.is_empty() {
            return a.to_vec();
        }
    }
    Vec::new()
}

/// Best reading of a token for display: a known one if any, else the most frequent lemma's.
fn best<'a>(t: &'a Tok, st: &State, morph: &dyn Morphology, stats: &CorpusStats) -> Option<&'a Analysis> {
    // Different words by frequency; homonyms of one word (same citation form) by DPD's
    // numbering, which puts the main sense first (samaya 1.1 "time", not 2.1 "learning";
    // udaka 1.1 "water", not 1.2 "living in water"). Their own counts are artefacts of
    // how a token's count is split between its readings.
    let lemmas = morph.lemmas();
    let word_count = |l: usize| st.groups.get(&lemmas[l].citation).map(|g| g.iter().map(|&x| stats.lemma_count[x]).sum::<f64>()).unwrap_or(stats.lemma_count[l]);
    let key = |a: &&Analysis| (st.knows(a, morph), a.features.is_some(), (word_count(a.lemma) * 10.0) as i64, std::cmp::Reverse(lemmas[a.lemma].headword.as_str()));
    t.analyses.iter().max_by_key(key)
}

fn status(t: &Tok, st: &State, morph: &dyn Morphology) -> u8 {
    // 0 known, 1 glossable, 2 opaque, 3 a proper name (neither known nor glossed: the
    // reader marks it as a name, and it doesn't count towards the share known)
    if t.analyses.is_empty() {
        2
    } else if t.analyses.iter().all(|a| morph.lemmas()[a.lemma].is_name) || t.name {
        3
    } else if t.analyses.iter().any(|a| st.knows(a, morph)) {
        0
    } else {
        1
    }
}

pub fn build(
    c: &Curriculum,
    corpus: &dyn Corpus,
    orth: &dyn Orthography,
    morph: &dyn Morphology,
    stats: &CorpusStats,
    vocab: &[LessonVocab],
    examples: &[Example],
) -> Option<Readings> {
    let spec = c.reading.as_ref()?;
    let lemmas = morph.lemmas();
    let segs_src = corpus.segments();
    // Distinct wordings: repeated formulas are offered once, with their count.
    let mut first: HashMap<Vec<String>, usize> = HashMap::new();
    let mut occurrences: HashMap<usize, u32> = HashMap::new();
    let mut segs: Vec<Seg> = Vec::new();
    let mut seg_of_idx: HashMap<usize, usize> = HashMap::new();
    let mut all_tokens: Vec<(usize, usize)> = Vec::new(); // (seg idx, tok idx) for coverage
    for (i, s) in segs_src.iter().enumerate() {
        let words = orth.tokenise(&s.text);
        let toks: Vec<Tok> = words
            .iter()
            .map(|w| {
                let analyses = analyse_token(w, orth, morph);
                let name = analyses.iter().max_by(|a, b| stats.lemma_count[a.lemma].total_cmp(&stats.lemma_count[b.lemma])).map(|a| lemmas[a.lemma].is_name).unwrap_or(false);
                Tok { form: w.clone(), analyses, name }
            })
            .collect();
        let opaque = toks.iter().any(|t| t.analyses.is_empty());
        seg_of_idx.insert(i, segs.len());
        for k in 0..toks.len() {
            all_tokens.push((segs.len(), k));
        }
        match first.get(&words) {
            Some(&j) => *occurrences.entry(j).or_default() += 1,
            None => {
                first.insert(words, i);
                occurrences.insert(i, 1);
            }
        }
        segs.push(Seg { idx: i, toks, opaque });
    }
    let unique: Vec<usize> = { let mut u: Vec<usize> = first.values().copied().collect(); u.sort(); u };

    // Dictionary examples from this text: only quotations every word of which the
    // analyser reads and the text itself uses in that spelling (attested forms, as for
    // every exercise), linked to the segment they come from (or the start of the work).
    let mut ex_segs: Vec<Seg> = Vec::new();
    let mut ex_info: Vec<(&Example, String, String)> = Vec::new(); // (example, segment id, url)
    {
        let by_words: HashMap<&Vec<String>, usize> = first.iter().map(|(w, &i)| (w, i)).collect();
        let mut work_start: HashMap<String, usize> = HashMap::new();
        for (i, sg) in segs_src.iter().enumerate() {
            if let Some((t, _)) = sg.segment_id.split_once(':') {
                work_start.entry(t.to_string()).or_insert(i);
            }
        }
        for ex in examples {
            let words = orth.tokenise(&ex.text);
            if words.len() < spec.min_tokens || words.len() > spec.max_tokens.min(20) || words.iter().any(|w| !stats.form_count.contains_key(w)) {
                continue;
            }
            let Some(&home) = by_words.get(&words).or_else(|| work_start.get(&format!("{}{}", ex.collection, ex.number))) else { continue };
            let toks: Vec<Tok> = words
                .iter()
                .map(|w| {
                    let analyses = analyse_token(w, orth, morph);
                    let name = analyses.iter().max_by(|a, b| stats.lemma_count[a.lemma].total_cmp(&stats.lemma_count[b.lemma])).map(|a| lemmas[a.lemma].is_name).unwrap_or(false);
                    Tok { form: w.clone(), analyses, name }
                })
                .collect();
            if toks.iter().any(|t| t.analyses.is_empty()) {
                continue;
            }
            let sid = segs_src[home].segment_id.clone();
            let text_id = sid.split(':').next().unwrap_or(&sid).to_string();
            let url = spec.url.replace("{text}", &text_id).replace("{segment}", &sid);
            ex_segs.push(Seg { idx: usize::MAX, toks, opaque: false });
            ex_info.push((ex, sid, url));
        }
        eprintln!("dictionary examples from this text: {} of {} usable", ex_segs.len(), examples.len());
    }
    let mut ex_used: HashSet<usize> = HashSet::new();
    let mut ex_seen_text: HashSet<String> = HashSet::new();

    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, l) in lemmas.iter().enumerate() {
        if !l.meta.contains_key("not_a_word") {
            groups.entry(l.citation.clone()).or_default().push(i);
        }
    }
    let mut st = State { lemmas: HashSet::new(), grammar: HashSet::new(), groups };
    let mut assigned: HashSet<usize> = HashSet::new();
    let mut extracts = Vec::new();
    let mut coverage = Vec::new();

    let readable = |seg: &Seg, st: &State, max_glossed: usize, share: f64| -> bool {
        if seg.opaque || seg.toks.len() > spec.max_tokens {
            return false;
        }
        let mut known = 0;
        let mut gl = 0;
        for t in &seg.toks {
            match status(t, st, morph) {
                0 => known += 1,
                1 => gl += 1,
                3 => {}
                _ => return false,
            }
        }
        let n = known + gl;
        n >= spec.min_tokens && gl <= max_glossed && known as f64 >= share * n as f64
    };
    let measure = |st: &State, phase: u32, unit: u32| -> Coverage {
        // Proper names count as known, as in lexical coverage research (Nation 2006): the
        // reader marks them as names and a learner reads them as such.
        let known = all_tokens.iter().filter(|(s, k)| matches!(status(&segs[*s].toks[*k], st, morph), 0 | 3)).count();
        let r = unique.iter().filter(|&&i| readable(&segs[seg_of_idx[&i]], st, spec.max_glossed, spec.known_share)).count();
        Coverage {
            phase,
            unit,
            lemmas_known: st.lemmas.iter().map(|&l| morph.lemmas()[l].citation.as_str()).collect::<HashSet<_>>().len(),
            token_share: if all_tokens.is_empty() { 0.0 } else { known as f64 / all_tokens.len() as f64 },
            readable_segments: r,
            segments: unique.len(),
        }
    };
    let url = |seg: &str| {
        let text = seg.split(':').next().unwrap_or(seg);
        spec.url.replace("{text}", text).replace("{segment}", seg)
    };
    let make = |id: String, phase: u32, unit: u32, pos: u32, members: &[usize], st: &State, fresh: &HashSet<usize>| -> Extract {
        let mut pieces = Vec::new();
        let (mut n, mut known, mut gl) = (0, 0, 0);
        for &m in members {
            let seg = &segs[m];
            let text = &segs_src[seg.idx].text;
            // Show the edition's own spelling (capitals) when it lines up word for word.
            let shown_chunks: Vec<String> = match &segs_src[seg.idx].display {
                Some(d) if d.split_whitespace().count() == text.split_whitespace().count() => d.split_whitespace().map(str::to_string).collect(),
                _ => text.split_whitespace().map(str::to_string).collect(),
            };
            let mut k = 0;
            for (ci, chunk) in text.split_whitespace().enumerate() {
                let words = orth.tokenise(chunk);
                if words.is_empty() {
                    pieces.push(Piece { text: shown_chunks[ci].clone(), form: String::new(), status: "none".into(), lemma: None, headword: None, gloss: None, grammar: String::new(), senses: Vec::new(), new: false });
                    continue;
                }
                for (wi, w) in words.iter().enumerate() {
                    let t = &seg.toks[k];
                    k += 1;
                    n += 1;
                    let s = status(t, st, morph);
                    let a = best(t, st, morph, stats);
                    let label = match s {
                        3 => { n -= 1; "name" }
                        0 => { known += 1; "known" }
                        _ => { gl += 1; "gloss" }
                    };
                    let mut shown = if wi == 0 { shown_chunks[ci].clone() } else { String::new() };
                    if ci == 0 && wi == 0 && pieces.is_empty() {
                        shown = crate::english::capitalise(&shown);
                    }
                    pieces.push(Piece {
                        text: shown,
                        form: w.clone(),
                        status: label.into(),
                        lemma: a.map(|a| lemmas[a.lemma].id.clone()),
                        headword: a.map(|a| lemmas[a.lemma].citation.clone()),
                        gloss: a.and_then(|a| lemmas[a.lemma].glosses.first().cloned()),
                        grammar: a.and_then(|a| a.features.as_ref()).map(|f| describe(f, &lemmas[a.unwrap().lemma].inherent)).unwrap_or_default(),
                        senses: {
                            let v = senses(t, a, lemmas, false);
                            if v.len() > 1 { v } else { Vec::new() }
                        },
                        new: a.map(|a| fresh.contains(&a.lemma)).unwrap_or(false),
                    });
                }
            }
        }
        let first_id = &segs_src[segs[members[0]].idx].segment_id;
        let last_id = &segs_src[segs[*members.last().unwrap()].idx].segment_id;
        Extract {
            id,
            phase,
            unit,
            position: pos,
            segments: members.iter().map(|&m| segs_src[segs[m].idx].segment_id.clone()).collect(),
            citation: if members.len() > 1 { format!("{first_id}–{}", last_id.split(':').nth(1).unwrap_or("")) } else { first_id.clone() },
            url: url(first_id),
            pieces,
            tokens: n,
            known,
            glossed: gl,
            occurrences: occurrences.get(&segs[members[0]].idx).copied().unwrap_or(1),
        }
    };
    // Pick the best of the newly readable: most words from this unit, longer, more
    // often repeated in the text; at most two per work, so passages come from across it.
    // A single-work text (one Sanskrit poem) counts its chapters as works instead.
    let single_work = segs.iter().map(|s| &segs_src[s.idx].text_id).collect::<HashSet<_>>().len() == 1;
    let work_of = |m: usize| -> String {
        let s = &segs_src[segs[m].idx];
        if single_work {
            s.segment_id.split('.').next().unwrap_or(&s.segment_id).to_string()
        } else {
            s.text_id.clone()
        }
    };
    let choose = |cands: Vec<Vec<usize>>, n: usize, fresh: &HashSet<usize>, st: &State, prefer: &[String]| -> Vec<Vec<usize>> {
        let mut scored: Vec<(f64, Vec<usize>)> = cands
            .into_iter()
            .map(|m| {
                let toks: Vec<&Tok> = m.iter().flat_map(|&s| segs[s].toks.iter()).collect();
                let fresh_hits = toks.iter().filter(|t| best(t, st, morph, stats).map(|a| fresh.contains(&a.lemma)).unwrap_or(false)).count();
                let occ = occurrences.get(&segs[m[0]].idx).copied().unwrap_or(1) as f64;
                let len = toks.len().min(25) as f64;
                let theme = if toks.iter().any(|t| prefer.contains(&t.form)) { 50.0 } else { 0.0 };
                (theme + 3.0 * fresh_hits as f64 + len * 0.5 + occ.ln(), m)
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut per_work: HashMap<String, usize> = HashMap::new();
        let mut out = Vec::new();
        for (_, m) in scored {
            let work = work_of(m[0]);
            let w = per_work.entry(work).or_default();
            if *w >= 2 {
                continue;
            }
            *w += 1;
            out.push(m);
            if out.len() == n {
                break;
            }
        }
        out
    };

    let mut exercises = Vec::new();
    let forms = units::FormIndex::new(morph, stats);

    // ---------------------------------------------------------------- phase one
    let mut lesson_words: BTreeMap<u32, Vec<serde_json::Value>> = BTreeMap::new();
    let run_stages: Vec<ReadingStage> = match &c.bridge {
        // Bridge: start from everything the prior course taught (all its grammar, every
        // lesson and stage, and its words), then run the units as stages.
        Some(b) => {
            for lesson in &c.lesson {
                st.grammar.extend(lesson_grammar(lesson));
            }
            for u in spec.stage.iter().flat_map(|s| s.unlock.iter()) {
                if let Some((k, v)) = u.split_once('=') {
                    st.grammar.insert((k.trim().into(), v.trim().into()));
                }
            }
            let by_id: HashMap<&str, usize> = lemmas.iter().enumerate().map(|(i, l)| (l.id.as_str(), i)).collect();
            for id in &b.known {
                if let Some(&i) = by_id.get(id.as_str()) {
                    st.learn(i, morph);
                }
            }
            coverage.push(measure(&st, 2, 0));
            b.stages(c.text_name.as_deref().unwrap_or("this text"))
        }
        None => spec.stage.clone(),
    };
    for (lesson, v) in c.lesson.iter().zip(vocab).filter(|_| c.bridge.is_none()) {
        for &l in &v.new {
            st.learn(l, morph);
        }
        st.grammar.extend(lesson_grammar(lesson));
        let mut fresh: HashSet<usize> = v.new.iter().copied().collect();
        // Reading words: a few extra words per lesson, for recognition only (flashcards
        // and reading, not exercises), picked for the sentences they open up. This is how
        // the commonest words of the text (pronouns, "to be", bhikkhu…) arrive before the
        // grammar lesson that treats them in full.
        let extra = greedy_words(spec.lesson_words, spec.max_glossed, &mut st, &segs, &unique, &seg_of_idx, &occurrences, spec, morph, stats, &c.vocabulary);
        fresh.extend(extra.iter().copied());
        lesson_words.insert(lesson.number, extra.iter().map(|&i| word_json(i, morph, stats)).collect());
        let newly: Vec<Vec<usize>> = unique
            .iter()
            .map(|i| seg_of_idx[i])
            .filter(|s| !assigned.contains(s) && readable(&segs[*s], &st, spec.max_glossed, spec.known_share))
            .map(|s| vec![s])
            .collect();
        for m in &newly {
            assigned.insert(m[0]);
        }
        let mut lesson_extracts = Vec::new();
        for (p, m) in choose(newly, spec.per_lesson, &fresh, &st, &[]).into_iter().enumerate() {
            let id = format!("{}-r1-l{}-{}", c.id, lesson.number, segs_src[segs[m[0]].idx].segment_id);
            let e = make(id, 1, lesson.number, p as u32 + 1, &m, &st, &fresh);
            lesson_extracts.push((e.clone(), m.clone()));
            extracts.push(e);
        }
        // The lesson's reading words (ta "that", bhikkhu…) are drilled on the real
        // sentences they were picked to open up, not only shown as flashcards: a few
        // gloss / parse / cloze items on this lesson's extracts, its new words first.
        if spec.phase_one_exercises > 0 && !lesson_extracts.is_empty() {
            let ctx = units::Ctx { c, morph, stats, forms: &forms, st: &st, segs: &segs, fresh: &fresh };
            let mut items = units::exercises(&ctx, lesson.number, &format!("l{}-read", lesson.number), &lesson_extracts);
            items.retain(|it| matches!(it.template.as_str(), "passage:gloss" | "passage:parse" | "passage:cloze"));
            // Reading words first, then other new words.
            let extra_ids: HashSet<String> = extra.iter().map(|&i| lemmas[i].id.clone()).collect();
            items.sort_by_key(|it| !it.slots.iter().any(|s| extra_ids.contains(&s.lemma_id)));
            items.truncate(spec.phase_one_exercises);
            exercises.extend(items);
        }
        if spec.examples_per_lesson > 0 {
            let lesson_fresh: HashSet<usize> = v.new.iter().copied().collect();
            exercises.extend(example_exercises(c, lesson.number, spec.examples_per_lesson, &ex_segs, &ex_info, &mut ex_used, &mut ex_seen_text, &st, &lesson_fresh, &forms, orth, morph, stats));
        }
        coverage.push(measure(&st, 1, lesson.number));
    }

    // ---------------------------------------------------------------- phase two
    // The configured stages (Gair & Karunatillake order for Pāli, or a bridge's units),
    // then generated passage units until the learner reads `target_coverage` of the text.
    let mut stages = Vec::new();
    let mut share = coverage.last().map(|c: &Coverage| c.token_share).unwrap_or(0.0);
    let mut k = 0usize;
    loop {
        let stage = if k < run_stages.len() {
            run_stages[k].clone()
        } else if share < spec.target_coverage && k < spec.max_units {
            units::generated_stage(k as u32 + 1, spec, c.text_name.as_deref().unwrap_or("this text"), k == run_stages.len())
        } else {
            break;
        };
        k += 1;
        for u in &stage.unlock {
            if let Some((k, v)) = u.split_once('=') {
                st.grammar.insert((k.trim().into(), v.trim().into()));
            }
        }
        let max_gl = stage.max_glossed.unwrap_or(spec.max_glossed);
        let share_req = stage.known_share.unwrap_or(spec.known_share);
        // Reading vocabulary. "passages": the words missing from the nearly readable
        // passages whose missing words are commonest in the text (the passages become the
        // unit's anchors); "frequency": the commonest words not yet known; default
        // "unlock": the word that makes the most near-readable passages readable, ties to
        // the more frequent, recomputed after each pick.
        let mut anchors: Vec<Vec<usize>> = Vec::new();
        let fresh = match stage.pick.as_deref() {
            Some("frequency") => frequent_words(stage.new_words, &mut st, morph, stats, &c.vocabulary),
            Some("passages") => {
                // Most of the unit's words come from its anchor passages; the rest are the
                // commonest words still unknown, which often only occur in sentences that
                // are not yet readable for other reasons (they open them up for later units).
                let by_passage = stage.new_words - stage.new_words * spec.frequency_share_pct / 100;
                let (mut w, a) = passage_words(by_passage, &mut st, &segs, &unique, &seg_of_idx, &occurrences, &assigned, spec, morph, stats, &c.vocabulary);
                anchors = a.into_iter().map(|s| vec![s]).collect();
                let rest = stage.new_words.saturating_sub(w.len());
                w.extend(frequent_words(rest, &mut st, morph, stats, &c.vocabulary));
                w
            }
            _ => greedy_words(stage.new_words, max_gl, &mut st, &segs, &unique, &seg_of_idx, &occurrences, spec, morph, stats, &c.vocabulary),
        };
        if fresh.is_empty() {
            break; // nothing left to teach
        }
        let words = fresh.clone();
        stages.push(StageOut {
            number: stage.number,
            title: stage.title.clone(),
            explain: stage.explain.clone(),
            follows: stage.follows.clone(),
            words: words.iter().map(|&i| word_json(i, morph, stats)).collect(),
        });
        // Passages: the unit's anchors first, then runs of `segments` consecutive segments
        // of one work, all readable.
        let mut cands: Vec<Vec<usize>> = Vec::new();
        let n = stage.segments.max(1);
        for start in 0..segs.len() {
            let end = start + n;
            if end > segs.len() {
                break;
            }
            let work = &segs_src[segs[start].idx].text_id;
            if (start..end).any(|k| &segs_src[segs[k].idx].text_id != work) {
                continue;
            }
            if n == 1 && (!unique.contains(&segs[start].idx) || assigned.contains(&start)) {
                continue;
            }
            if (start..end).all(|k| readable(&segs[k], &st, max_gl, share_req) || (segs[k].toks.len() < spec.min_tokens && !segs[k].opaque && segs[k].toks.iter().all(|t| matches!(status(t, &st, morph), 0 | 3)))) {
                cands.push((start..end).collect());
            }
        }
        // Never offer the same opening segment twice across stages.
        cands.retain(|m| (!assigned.contains(&m[0]) || n > 1) && !anchors.iter().any(|a| a[0] == m[0]));
        let fresh: HashSet<usize> = fresh.into_iter().collect();
        anchors.retain(|m| readable(&segs[m[0]], &st, max_gl, share_req));
        let mut picked = choose(anchors, stage.passages, &fresh, &st, &stage.prefer);
        if picked.len() < stage.passages {
            picked.extend(choose(cands, stage.passages - picked.len(), &fresh, &st, &stage.prefer));
        }
        let mut unit_extracts = Vec::new();
        for (p, m) in picked.iter().enumerate() {
            assigned.insert(m[0]);
            let id = format!("{}-r2-s{}-{}", c.id, stage.number, segs_src[segs[m[0]].idx].segment_id);
            let e = make(id, 2, stage.number, p as u32 + 1, m, &st, &fresh);
            unit_extracts.push((e.clone(), m.clone()));
            extracts.push(e);
        }
        if spec.exercises {
            let ctx = units::Ctx { c, morph, stats, forms: &forms, st: &st, segs: &segs, fresh: &fresh };
            exercises.extend(units::exercises(&ctx, UNIT_LESSON_BASE + stage.number, &format!("u{}", stage.number), &unit_extracts));
        }
        let cv = measure(&st, 2, stage.number);
        share = cv.token_share;
        coverage.push(cv);
    }
    if std::env::var("SANGITI_COVERAGE_DEBUG").is_ok() {
        // Why the remaining running words are not known, by category.
        let mut why: BTreeMap<String, u32> = BTreeMap::new();
        let mut top: HashMap<String, u32> = HashMap::new();
        for (s, k) in &all_tokens {
            let t = &segs[*s].toks[*k];
            let cat = match status(t, &st, morph) {
                0 => continue,
                2 => "opaque".to_string(),
                3 => "name".to_string(),
                _ => {
                    if t.analyses.iter().any(|a| st.lemmas.contains(&a.lemma)) {
                        let a = t.analyses.iter().find(|a| st.lemmas.contains(&a.lemma)).unwrap();
                        let f = a.features.as_ref().map(|f| f.iter().filter(|(k, v)| GRAMMAR_KEYS.contains(&k.as_str()) && !st.grammar.contains(&(k.to_string(), v.to_string()))).map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(",")).unwrap_or_default();
                        format!("grammar:{f}")
                    } else {
                        let l = &lemmas[t.analyses[0].lemma];
                        if l.glosses.is_empty() { "no gloss".into() } else if l.meta.contains_key("not_a_word") { format!("not_a_word:{}", l.meta.get("dpd_pos").cloned().unwrap_or_default()) } else {
                            let ok = t.analyses.iter().any(|a| st.grammar_ok(a));
                            *top.entry(format!("{} [{}] {}", l.citation, t.form, if ok { "" } else { "GRAMMAR" })).or_default() += 1;
                            "unlearnt word".into()
                        }
                    }
                }
            };
            *why.entry(cat).or_default() += 1;
        }
        let mut v: Vec<_> = why.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        for (k, n) in v.iter().take(40) {
            eprintln!("unknown {:6.2}% {n:>6} {k}", 100.0 * *n as f64 / all_tokens.len() as f64);
        }
        let mut t: Vec<_> = top.into_iter().collect();
        t.sort_by(|a, b| b.1.cmp(&a.1));
        for (k, n) in t.iter().take(60) {
            eprintln!("unlearnt {n:>5} {k}");
        }
    }
    Some(Readings { extracts, coverage, stages, lesson_words, exercises })
}

/// Pieces of one chunked text as the reader shows it: each whitespace chunk of `display`
/// with the tokens `orth` reads from the same chunk of `text`.
#[allow(clippy::too_many_arguments)]
fn example_pieces(text: &str, display: &str, toks: &[Tok], st: &State, fresh: &HashSet<usize>, orth: &dyn Orthography, morph: &dyn Morphology, stats: &CorpusStats) -> Option<(Vec<Piece>, usize, usize, usize)> {
    let lemmas = morph.lemmas();
    let shown: Vec<&str> = display.split_whitespace().collect();
    let chunks: Vec<&str> = text.split_whitespace().collect();
    if shown.len() != chunks.len() {
        return None;
    }
    let (mut pieces, mut n, mut known, mut gl, mut k) = (Vec::new(), 0, 0, 0, 0);
    for (ci, chunk) in chunks.iter().enumerate() {
        let words = orth.tokenise(chunk);
        if words.is_empty() {
            pieces.push(Piece { text: shown[ci].to_string(), form: String::new(), status: "none".into(), lemma: None, headword: None, gloss: None, grammar: String::new(), senses: Vec::new(), new: false });
            continue;
        }
        for (wi, w) in words.iter().enumerate() {
            let t = toks.get(k)?;
            k += 1;
            n += 1;
            let a = best(t, st, morph, stats);
            let label = match status(t, st, morph) {
                3 => { n -= 1; "name" }
                0 => { known += 1; "known" }
                _ => { gl += 1; "gloss" }
            };
            pieces.push(Piece {
                text: if wi == 0 { shown[ci].to_string() } else { String::new() },
                form: w.clone(),
                status: label.into(),
                lemma: a.map(|a| lemmas[a.lemma].id.clone()),
                headword: a.map(|a| lemmas[a.lemma].citation.clone()),
                gloss: a.and_then(|a| lemmas[a.lemma].glosses.first().cloned()),
                grammar: a.and_then(|a| a.features.as_ref()).map(|f| describe(f, &lemmas[a.unwrap().lemma].inherent)).unwrap_or_default(),
                senses: { let v = senses(t, a, lemmas, false); if v.len() > 1 { v } else { Vec::new() } },
                new: a.map(|a| fresh.contains(&a.lemma)).unwrap_or(false),
            });
        }
    }
    (k == toks.len()).then_some((pieces, n, known, gl))
}

/// A phase-one lesson's real sentences: dictionary examples from the text that have just
/// become readable (every word taught but at most one, which is glossed; only taught
/// grammar), the ones using most of this lesson's new words first. Exercises on them are
/// the passage kinds (decode, parse, gloss, cloze), labelled with their reference.
#[allow(clippy::too_many_arguments)]
fn example_exercises(
    c: &Curriculum,
    lesson: u32,
    per_lesson: usize,
    ex_segs: &[Seg],
    ex_info: &[(&Example, String, String)],
    used: &mut HashSet<usize>,
    seen_text: &mut HashSet<String>,
    st: &State,
    fresh: &HashSet<usize>,
    forms: &units::FormIndex,
    orth: &dyn Orthography,
    morph: &dyn Morphology,
    stats: &CorpusStats,
) -> Vec<crate::generate::Item> {
    let mut cands: Vec<(i64, u64, usize)> = Vec::new();
    for (i, sg) in ex_segs.iter().enumerate() {
        if used.contains(&i) {
            continue;
        }
        let (mut known, mut gl, mut names) = (0, 0, 0);
        for t in &sg.toks {
            match status(t, st, morph) {
                0 => known += 1,
                1 => gl += 1,
                3 => names += 1,
                _ => {}
            }
        }
        if gl > 1 || known < 3 || names > 1 {
            continue;
        }
        // Once readable, a sentence is this lesson's or never: later lessons get theirs.
        used.insert(i);
        let hits = sg.toks.iter().filter(|t| best(t, st, morph, stats).map(|a| fresh.contains(&a.lemma)).unwrap_or(false)).count() as i64;
        if hits == 0 {
            continue;
        }
        let len = sg.toks.len() as i64;
        cands.push((-(hits * 4 + len.min(10) - gl as i64 * 3), super::generate::fnv_pub(&ex_info[i].0.text), i));
    }
    cands.sort();
    let mut out = Vec::new();
    let mut per_work: HashSet<String> = HashSet::new();
    let mut passages = Vec::new();
    for (_, _, i) in cands {
        let (ex, sid, url) = &ex_info[i];
        if passages.len() >= per_lesson || !seen_text.insert(ex.text.clone()) || !per_work.insert(format!("{}{}", ex.collection, ex.number)) {
            continue;
        }
        let Some((pieces, n, known, gl)) = example_pieces(&ex.text, &ex.display, &ex_segs[i].toks, st, fresh, orth, morph, stats) else { continue };
        let key = format!("{:x}", super::generate::fnv_pub(&ex.text) & 0xffff_ffff);
        let citation = if ex.work.is_empty() { ex.citation.clone() } else { format!("{} ({})", ex.citation, ex.work) };
        let e = Extract {
            id: format!("{}-ex-l{lesson}-{key}", c.id),
            phase: 1,
            unit: lesson,
            position: passages.len() as u32 + 1,
            segments: vec![format!("{}{}-{key}", ex.collection, ex.number)],
            citation,
            url: url.clone(),
            pieces,
            tokens: n,
            known,
            glossed: gl,
            occurrences: 1,
        };
        let _ = sid;
        passages.push((e, vec![i]));
    }
    if passages.is_empty() {
        return out;
    }
    let ctx = units::Ctx { c, morph, stats, forms, st, segs: ex_segs, fresh };
    let mut items = units::exercises(&ctx, lesson, &format!("l{lesson}-real"), &passages);
    // Phase one mixes a few in; the free translation and dictionary-form drills stay in
    // phase two.
    items.retain(|it| matches!(it.template.as_str(), "passage:decode" | "passage:parse" | "passage:gloss" | "passage:cloze"));
    for it in &mut items {
        // The DPD sentence's own reference, not the corpus segment's.
        it.verification.checks.insert(1, crate::generate::Check { name: "source".into(), ok: true, detail: format!("example sentence from the {}, quoted from this text", ex_info.iter().find(|x| it.verification.citation.as_deref().map(|c| c.starts_with(&x.0.citation)).unwrap_or(false)).map(|x| x.0.source.as_str()).unwrap_or("dictionary")) });
    }
    out.extend(items);
    out
}

fn word_json(i: usize, morph: &dyn Morphology, stats: &CorpusStats) -> serde_json::Value {
    let l = &morph.lemmas()[i];
    serde_json::json!({ "lemma": l.id, "headword": l.citation, "pos": format!("{:?}", l.pos).to_lowercase(), "gloss": l.glosses.first(), "count": stats.lemma_count[i].round(), "reading": true })
}

/// Pick `n` words, one at a time: the word whose learning makes the most nearly-readable
/// segments readable (weighted by how often each recurs, and shared between the words a
/// segment still lacks), ties to the more frequent word. Words are learnt into `st`.
#[allow(clippy::too_many_arguments)]
/// The `n` commonest words of the text the learner doesn't know yet: frequency over all
/// homonyms of a headword, real words only (no names, no sandhi or idiom entries, no
/// derived forms that belong to another headword, nothing without a gloss).
fn frequent_words(n: usize, st: &mut State, morph: &dyn Morphology, stats: &CorpusStats, ov: &crate::curriculum::VocabularyOverrides) -> Vec<usize> {
    let lemmas = morph.lemmas();
    // A curriculum's reviewed overrides: name homonyms it allows, lemmas it excludes.
    let is_name = |l: &crate::model::Lemma| l.is_name && !ov.allow_name_homonyms.contains(&l.citation);
    let names: HashSet<&str> = lemmas
        .iter()
        .filter(|l| is_name(l) || ov.exclude.iter().any(|x| *x == l.headword || *x == l.citation))
        .map(|l| l.citation.as_str())
        .collect();
    let word = |l: &crate::model::Lemma| {
        !(is_name(l)
            || is_reference(l)
            || names.contains(l.citation.as_str())
            || l.glosses.is_empty()
            || l.meta.contains_key("not_a_word")
            || l.meta.contains_key("form_entry")
            || matches!(l.meta.get("dpd_pos").map(String::as_str), Some("sandhi" | "idiom" | "prefix" | "suffix" | "root")))
    };
    let citations: HashSet<&str> = lemmas.iter().map(|l| l.citation.as_str()).collect();
    // Each lemma's commonest surface form in the text. A word whose commonest form is
    // really another word (punāti's "puna" is the adverb "again"; ānandati's "ānando" is
    // the name Ānanda) owes its count to that other word, so it is skipped.
    let mut top_form: HashMap<usize, (u32, &str)> = HashMap::new();
    for (form, &c) in &stats.form_count {
        for a in morph.analyse(form) {
            let e = top_form.entry(a.lemma).or_insert((0, form.as_str()));
            if c > e.0 {
                *e = (c, form.as_str());
            }
        }
    }
    let borrowed = |i: usize| -> bool {
        let Some(&(_, f)) = top_form.get(&i) else { return true };
        let own = lemmas[i].citation.as_str();
        (f != own && citations.contains(f)) || morph.analyse(f).iter().any(|a| is_name(&lemmas[a.lemma]) || names.contains(lemmas[a.lemma].citation.as_str()))
    };
    // Frequency over all homonyms of a headword; the first-numbered (DPD's main sense) stands for it.
    let mut by_citation: HashMap<&str, (f64, usize)> = HashMap::new();
    for (i, l) in lemmas.iter().enumerate() {
        if !word(l) || stats.lemma_count[i] <= 0.0 {
            continue;
        }
        let e = by_citation.entry(l.citation.as_str()).or_insert((0.0, i));
        e.0 += stats.lemma_count[i];
        if l.headword < lemmas[e.1].headword {
            e.1 = i;
        }
    }
    let known: HashSet<&str> = st.lemmas.iter().map(|&l| lemmas[l].citation.as_str()).collect();
    let mut ranked: Vec<(f64, usize)> = by_citation.into_iter().filter(|(cit, _)| !known.contains(cit)).map(|(_, v)| v).collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let out: Vec<usize> = ranked.into_iter().filter(|&(_, i)| !borrowed(i)).take(n).map(|(_, i)| i).collect();
    for &l in &out {
        st.learn(l, morph);
    }
    out
}

/// A dictionary entry that only points to a text ("in reference to MN143 …"): not a word
/// to teach, and shown like a name.
pub(crate) fn is_reference(l: &crate::model::Lemma) -> bool {
    l.glosses.first().map(|g| g.starts_with("in reference to")).unwrap_or(false)
}

/// Every sense a token's spelling can have: the glosses of all its readings that are
/// words (not names or cross-references), the main reading `first` first, then by DPD
/// headword (main senses before minor ones). `short` keeps each gloss's first sense only
/// (before ";"), for tiles and gloss lines. Distinct, at most five.
fn senses(t: &Tok, first: Option<&Analysis>, lemmas: &[crate::model::Lemma], short: bool) -> Vec<String> {
    let mut ls: Vec<usize> = t.analyses.iter().map(|a| a.lemma).filter(|&l| !lemmas[l].is_name && !is_reference(&lemmas[l]) && !lemmas[l].glosses.is_empty()).collect();
    ls.sort_by(|a, b| lemmas[*a].headword.cmp(&lemmas[*b].headword));
    ls.dedup();
    if let Some(f) = first {
        if let Some(p) = ls.iter().position(|&l| l == f.lemma) {
            let l = ls.remove(p);
            ls.insert(0, l);
        }
    }
    let mut out: Vec<String> = Vec::new();
    for l in ls {
        let g = &lemmas[l].glosses[0];
        let g = if short { g.split(';').next().unwrap_or(g).trim().to_string() } else { g.trim().to_string() };
        if !g.is_empty() && !out.contains(&g) {
            out.push(g);
        }
    }
    out.truncate(5);
    out
}

/// The homonym that stands for a word when it is taught: DPD's first-numbered entry with
/// the same citation form that is a real word (udaka 1.1 "water" for udaka 1.2 "living in
/// water"; ariya 1 "noble" for ariya 2).
fn main_sense(l: usize, st: &State, lemmas: &[crate::model::Lemma]) -> usize {
    st.groups
        .get(&lemmas[l].citation)
        .into_iter()
        .flatten()
        .copied()
        .filter(|&x| !lemmas[x].is_name && !is_reference(&lemmas[x]) && !lemmas[x].glosses.is_empty())
        .min_by(|a, b| lemmas[*a].headword.cmp(&lemmas[*b].headword))
        .unwrap_or(l)
}

/// Passage-driven word choice for a generated unit. Among the segments still unread that
/// lack only a few words (at most three, all fixable by learning a word, not grammar), take
/// the one whose missing words are commonest in the text (averaged, so short gaps of common
/// words beat long gaps), learn those words, and repeat until about `n` words are learnt.
/// Returns the words and the segments chosen (the unit's anchor passages), which are now
/// fully readable.
#[allow(clippy::too_many_arguments)]
fn passage_words(
    n: usize,
    st: &mut State,
    segs: &[Seg],
    unique: &[usize],
    seg_of_idx: &HashMap<usize, usize>,
    occurrences: &HashMap<usize, u32>,
    assigned: &HashSet<usize>,
    spec: &ReadingSpec,
    morph: &dyn Morphology,
    stats: &CorpusStats,
    ov: &crate::curriculum::VocabularyOverrides,
) -> (Vec<usize>, Vec<usize>) {
    let lemmas = morph.lemmas();
    let excluded: HashSet<&str> = lemmas.iter().filter(|l| ov.exclude.iter().any(|x| *x == l.headword || *x == l.citation)).map(|l| l.citation.as_str()).collect();
    let group_count = |st: &State, l: usize| -> f64 {
        if lemmas[l].meta.contains_key("form_entry") {
            return stats.lemma_count[l];
        }
        st.groups.get(&lemmas[l].citation).map(|g| g.iter().map(|&x| stats.lemma_count[x]).sum()).unwrap_or(stats.lemma_count[l])
    };
    // The word a reader needs for an unknown token, as in `greedy_words`.
    let need = |st: &State, t: &Tok| -> Option<usize> {
        let entry = |a: &Analysis| lemmas[a.lemma].meta.contains_key("form_entry") && lemmas[a.lemma].citation == t.form;
        t.analyses
            .iter()
            // A token whose likeliest reading is a name never gets here (status 3), so a
            // common word spelt like a name (udaka "water", Udaka Rāmaputta) is learnable.
            .filter(|a| (!lemmas[a.lemma].meta.contains_key("not_a_word") || entry(a)) && !st.lemmas.contains(&a.lemma) && !lemmas[a.lemma].is_name && !is_reference(&lemmas[a.lemma]) && !excluded.contains(lemmas[a.lemma].citation.as_str()) && !lemmas[a.lemma].glosses.is_empty() && st.grammar_ok(a))
            // The commonest word over all its homonyms, then its first-numbered homonym,
            // DPD's main sense (ariya 1 "noble", not ariya 5 "speaker of an Indo-Aryan
            // language").
            .max_by(|a, b| group_count(st, a.lemma).total_cmp(&group_count(st, b.lemma)).then(lemmas[b.lemma].headword.cmp(&lemmas[a.lemma].headword)))
            .map(|a| a.lemma)
    };
    let mut words = Vec::new();
    let mut anchors = Vec::new();
    let mut used: HashSet<usize> = HashSet::new();
    while words.len() < n {
        let mut best_seg: Option<(f64, usize, Vec<usize>)> = None;
        for &i in unique {
            let si = seg_of_idx[&i];
            let s = &segs[si];
            if assigned.contains(&si) || used.contains(&si) || s.opaque || s.toks.len() < spec.min_tokens || s.toks.len() > spec.max_tokens {
                continue;
            }
            let mut missing: Vec<usize> = Vec::new();
            let mut ok = true;
            for t in &s.toks {
                if status(t, st, morph) != 1 {
                    continue;
                }
                match need(st, t) {
                    Some(l) => {
                        if !missing.contains(&l) {
                            missing.push(l)
                        }
                    }
                    None => {
                        ok = false;
                        break;
                    }
                }
                if missing.len() > 3 {
                    ok = false;
                    break;
                }
            }
            if !ok || missing.is_empty() || words.len() + missing.len() > n + 2 {
                continue;
            }
            let avg = missing.iter().map(|&l| group_count(st, l)).sum::<f64>() / missing.len() as f64;
            let occ = occurrences.get(&i).copied().unwrap_or(1).min(5) as f64;
            let score = avg * (1.0 + 0.1 * occ);
            if best_seg.as_ref().map(|b| score > b.0).unwrap_or(true) {
                best_seg = Some((score, si, missing));
            }
        }
        let Some((_, si, missing)) = best_seg else { break };
        let mut seen: HashSet<&str> = HashSet::new();
        for l in missing {
            // One entry per word (udakaṃ and udako are one word), shown as its main sense.
            if !seen.insert(lemmas[l].citation.as_str()) {
                continue;
            }
            let shown = main_sense(l, st, lemmas);
            st.learn(shown, morph);
            st.learn(l, morph);
            words.push(shown);
        }
        used.insert(si);
        anchors.push(si);
    }
    (words, anchors)
}

fn greedy_words(
    n: usize,
    max_gl: usize,
    st: &mut State,
    segs: &[Seg],
    unique: &[usize],
    seg_of_idx: &HashMap<usize, usize>,
    occurrences: &HashMap<usize, u32>,
    spec: &ReadingSpec,
    morph: &dyn Morphology,
    stats: &CorpusStats,
    ov: &crate::curriculum::VocabularyOverrides,
) -> Vec<usize> {
    let lemmas = morph.lemmas();
    // A word spelt like a proper name (ānanda "joy" / Ānanda) is nearly always the name,
    // unless the curriculum's reviewed overrides say otherwise.
    let names: HashSet<&str> = lemmas
        .iter()
        .filter(|l| (l.is_name && !ov.allow_name_homonyms.contains(&l.citation)) || ov.exclude.iter().any(|x| *x == l.headword || *x == l.citation))
        .map(|l| l.citation.as_str())
        .collect();
    let mut out = Vec::new();
    for _ in 0..n {
        let mut credit: HashMap<usize, f64> = HashMap::new();
        for &i in unique {
            let s = &segs[seg_of_idx[&i]];
            if s.opaque || s.toks.len() < spec.min_tokens || s.toks.len() > spec.max_tokens {
                continue;
            }
            // A token unknown only for its grammar can't be fixed by a word.
            if s.toks.iter().any(|t| status(t, st, morph) == 1 && t.analyses.iter().all(|a| st.lemmas.contains(&a.lemma) || lemmas[a.lemma].meta.contains_key("not_a_word"))) {
                continue;
            }
            let unknown: HashSet<usize> = s
                .toks
                .iter()
                .filter(|t| status(t, st, morph) == 1)
                .filter_map(|t| {
                    // The word itself when the token is a dictionary headword (bhante, kho),
                    // else its most frequent reading.
                    let entry = |a: &Analysis| lemmas[a.lemma].meta.contains_key("form_entry") && lemmas[a.lemma].citation == t.form;
                    let group_count = |l: usize| -> f64 {
                        if lemmas[l].meta.contains_key("form_entry") {
                            return stats.lemma_count[l];
                        }
                        st.groups.get(&lemmas[l].citation).map(|g| g.iter().map(|&x| stats.lemma_count[x]).sum()).unwrap_or(stats.lemma_count[l])
                    };
                    let ok = |a: &&Analysis| (!lemmas[a.lemma].meta.contains_key("not_a_word") || entry(a)) && !st.lemmas.contains(&a.lemma) && !lemmas[a.lemma].is_name && !names.contains(lemmas[a.lemma].citation.as_str()) && !lemmas[a.lemma].glosses.is_empty();
                    t.analyses
                        .iter()
                        .filter(ok)
                        .max_by(|a, b| {
                            // Readings whose grammar is already taught first (so "bhante" is
                            // the word "sir", not a rare middle form of bhāti), then the word
                            // with the most occurrences over all its homonyms.
                            st.grammar_ok(a).cmp(&st.grammar_ok(b)).then(group_count(a.lemma).total_cmp(&group_count(b.lemma)))
                        })
                        .map(|a| a.lemma)
                })
                .collect();
            if unknown.is_empty() || unknown.len() > max_gl + 2 {
                continue;
            }
            let w = occurrences.get(&i).copied().unwrap_or(1).min(5) as f64 / unknown.len() as f64;
            for l in unknown {
                *credit.entry(l).or_default() += w;
            }
        }
        let Some((&l, _)) = credit.iter().max_by(|a, b| a.1.total_cmp(b.1).then(stats.lemma_count[*a.0].total_cmp(&stats.lemma_count[*b.0])).then(b.0.cmp(a.0))) else { break };
        st.learn(l, morph);
        out.push(l);
    }
    out
}

/// Profile the grammar of a graded reader, chapter by chapter, to derive a stage order
/// from it (order only). `text` holds lines of the reader with `## <chapter>` markers;
/// lines that are mostly not the target language (translations) are skipped. Prints, for
/// each grammar category, the first chapter where it occurs at least `min` times.
pub fn profile(text: &str, orth: &dyn Orthography, morph: &dyn Morphology, min: u32) -> String {
    let lemmas = morph.lemmas();
    let mut chapter = String::new();
    let mut counts: BTreeMap<String, BTreeMap<(String, String), u32>> = BTreeMap::new();
    let mut tokens: BTreeMap<String, u32> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for line in text.lines() {
        if let Some(c) = line.strip_prefix("## ") {
            chapter = c.trim().to_string();
            order.push(chapter.clone());
            continue;
        }
        let words = orth.tokenise(&orth.normalise(line));
        if words.is_empty() {
            continue;
        }
        let analysed: Vec<Vec<Analysis>> = words.iter().map(|w| analyse_token(w, orth, morph)).collect();
        let hit = analysed.iter().filter(|a| !a.is_empty()).count();
        if (hit as f64) < 0.6 * words.len() as f64 {
            continue; // an English line
        }
        *tokens.entry(chapter.clone()).or_default() += words.len() as u32;
        for a in analysed {
            // Count a category once per token (over all its readings).
            let mut cats: HashSet<(String, String)> = HashSet::new();
            for x in &a {
                if let Some(f) = &x.features {
                    for (k, v) in f {
                        if GRAMMAR_KEYS.contains(&k.as_str()) {
                            cats.insert((format!("{:?}", lemmas[x.lemma].pos).to_lowercase(), format!("{k}={v}")));
                        }
                    }
                }
            }
            for c in cats {
                *counts.entry(chapter.clone()).or_default().entry(c).or_default() += 1;
            }
        }
    }
    let mut first: BTreeMap<(String, String), String> = BTreeMap::new();
    for ch in &order {
        for (cat, n) in counts.get(ch).into_iter().flatten() {
            if *n >= min && !first.contains_key(cat) {
                first.insert(cat.clone(), ch.clone());
            }
        }
    }
    let mut out = String::from("chapter\ttokens\tfirst met (>= min occurrences)\n");
    for ch in &order {
        let cats: Vec<String> = first.iter().filter(|(_, c)| *c == ch).map(|((p, k), _)| format!("{p}:{k}")).collect();
        out.push_str(&format!("{ch}\t{}\t{}\n", tokens.get(ch).copied().unwrap_or(0), cats.join(", ")));
    }
    out
}
