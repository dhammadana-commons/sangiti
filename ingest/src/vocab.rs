//! Pick each lesson's new vocabulary: the most frequent lemmas in the target text whose
//! inflection class the curriculum has taught by that lesson.

use crate::curriculum::{bind, Curriculum, Lesson, VocabRule};
use crate::generate::{bindings, variables};
use crate::freq::CorpusStats;
use crate::model::{Lemma, Pos};
use crate::morph::Morphology;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct LessonVocab {
    pub lesson: u32,
    pub new: Vec<usize>,
    pub cumulative: Vec<usize>,
}

pub fn meta_matches(l: &Lemma, require: &BTreeMap<String, String>) -> bool {
    require.iter().all(|(k, v)| l.meta.get(k) == Some(v))
}

/// Why a lemma can't be vocabulary for this rule, or None if it can.
pub fn exclusion(l: &Lemma, rule: &VocabRule) -> Option<&'static str> {
    if l.pos != rule.pos {
        return Some("pos");
    }
    if !rule.words.is_empty() {
        if !rule.words.contains(&l.citation) {
            return Some("not among the lesson's named words");
        }
    } else if !rule.classes.is_empty() && !rule.classes.contains(&l.class) {
        return Some("class not taught");
    }
    if l.is_name {
        return Some("proper name");
    }
    if l.meta.contains_key("not_a_word") {
        return Some("not an independent word");
    }
    if !rule.allow_compounds && l.meta.contains_key("compound") {
        return Some("compound");
    }
    let Some(g) = l.glosses.first() else { return Some("no gloss") };
    // "be" glosses (copulas, passives: "is said to be") need a complement the templates can't give.
    if l.pos == Pos::Verb && matches!(g.split_whitespace().next(), None | Some("be")) {
        return Some("verb gloss empty or copular");
    }
    if !meta_matches(l, &rule.require_meta) {
        return Some("metadata filter");
    }
    None
}

/// How often the forms a lesson's templates would ask of this lemma occur in the target
/// text: a verb taught for its present tense ranks by its present forms, not by its
/// participles. None when no template of the lesson has a slot for this part of speech.
fn taught_forms_count(lesson: &Lesson, lemma: &Lemma, i: usize, morph: &dyn Morphology, stats: &CorpusStats) -> Option<u64> {
    let (seen, any) = taught(lesson, lemma, i, morph);
    any.then(|| seen.iter().map(|f| stats.form_count.get(f).copied().unwrap_or(0) as u64).sum())
}

fn taught_forms(lesson: &Lesson, lemma: &Lemma, i: usize, morph: &dyn Morphology) -> HashSet<String> {
    taught(lesson, lemma, i, morph).0
}

/// The forms a lesson's templates would generate for this lemma, and whether any template
/// has a slot for it at all.
fn taught(lesson: &Lesson, lemma: &Lemma, i: usize, morph: &dyn Morphology) -> (HashSet<String>, bool) {
    let mut seen: HashSet<String> = HashSet::new();
    let mut any = false;
    for t in &lesson.template {
        for slot in t.slots.iter().filter(|s| s.literal.is_none() && s.pos == Some(lemma.pos) && meta_matches(lemma, &s.require_meta)) {
            any = true;
            for b in bindings(&variables(t)) {
                let want = bind(&slot.features, &b);
                if slot.agree.is_some() {
                    // Case, number and gender come from the noun at build time: any will do.
                    for (f, have) in morph.paradigm(i) {
                        if want.iter().all(|(k, v)| have.get(k) == Some(v)) {
                            seen.insert(f);
                        }
                    }
                } else {
                    for f in morph.generate(i, &want) {
                        seen.insert(f);
                    }
                }
            }
        }
    }
    (seen, any)
}

pub fn select(c: &Curriculum, morph: &dyn Morphology, stats: &CorpusStats) -> Vec<LessonVocab> {
    let lemmas = morph.lemmas();
    // Homonyms (dhamma 1.01, 1.02… in DPD) share their tokens, so the corpus count is split
    // between them; a word's rank is the total over its homonyms of the same part of speech.
    let mut group_total: HashMap<(&str, Pos), f64> = HashMap::new();
    for (i, l) in lemmas.iter().enumerate() {
        *group_total.entry((l.citation.as_str(), l.pos)).or_default() += stats.lemma_count[i];
    }
    let rank = |i: usize| group_total[&(lemmas[i].citation.as_str(), lemmas[i].pos)];
    let mut order: Vec<usize> = (0..lemmas.len()).filter(|&i| stats.lemma_count[i] > 0.0).collect();
    order.sort_by(|&a, &b| rank(b).total_cmp(&rank(a)).then(stats.lemma_count[b].total_cmp(&stats.lemma_count[a])).then(a.cmp(&b)));
    let mut chosen: Vec<usize> = Vec::new();
    // A citation form shared with a proper name (ānanda "joy" / Ānanda) is excluded: the
    // corpus counts can't tell the homonyms apart, and the name usually dominates.
    let mut citations: HashSet<String> = lemmas.iter().filter(|l| l.is_name && !c.vocabulary.allow_name_homonyms.contains(&l.citation)).map(|l| l.citation.clone()).collect();
    let excluded = |l: &Lemma| c.vocabulary.exclude.iter().any(|x| *x == l.headword || *x == l.citation);
    // Surface forms of words already chosen: a second lemma that shares them (DCS has both
    // dṛś and paś for paśyati) would teach the same word twice.
    let mut taken_forms: HashSet<String> = HashSet::new();
    // Function words named by a lesson (`words = [...]`) are kept for that lesson, not
    // picked earlier by frequency.
    let named: HashSet<&str> = c.lesson.iter().flat_map(|l| l.vocab.iter().flat_map(|r| r.words.iter().map(String::as_str))).collect();
    let mut out = Vec::new();
    for lesson in &c.lesson {
        let mut new = Vec::new();
        for rule in &lesson.vocab {
            // Most frequent roots first (all forms of the root counted). A root whose forms
            // taught in this lesson never occur in the text waits: it would have no
            // attested exercises here, and comes back in the lesson that teaches its forms.
            let mut ranked: Vec<(u64, usize)> = order
                .iter()
                .filter(|&&i| exclusion(&lemmas[i], rule).is_none() && !chosen.contains(&i))
                .filter(|&&i| !rule.words.is_empty() || !named.contains(lemmas[i].citation.as_str()))
                .map(|&i| (taught_forms_count(lesson, &lemmas[i], i, morph, stats).unwrap_or(1), i))
                .collect();
            ranked.sort_by(|a, b| (b.0 > 0).cmp(&(a.0 > 0))); // stable: keeps root-frequency order
            let mut taken = 0;
            for &(_, i) in &ranked {
                if taken == rule.count {
                    break;
                }
                let l = &lemmas[i];
                // Homonyms share every form, so a learner can't tell them apart: one per citation form.
                if chosen.contains(&i) || citations.contains(&l.citation) || excluded(l) || exclusion(l, rule).is_some() {
                    continue;
                }
                let forms = taught_forms(lesson, l, i, morph);
                if forms.iter().any(|f| taken_forms.contains(f)) {
                    continue;
                }
                taken_forms.extend(forms);
                chosen.push(i);
                citations.insert(l.citation.clone());
                new.push(i);
                taken += 1;
            }
        }
        out.push(LessonVocab { lesson: lesson.number, new, cumulative: chosen.clone() });
    }
    out
}
