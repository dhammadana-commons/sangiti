//! Phase two as passage units: exercises built on the real passages a unit reads.
//! Language-neutral and deterministic (no AI: the passage is the source text as published,
//! every gloss and grammar label comes from the dictionary and the analyser).
//!
//! For each passage of a unit the engine proposes:
//! - `passage:decode`: put the words' dictionary glosses in the passage's word order (tiles);
//! - `passage:translate`: write a free translation, then compare it with the word-by-word
//!   decoding and grade yourself (there is no reference translation to check against);
//! - `passage:parse`: identify the grammar of a word in the passage (multiple choice);
//! - `passage:gloss`: pick the meaning of a word in the passage (multiple choice);
//! - `passage:lemma`: pick a word's dictionary form (multiple choice);
//! - `passage:cloze`: pick the form that fills a gap in the real sentence (multiple choice).
//!
//! Every form shown is attested by construction: the passage is the text itself, and cloze
//! distractors are other forms of the same word that occur in the text. Where a form is
//! ambiguous out of context (Pāli *purisā*: nominative plural or ablative singular), the
//! options include only one of its possible readings, and no distractor is another of its
//! readings, so the item never depends on a contextual judgement the engine can't make.

use super::{best, is_reference, senses, status, Extract, ReadingSpec, ReadingStage, Seg, State};
use crate::curriculum::Curriculum;
use crate::freq::CorpusStats;
use crate::generate::{describe, Check, FilledSlot, Item, Verification};
use crate::model::{Analysis, Features, Lemma};
use crate::morph::Morphology;
use std::collections::{HashMap, HashSet};

/// A phase-two unit's exercises sit in lesson `UNIT_LESSON_BASE + unit` (lessons of kind
/// `reading`), clear of grammar lessons (1–99) and script lessons (101+).
pub const UNIT_LESSON_BASE: u32 = 1000;

/// Most passage exercises of one kind per unit.
const PER_KIND: usize = 8;

/// Every attested form of each lemma, with its features and count in the text.
pub struct FormIndex {
    by_lemma: HashMap<usize, Vec<(String, Features, u32)>>,
}

impl FormIndex {
    pub fn new(morph: &dyn Morphology, stats: &CorpusStats) -> Self {
        let mut by_lemma: HashMap<usize, Vec<(String, Features, u32)>> = HashMap::new();
        let mut forms: Vec<(&String, &u32)> = stats.form_count.iter().collect();
        forms.sort();
        for (form, &n) in forms {
            for a in morph.analyse(form) {
                if let Some(f) = &a.features {
                    by_lemma.entry(a.lemma).or_default().push((form.clone(), f.clone(), n));
                }
            }
        }
        for v in by_lemma.values_mut() {
            v.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
        }
        FormIndex { by_lemma }
    }
    fn of(&self, l: usize) -> &[(String, Features, u32)] {
        self.by_lemma.get(&l).map(Vec::as_slice).unwrap_or(&[])
    }
}

pub struct Ctx<'a> {
    pub c: &'a Curriculum,
    pub morph: &'a dyn Morphology,
    pub stats: &'a CorpusStats,
    pub forms: &'a FormIndex,
    pub st: &'a State,
    pub segs: &'a [Seg],
    pub fresh: &'a HashSet<usize>,
}

/// A generated unit after the configured stages: passage-driven word choice, one or two
/// segments per passage.
pub fn generated_stage(number: u32, spec: &ReadingSpec, text_name: &str, first: bool) -> ReadingStage {
    let explain = if first {
        format!(
            "From here on, each unit is built around real passages of {text_name}. The unit first teaches the few words those passages still lack, the commonest first, then you read the passages and work on them: decode them word by word, identify forms, pick meanings and dictionary forms, and fill gaps in the real sentences.\n\nUnits continue until you can read about {}% of the running words of {text_name}. Earlier words keep coming back in reviews.",
            (spec.target_coverage * 100.0).round()
        )
    } else {
        format!("New words for the next passages of {text_name}, then the passages themselves and exercises on them.")
    };
    ReadingStage {
        number,
        title: format!("Passages {number}"),
        explain,
        follows: None,
        new_words: spec.unit_words,
        unlock: Vec::new(),
        segments: if number % 3 == 0 { 2 } else { 1 },
        max_glossed: None,
        known_share: None,
        passages: spec.unit_passages,
        prefer: Vec::new(),
        pick: Some("passages".into()),
    }
}

/// Stable pseudo-random order for distractors (FNV-1a over a key).
fn hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn short_gloss(l: &Lemma) -> Option<String> {
    let g = l.glosses.first()?;
    let g = g.split(';').next().unwrap_or(g).trim();
    (!g.is_empty()).then(|| g.to_string())
}

/// One word of a passage, lined up with its piece in the extract.
struct W<'a> {
    piece: usize,
    form: &'a str,
    tok: &'a super::Tok,
    analysis: Option<&'a Analysis>,
    status: u8,
    /// The piece shows this word alone (not one of several words read out of one chunk).
    alone: bool,
}

fn grammar_keys(f: &Features) -> bool {
    f.keys().any(|k| super::GRAMMAR_KEYS.contains(&k.as_str()))
}

/// Exercises on real passages, in `lesson` (a phase-two unit's `UNIT_LESSON_BASE + n`, or
/// a grammar lesson for quotations mixed into phase one); `tag` keeps item ids distinct.
pub fn exercises(x: &Ctx, lesson: u32, tag: &str, passages: &[(Extract, Vec<usize>)]) -> Vec<Item> {
    let lemmas = x.morph.lemmas();
    let mut out: Vec<Item> = Vec::new();
    let mut counts: HashMap<&'static str, usize> = HashMap::new();
    // Distractor pools: what the learner knows, by part of speech, with a usable gloss.
    let mut pool: Vec<usize> = x.st.lemmas.iter().copied().filter(|&l| !lemmas[l].is_name && !is_reference(&lemmas[l]) && short_gloss(&lemmas[l]).is_some() && x.stats.lemma_count[l] > 0.0).collect();
    pool.sort();
    for (e, members) in passages {
        let toks: Vec<&super::Tok> = members.iter().flat_map(|&m| x.segs[m].toks.iter()).collect();
        let mut words: Vec<W> = Vec::new();
        let mut k = 0;
        for (pi, p) in e.pieces.iter().enumerate() {
            if p.form.is_empty() {
                continue;
            }
            let Some(t) = toks.get(k) else { break };
            k += 1;
            let alone = !p.text.is_empty() && e.pieces.get(pi + 1).map(|n| !(n.text.is_empty() && !n.form.is_empty())).unwrap_or(true);
            words.push(W { piece: pi, form: &p.form, tok: t, analysis: best(t, x.st, x.morph, x.stats), status: status(t, x.st, x.morph), alone });
        }
        if words.len() != toks.len() {
            continue; // pieces and tokens don't line up: skip rather than mislabel
        }
        let shown = |mark: Option<usize>, gap: bool| -> String {
            let mut parts = Vec::new();
            for (pi, p) in e.pieces.iter().enumerate() {
                if p.text.is_empty() {
                    continue;
                }
                if Some(pi) == mark {
                    // Keep the punctuation around the word outside the mark.
                    let core_start = p.text.find(|c: char| c.is_alphabetic()).unwrap_or(0);
                    let core_end = p.text.rfind(|c: char| c.is_alphabetic()).map(|i| i + p.text[i..].chars().next().unwrap().len_utf8()).unwrap_or(p.text.len());
                    let (pre, core, post) = (&p.text[..core_start], &p.text[core_start..core_end], &p.text[core_end..]);
                    parts.push(if gap { format!("{pre}＿＿＿{post}") } else { format!("{pre}**{core}**{post}") });
                } else {
                    parts.push(p.text.clone());
                }
            }
            parts.join(" ")
        };
        let slot = |w: &W| -> Option<FilledSlot> {
            let a = w.analysis?;
            let l = &lemmas[a.lemma];
            Some(FilledSlot {
                slot: w.form.to_string(),
                lemma_id: l.id.clone(),
                headword: l.citation.clone(),
                features: a.features.clone().unwrap_or_default(),
                form: w.form.to_string(),
                accepted_forms: vec![w.form.to_string()],
                // Every sense the spelling can have (samayaṃ: "time / learning"), since the
                // engine can't tell which one the passage uses.
                english: if w.status == 3 || l.is_name || is_reference(l) {
                    crate::english::capitalise(&l.citation)
                } else {
                    let v = senses(w.tok, Some(a), lemmas, true);
                    if v.is_empty() { short_gloss(l).unwrap_or_default() } else { v.join(" / ") }
                },
                new_in_lesson: x.fresh.contains(&a.lemma),
                fixed: false,
            })
        };
        let seg_ids = e.segments.join(", ");
        let attested = |form: &str| -> Check {
            let n = x.stats.form_count.get(form).copied().unwrap_or(0);
            Check { name: "form attested".into(), ok: n > 0, detail: format!("{form}: {n}× in target text") }
        };
        let source = Check { name: "passage".into(), ok: true, detail: format!("{} (text as published)", e.citation) };
        let mut push = |kind: &'static str, key: &str, prompt: String, answer: String, tiles: Vec<String>, slots: Vec<FilledSlot>, mut checks: Vec<Check>| {
            let n = counts.entry(kind).or_default();
            if *n >= PER_KIND {
                return;
            }
            *n += 1;
            checks.insert(0, source.clone());
            let ok = checks.iter().all(|c| c.ok);
            out.push(Item {
                id: format!("{}-{}-{}-{}-{}", x.c.id, tag, kind, e.segments[0], key),
                curriculum: x.c.id.clone(),
                lesson,
                direction: format!("{}->en", x.c.language),
                template: format!("passage:{kind}"),
                prompt,
                accepted_answers: vec![answer.clone()],
                answer,
                tiles,
                slots,
                verification: Verification { status: if ok { "pass".into() } else { "flag".into() }, checks, citation: Some(e.citation.clone()), url: (!e.url.is_empty()).then(|| e.url.clone()) },
                sources: Vec::new(),
                licence: String::new(),
            });
        };
        let _ = &seg_ids;

        // Content words worth asking about: known or newly taught, not names, with a gloss;
        // this unit's new words first, then rarer before commoner (the commonest are drilled
        // everywhere already).
        let mut targets: Vec<&W> = words.iter().filter(|w| w.alone && w.status == 0 && w.analysis.map(|a| short_gloss(&lemmas[a.lemma]).is_some() && !is_reference(&lemmas[a.lemma])).unwrap_or(false)).collect();
        targets.sort_by(|a, b| {
            let fa = x.fresh.contains(&a.analysis.unwrap().lemma);
            let fb = x.fresh.contains(&b.analysis.unwrap().lemma);
            fb.cmp(&fa).then(x.stats.lemma_count[a.analysis.unwrap().lemma].total_cmp(&x.stats.lemma_count[b.analysis.unwrap().lemma])).then(a.piece.cmp(&b.piece))
        });
        let mut used_pieces: HashSet<usize> = HashSet::new();
        // Lemmas of all a token's readings, and their feature sets for one lemma.
        let readings_of = |t: &super::Tok| -> HashSet<usize> { t.analyses.iter().map(|a| a.lemma).collect() };
        let citations_of = |t: &super::Tok| -> HashSet<String> { t.analyses.iter().map(|a| lemmas[a.lemma].citation.clone()).collect() };

        // ---- decode and translate: whole passage, every word glossed
        let glossable = words.iter().all(|w| w.analysis.is_some() && (w.status == 3 || w.analysis.map(|a| short_gloss(&lemmas[a.lemma]).is_some()).unwrap_or(false)));
        if glossable && words.len() >= 3 {
            let slots: Vec<FilledSlot> = words.iter().filter_map(slot).collect();
            let glosses: Vec<String> = slots.iter().map(|s| s.english.clone()).collect();
            let line = glosses.join(" · ");
            // Grammar out of context: every reading the spelling has for its word, since the
            // engine can't tell which one the sentence uses (samāhite: locative singular
            // masculine or vocative singular feminine…).
            let interlinear = words
                .iter()
                .zip(&slots)
                .map(|(w, s)| {
                    let a = w.analysis.unwrap();
                    let mut gs: Vec<String> = w.tok.analyses.iter().filter(|b| lemmas[b.lemma].citation == lemmas[a.lemma].citation).filter_map(|b| b.features.as_ref().map(|f| describe(f, &lemmas[b.lemma].inherent))).filter(|g| !g.is_empty()).collect();
                    gs.sort();
                    gs.dedup();
                    // "nominative singular" says no more than "nominative singular masculine".
                    let words_of = |g: &str| g.split(' ').map(str::to_string).collect::<HashSet<String>>();
                    let all = gs.clone();
                    gs.retain(|g| !all.iter().any(|h| h != g && words_of(g).is_subset(&words_of(h))));
                    let g = match gs.len() {
                        0 => String::new(),
                        1..=3 => gs.join(" or "),
                        _ => format!("{} or another form", gs[..2].join(", ")),
                    };
                    if g.is_empty() || w.status == 3 { format!("{} = {}", s.form, s.english) } else { format!("{} = {} ({g})", s.form, s.english) }
                })
                .collect::<Vec<_>>()
                .join("\n");
            if words.len() <= 14 {
                let in_passage: HashSet<&str> = glosses.iter().map(String::as_str).collect();
                let mut extra: Vec<String> = pool.iter().filter_map(|&l| short_gloss(&lemmas[l])).filter(|g| !in_passage.contains(g.as_str())).collect();
                extra.sort_by_key(|g| hash(&format!("{}{}", e.id, g)));
                extra.dedup();
                let mut tiles = glosses.clone();
                tiles.extend(extra.into_iter().take(2));
                tiles.sort();
                let checks = words.iter().map(|w| attested(w.form)).collect();
                push("decode", "all", shown(None, false), line.clone(), tiles, slots.clone(), checks);
            }
            if words.len() >= 5 {
                push("translate", "all", shown(None, false), interlinear, Vec::new(), slots, Vec::new());
            }
        }

        // ---- parse: the grammar of one inflected word (two per passage)
        let mut parsed = 0;
        for w in &targets {
            if parsed >= 2 {
                break;
            }
            let a = w.analysis.unwrap();
            let Some(f) = a.features.as_ref().filter(|f| grammar_keys(f)) else { continue };
            let inherent = &lemmas[a.lemma].inherent;
            let right = describe(f, inherent);
            // Every label this spelling could have (all its readings), so no distractor is
            // another possible reading of the same form.
            let possible: HashSet<String> = w.tok.analyses.iter().filter_map(|b| b.features.as_ref().map(|g| describe(g, &lemmas[b.lemma].inherent))).collect();
            let mut wrong: Vec<String> = x.forms.of(a.lemma).iter().map(|(_, g, _)| describe(g, inherent)).filter(|d| !possible.contains(d) && !d.is_empty()).collect();
            wrong.sort();
            wrong.dedup();
            wrong.sort_by_key(|d| hash(&format!("{}{}", w.form, d)));
            if wrong.len() < 2 {
                continue;
            }
            let mut tiles: Vec<String> = wrong.into_iter().take(3).collect();
            tiles.push(right.clone());
            tiles.sort();
            push("parse", &w.piece.to_string(), shown(Some(w.piece), false), right, tiles, slot(w).into_iter().collect(), vec![attested(w.form)]);
            used_pieces.insert(w.piece);
            parsed += 1;
        }

        // ---- gloss: what a word means here
        for w in targets.iter().filter(|w| !used_pieces.contains(&w.piece)) {
            let a = w.analysis.unwrap();
            let l = &lemmas[a.lemma];
            let right = short_gloss(l).unwrap();
            let own = readings_of(w.tok);
            let own_glosses: HashSet<String> = own.iter().filter(|&&o| !lemmas[o].is_name).filter_map(|&o| short_gloss(&lemmas[o])).collect();
            // Only words whose every reading means the same: with homonyms (mā "don't" /
            // mā "enough") the engine can't tell which sense the passage uses.
            if own_glosses.len() != 1 {
                continue;
            }
            let mut wrong: Vec<String> = pool
                .iter()
                .filter(|&&o| !own.contains(&o) && lemmas[o].pos == l.pos && lemmas[o].citation != l.citation)
                .filter_map(|&o| short_gloss(&lemmas[o]))
                .filter(|g| !own_glosses.contains(g))
                .collect();
            wrong.sort();
            wrong.dedup();
            wrong.sort_by_key(|g| hash(&format!("{}{}", w.form, g)));
            if wrong.len() < 3 {
                continue;
            }
            let mut tiles: Vec<String> = wrong.into_iter().take(3).collect();
            tiles.push(right.clone());
            tiles.sort();
            push("gloss", &w.piece.to_string(), shown(Some(w.piece), false), right, tiles, slot(w).into_iter().collect(), vec![attested(w.form)]);
            used_pieces.insert(w.piece);
            break;
        }

        // ---- lemma: the dictionary form of an inflected word
        for w in targets.iter().filter(|w| !used_pieces.contains(&w.piece)) {
            let a = w.analysis.unwrap();
            let l = &lemmas[a.lemma];
            // Real headwords only, not sandhi or idiom entries (tenupasaṅkami).
            let entry = l.meta.contains_key("form_entry") || l.meta.contains_key("not_a_word") || matches!(l.meta.get("dpd_pos").map(String::as_str), Some("sandhi" | "idiom"));
            if entry || w.form == l.citation || a.features.as_ref().map(|f| !grammar_keys(f)).unwrap_or(true) {
                continue;
            }
            let own = citations_of(w.tok);
            // Distractors look alike: same part of speech and first letter, known words.
            let first = l.citation.chars().next();
            let mut wrong: Vec<String> = pool.iter().map(|&o| &lemmas[o]).filter(|o| o.pos == l.pos && !own.contains(&o.citation) && o.citation.chars().next() == first).map(|o| o.citation.clone()).collect();
            if wrong.len() < 3 {
                wrong.extend(pool.iter().map(|&o| &lemmas[o]).filter(|o| o.pos == l.pos && !own.contains(&o.citation)).map(|o| o.citation.clone()));
            }
            wrong.sort();
            wrong.dedup();
            wrong.sort_by_key(|d| hash(&format!("{}{}", w.form, d)));
            if wrong.len() < 3 {
                continue;
            }
            let mut tiles: Vec<String> = wrong.into_iter().take(3).collect();
            tiles.push(l.citation.clone());
            tiles.sort();
            push("lemma", &w.piece.to_string(), shown(Some(w.piece), false), l.citation.clone(), tiles, slot(w).into_iter().collect(), vec![attested(w.form)]);
            used_pieces.insert(w.piece);
            break;
        }

        // ---- cloze: which form of the word fills the gap
        for w in targets.iter().filter(|w| !used_pieces.contains(&w.piece)) {
            let a = w.analysis.unwrap();
            if a.features.as_ref().map(|f| !grammar_keys(f)).unwrap_or(true) {
                continue;
            }
            // Readings of this spelling for this lemma: a distractor may share none.
            let mine: Vec<&Features> = w.tok.analyses.iter().filter(|b| b.lemma == a.lemma).filter_map(|b| b.features.as_ref()).collect();
            let mut wrong: Vec<(String, u32)> = Vec::new();
            for (form, f, n) in x.forms.of(a.lemma) {
                if form == w.form || mine.contains(&f) || wrong.iter().any(|(g, _)| g == form) {
                    continue;
                }
                // The same spelling may have another reading that matches ours.
                let theirs: Vec<&Features> = x.forms.of(a.lemma).iter().filter(|(g, _, _)| g == form).map(|(_, f, _)| f).collect();
                if theirs.iter().any(|f| mine.contains(f)) {
                    continue;
                }
                wrong.push((form.clone(), *n));
            }
            if wrong.len() < 2 {
                continue;
            }
            // Near misses first: the commonest other forms of the word.
            wrong.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            let mut tiles: Vec<String> = wrong.iter().take(3).map(|(f, _)| f.clone()).collect();
            let mut checks = vec![attested(w.form)];
            checks.extend(tiles.iter().map(|f| attested(f)));
            tiles.push(w.form.to_string());
            tiles.sort();
            // The app shows the word's dictionary form and gloss (from the slot) as a hint.
            push("cloze", &w.piece.to_string(), shown(Some(w.piece), true), w.form.to_string(), tiles, slot(w).into_iter().collect(), checks);
            used_pieces.insert(w.piece);
            break;
        }
    }
    out
}

