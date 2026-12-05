//! Lemmatise a corpus and count lemma frequencies and noun–verb co-occurrences.

use crate::model::{Analysis, Pos};
use crate::morph::Morphology;
use crate::text::{Corpus, Orthography};
use std::collections::{HashMap, HashSet};

/// Feature that carries a noun's syntactic role (case, for inflected languages).
pub const ROLE_FEATURE: &str = "case";

#[derive(Default)]
pub struct CorpusStats {
    /// Lemma frequency. A token with k candidate lemmas adds 1/k to each.
    pub lemma_count: Vec<f64>,
    /// Number of segments each lemma occurs in.
    pub lemma_segments: Vec<u32>,
    /// Exact surface-form counts (normalised).
    pub form_count: HashMap<String, u32>,
    pub tokens: u64,
    pub known: u64,
    pub ambiguous: u64,
    pub via_sandhi: u64,
    pub via_enclitic_list: u64,
    pub unknown: HashMap<String, u32>,
    /// (noun lemma, role value, verb lemma) -> segments where a noun form with that role
    /// and a third-person verb form of the verb both occur.
    pub cooc: HashMap<(usize, String, usize), u32>,
}

/// Distinct normalised tokens of a corpus, plus their unsandhi candidates, for indexing.
pub fn vocabulary(corpus: &dyn Corpus, orth: &dyn Orthography) -> HashSet<String> {
    let mut v = HashSet::new();
    for s in corpus.segments() {
        for t in orth.tokenise(&s.text) {
            for c in orth.unsandhi(&t) {
                v.insert(c);
            }
            v.insert(t);
        }
    }
    v
}

pub fn analyse_corpus(corpus: &dyn Corpus, orth: &dyn Orthography, morph: &dyn Morphology) -> CorpusStats {
    let n = morph.lemmas().len();
    let mut st = CorpusStats { lemma_count: vec![0.0; n], lemma_segments: vec![0; n], ..Default::default() };
    let lemmas = morph.lemmas();
    // Candidate lemma sets per token occurrence, for the weighting pass below.
    let mut occurrences: Vec<Vec<usize>> = Vec::new();
    for seg in corpus.segments() {
        let mut seen: HashSet<usize> = HashSet::new();
        let mut nouns: HashSet<(usize, String)> = HashSet::new();
        let mut verbs: HashSet<usize> = HashSet::new();
        for tok in orth.tokenise(&seg.text) {
            st.tokens += 1;
            *st.form_count.entry(tok.clone()).or_default() += 1;
            let mut analyses: &[Analysis] = morph.analyse(&tok);
            let mut sandhi = false;
            if analyses.is_empty() {
                for c in orth.unsandhi(&tok) {
                    let a = morph.analyse(&c);
                    if !a.is_empty() {
                        analyses = a;
                        sandhi = true;
                        break;
                    }
                }
            }
            if analyses.is_empty() {
                *st.unknown.entry(tok).or_default() += 1;
                continue;
            }
            st.known += 1;
            if sandhi {
                st.via_sandhi += 1;
            }
            if analyses.iter().all(|a| a.features.is_none()) {
                st.via_enclitic_list += 1;
            }
            let mut cands: Vec<usize> = analyses.iter().map(|a| a.lemma).collect();
            cands.sort();
            cands.dedup();
            if cands.len() > 1 {
                st.ambiguous += 1;
            }
            seen.extend(cands.iter().copied());
            occurrences.push(cands);
            for a in analyses {
                let Some(f) = &a.features else { continue };
                match lemmas[a.lemma].pos {
                    // Languages without case (Chinese) pair nouns and verbs that share a
                    // segment, with an empty role. Verbs without person (Tibetan) count
                    // in their finite, statement form (mood = ind).
                    Pos::Noun => {
                        nouns.insert((a.lemma, f.get(ROLE_FEATURE).cloned().unwrap_or_default()));
                    }
                    Pos::Verb if f.get("person").map(|p| p == "3rd").unwrap_or(f.is_empty() || f.get("mood").map(|m| m == "ind").unwrap_or(false)) => {
                        verbs.insert(a.lemma);
                    }
                    _ => {}
                }
            }
        }
        for l in seen {
            st.lemma_segments[l] += 1;
        }
        for (noun, role) in &nouns {
            for &verb in &verbs {
                *st.cooc.entry((*noun, role.clone(), verb)).or_default() += 1;
            }
        }
    }
    // Ambiguous tokens are shared out in proportion to each candidate's current estimate,
    // starting from its unambiguous occurrences (a few rounds of EM). A rare homograph
    // ("aha", day) then doesn't inherit half the count of a common word ("ahaṃ", I).
    let mut weight = vec![0.0f64; n];
    for c in &occurrences {
        if c.len() == 1 {
            weight[c[0]] += 1.0;
        }
    }
    for _ in 0..5 {
        let mut next = vec![0.0f64; n];
        for c in &occurrences {
            let total: f64 = c.iter().map(|&l| weight[l] + EM_PRIOR).sum();
            for &l in c {
                next[l] += (weight[l] + EM_PRIOR) / total;
            }
        }
        weight = next;
    }
    st.lemma_count = weight;
    st
}

/// Pseudo-count so lemmas with no unambiguous occurrence still get a share.
const EM_PRIOR: f64 = 0.5;
