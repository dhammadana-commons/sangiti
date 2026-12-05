//! Lesson teaching sections: the curriculum's own explanation plus paradigm tables filled
//! from the morphology, and the lesson's new words. Written to `lessons.json` and loaded
//! into `lessons.intro`; the app shows them before a lesson's exercises.

use crate::curriculum::{Curriculum, TableSpec};
use crate::freq::CorpusStats;
use crate::morph::Morphology;
use crate::text::{Corpus, Orthography};
use crate::vocab::LessonVocab;
use serde_json::{json, Value};

/// Grammar order for feature values, so tables read the way grammars print them.
const ORDER: &[&str] = &[
    "nom", "voc", "acc", "ins", "instr", "dat", "abl", "gen", "loc",
    "agn", "ter", "all", "ela", "com",
    "1st", "2nd", "3rd",
    "sg", "du", "pl",
    "masc", "fem", "neut", "common",
    "pres", "pr", "impf", "past", "fut", "aor", "perf", "plup", "futp", "imp", "opt",
    "abs", "inf", "ger", "prp", "pp", "ptp", "nt",
    "act", "mid", "midpass", "pass", "dep",
];

fn rank(v: &str) -> usize {
    ORDER.iter().position(|x| *x == v).unwrap_or(ORDER.len())
}

/// Pick the example lemma for a table.
fn example(spec: &TableSpec, morph: &dyn Morphology, stats: &CorpusStats, new: &[usize]) -> Option<usize> {
    let l = morph.lemmas();
    if let Some(e) = &spec.example {
        return (0..l.len()).filter(|&i| &l[i].citation == e && l[i].pos == spec.pos).max_by(|&a, &b| stats.lemma_count[a].total_cmp(&stats.lemma_count[b]));
    }
    let fits = |i: usize| l[i].pos == spec.pos && spec.class.as_ref().map(|c| &l[i].class == c).unwrap_or(true) && !l[i].is_name && !l[i].glosses.is_empty();
    // The example must actually have forms under the table's filter (not every verb
    // of a class has, say, a future passive participle).
    let has = |i: usize| spec.filter.is_empty() || morph.paradigm(i).iter().any(|(_, f)| spec.filter.iter().all(|(k, v)| f.get(k) == Some(v)));
    if let Some(i) = new.iter().copied().find(|&i| fits(i) && has(i)) {
        return Some(i);
    }
    let mut all: Vec<usize> = (0..l.len()).filter(|&i| fits(i)).collect();
    all.sort_by(|&a, &b| stats.lemma_count[b].total_cmp(&stats.lemma_count[a]));
    all.into_iter().find(|&i| has(i))
}

/// One table as JSON: {title, lemma, headword, gloss, rows, cols, cells}. Cells hold
/// every form for that feature bundle joined by " / " ("" when the language lacks it).
pub fn table(spec: &TableSpec, morph: &dyn Morphology, stats: &CorpusStats, new: &[usize]) -> Option<Value> {
    let i = example(spec, morph, stats, new)?;
    let lemma = &morph.lemmas()[i];
    let paradigm: Vec<_> = morph
        .paradigm(i)
        .into_iter()
        .filter(|(_, f)| spec.filter.iter().all(|(k, v)| f.get(k) == Some(v)))
        .collect();
    let values = |key: &str, given: &[String]| -> Vec<String> {
        if !given.is_empty() {
            return given.to_vec();
        }
        let mut v: Vec<String> = paradigm.iter().filter_map(|(_, f)| f.get(key).cloned()).collect();
        v.sort_by_key(|x| (rank(x), x.clone()));
        v.dedup();
        v
    };
    // cols = "-": a single column (e.g. one absolutive and one infinitive per verb).
    let single = spec.cols == "-";
    let rows = values(&spec.rows, &spec.row_values);
    let cols = if single { vec![String::new()] } else { values(&spec.cols, &spec.col_values) };
    if rows.is_empty() || cols.is_empty() {
        return None;
    }
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            cols.iter()
                .map(|c| {
                    let mut forms: Vec<String> = paradigm
                        .iter()
                        .filter(|(_, f)| f.get(&spec.rows) == Some(r) && (single || f.get(&spec.cols) == Some(c)))
                        .filter(|(_, f)| f.keys().all(|k| k == &spec.rows || k == &spec.cols || spec.filter.contains_key(k) || lemma.inherent.contains_key(k)))
                        .map(|(form, _)| form.clone())
                        .collect();
                    let mut seen = std::collections::HashSet::new();
                    forms.retain(|f| seen.insert(f.clone()));
                    forms.join(" / ")
                })
                .collect()
        })
        .collect();
    Some(json!({
        "title": spec.title,
        "lemma": lemma.id,
        "headword": lemma.citation,
        "gloss": lemma.glosses.first(),
        "row_feature": spec.rows,
        "col_feature": spec.cols,
        "rows": rows,
        "cols": cols,
        "cells": cells,
    }))
}

/// A usage table: the commonest phrases of the target text around the example word,
/// rows = word-by-word English, one column of target text. For languages with no
/// paradigms to show (Chinese, Tibetan), it teaches a construction from attested phrases.
pub fn usage_table(spec: &TableSpec, corpus: &dyn Corpus, orth: &dyn Orthography, morph: &dyn Morphology, stats: &CorpusStats, new: &[usize]) -> Option<Value> {
    let i = example(spec, morph, stats, new)?;
    let l = morph.lemmas();
    let (after, before, limit) = (spec.after.unwrap_or(1), spec.before.unwrap_or(0), spec.limit.unwrap_or(8));
    let gloss = |w: &str| -> String {
        let a = morph.analyse(w);
        a.first().and_then(|a| l[a.lemma].glosses.first()).map(|g| g.split([';', ',']).next().unwrap_or(g).trim().to_string()).unwrap_or_else(|| "?".into())
    };
    let mut phrases: Vec<(Vec<String>, u32, usize)> = Vec::new();
    for seg in corpus.segments() {
        let toks = orth.tokenise(&seg.text);
        for (k, t) in toks.iter().enumerate() {
            if !morph.analyse(t).iter().any(|a| a.lemma == i) || k < before || k + after >= toks.len() {
                continue;
            }
            let p: Vec<String> = toks[k - before..=k + after].to_vec();
            // Every word of the phrase must be analysable, so the gloss is complete.
            if p.iter().any(|w| morph.analyse(w).is_empty()) {
                continue;
            }
            match phrases.iter_mut().find(|x| x.0 == p) {
                Some(x) => x.1 += 1,
                None => {
                    let n = phrases.len();
                    phrases.push((p, 1, n));
                }
            }
        }
    }
    phrases.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)));
    phrases.truncate(limit);
    if phrases.is_empty() {
        return None;
    }
    let rows: Vec<String> = phrases.iter().map(|(p, _, _)| p.iter().map(|w| gloss(w)).collect::<Vec<_>>().join(" + ")).collect();
    let cells: Vec<Vec<String>> = phrases.iter().map(|(p, _, _)| vec![orth.join_words(p)]).collect();
    Some(json!({
        "kind": "usage",
        "title": spec.title,
        "lemma": l[i].id,
        "headword": l[i].citation,
        "gloss": l[i].glosses.first(),
        "row_feature": "gloss",
        "col_feature": "-",
        "rows": rows,
        "cols": [""],
        "cells": cells,
    }))
}

/// Every lesson's teaching section.
pub fn lesson_intros(c: &Curriculum, corpus: &dyn Corpus, orth: &dyn Orthography, morph: &dyn Morphology, stats: &CorpusStats, vocab: &[LessonVocab]) -> Value {
    let l = morph.lemmas();
    let lessons: Vec<Value> = c
        .lesson
        .iter()
        .zip(vocab)
        .map(|(lesson, v)| {
            let tables: Vec<Value> = lesson
                .table
                .iter()
                .filter_map(|t| match t.kind.as_deref() {
                    Some("usage") => usage_table(t, corpus, orth, morph, stats, &v.new),
                    _ => table(t, morph, stats, &v.new),
                })
                .collect();
            let words: Vec<Value> = v
                .new
                .iter()
                .map(|&i| {
                    let mut w = json!({ "lemma": l[i].id, "headword": l[i].citation, "pos": format!("{:?}", l[i].pos).to_lowercase(), "gloss": l[i].glosses.first(), "count": stats.lemma_count[i].round() });
                    // A reading aid for scripts that don't spell their sounds (pinyin for Chinese).
                    if let Some(r) = l[i].meta.get("reading") {
                        w["reading"] = json!(r);
                    }
                    w
                })
                .collect();
            json!({
                "number": lesson.number,
                "topic": lesson.topic,
                "explain": lesson.explain,
                "tables": tables,
                "words": words,
            })
        })
        .collect();
    Value::Array(lessons)
}
