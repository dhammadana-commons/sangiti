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
}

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
    let key = |a: &&Analysis| (st.knows(a, morph), a.features.is_some(), (stats.lemma_count[a.lemma] * 10.0) as i64);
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
        let known = all_tokens.iter().filter(|(s, k)| status(&segs[*s].toks[*k], st, morph) == 0).count();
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
                    pieces.push(Piece { text: shown_chunks[ci].clone(), form: String::new(), status: "none".into(), lemma: None, headword: None, gloss: None, grammar: String::new(), new: false });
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
        for (p, m) in choose(newly, spec.per_lesson, &fresh, &st, &[]).into_iter().enumerate() {
            let id = format!("{}-r1-l{}-{}", c.id, lesson.number, segs_src[segs[m[0]].idx].segment_id);
            extracts.push(make(id, 1, lesson.number, p as u32 + 1, &m, &st, &fresh));
        }
        coverage.push(measure(&st, 1, lesson.number));
    }

    // ---------------------------------------------------------------- phase two
    let mut stages = Vec::new();
    for stage in &run_stages {
        for u in &stage.unlock {
            if let Some((k, v)) = u.split_once('=') {
                st.grammar.insert((k.trim().into(), v.trim().into()));
            }
        }
        let max_gl = stage.max_glossed.unwrap_or(spec.max_glossed);
        let share = stage.known_share.unwrap_or(spec.known_share);
        // Reading vocabulary, greedily: the word that would make the most near-readable
        // passages readable, ties to the more frequent; recomputed after each pick.
        let fresh = if stage.pick.as_deref() == Some("frequency") {
            frequent_words(stage.new_words, &mut st, morph, stats, &c.vocabulary)
        } else {
            greedy_words(stage.new_words, max_gl, &mut st, &segs, &unique, &seg_of_idx, &occurrences, spec, morph, stats, &c.vocabulary)
        };
        let words = fresh.clone();
        stages.push(StageOut {
            number: stage.number,
            title: stage.title.clone(),
            explain: stage.explain.clone(),
            follows: stage.follows.clone(),
            words: words.iter().map(|&i| word_json(i, morph, stats)).collect(),
        });
        // Passages: runs of `segments` consecutive segments of one work, all readable.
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
            if (start..end).all(|k| readable(&segs[k], &st, max_gl, share) || (segs[k].toks.len() < spec.min_tokens && !segs[k].opaque && segs[k].toks.iter().all(|t| matches!(status(t, &st, morph), 0 | 3)))) {
                cands.push((start..end).collect());
            }
        }
        // Never offer the same opening segment twice across stages.
        cands.retain(|m| !assigned.contains(&m[0]) || n > 1);
        let fresh: HashSet<usize> = fresh.into_iter().collect();
        let picked = choose(cands, stage.passages, &fresh, &st, &stage.prefer);
        for (p, m) in picked.into_iter().enumerate() {
            assigned.insert(m[0]);
            let id = format!("{}-r2-s{}-{}", c.id, stage.number, segs_src[segs[m[0]].idx].segment_id);
            extracts.push(make(id, 2, stage.number, p as u32 + 1, &m, &st, &fresh));
        }
        coverage.push(measure(&st, 2, stage.number));
    }
    Some(Readings { extracts, coverage, stages, lesson_words })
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
    // Frequency over all homonyms of a headword; the commonest homonym stands for it.
    let mut by_citation: HashMap<&str, (f64, usize)> = HashMap::new();
    for (i, l) in lemmas.iter().enumerate() {
        if !word(l) || stats.lemma_count[i] <= 0.0 {
            continue;
        }
        let e = by_citation.entry(l.citation.as_str()).or_insert((0.0, i));
        e.0 += stats.lemma_count[i];
        if stats.lemma_count[i] > stats.lemma_count[e.1] {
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
