//! Lesson teaching sections: the curriculum's own explanation plus paradigm tables filled
//! from the morphology, and the lesson's new words. Written to `lessons.json` and loaded
//! into `lessons.intro`; the app shows them before a lesson's exercises.

use crate::curriculum::{Curriculum, TableSpec};
use crate::freq::CorpusStats;
use crate::morph::Morphology;
use crate::vocab::LessonVocab;
use serde_json::{json, Value};

/// Grammar order for feature values, so tables read the way grammars print them.
const ORDER: &[&str] = &[
    "nom", "voc", "acc", "ins", "instr", "dat", "abl", "gen", "loc",
    "1st", "2nd", "3rd",
    "sg", "du", "pl",
    "masc", "fem", "neut", "common",
    "pres", "pr", "impf", "fut", "aor", "perf", "plup", "futp", "imp", "opt",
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

/// Every lesson's teaching section.
pub fn lesson_intros(c: &Curriculum, morph: &dyn Morphology, stats: &CorpusStats, vocab: &[LessonVocab]) -> Value {
    let l = morph.lemmas();
    let lessons: Vec<Value> = c
        .lesson
        .iter()
        .zip(vocab)
        .map(|(lesson, v)| {
            let tables: Vec<Value> = lesson.table.iter().filter_map(|t| table(t, morph, stats, &v.new)).collect();
            let words: Vec<Value> = v
                .new
                .iter()
                .map(|&i| json!({ "lemma": l[i].id, "headword": l[i].citation, "pos": format!("{:?}", l[i].pos).to_lowercase(), "gloss": l[i].glosses.first(), "count": stats.lemma_count[i].round() }))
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
