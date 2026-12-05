//! Morphology interface plus a generic stem + ending implementation.
//!
//! `ParadigmMorphology` covers any language whose inflection can be written as
//! "stem + ending, per paradigm class" (Pāli via DPD, and in principle Latin, Greek or
//! Sanskrit paradigm tables). Languages that need something else (e.g. Akkadian root
//! and pattern morphology) implement `Morphology` directly.

use crate::model::{Analysis, Features, Lemma};
use std::collections::{HashMap, HashSet};

pub trait Morphology {
    fn lemmas(&self) -> &[Lemma];
    /// All analyses of a normalised surface form.
    fn analyse(&self, form: &str) -> &[Analysis];
    /// Every form of `lemma` whose features match `want` exactly (see `features_match`).
    fn generate(&self, lemma: usize, want: &Features) -> Vec<String>;
    /// Every (form, features) pair of a lemma.
    fn paradigm(&self, lemma: usize) -> Vec<(String, Features)>;
}

/// `have` matches `want` when every wanted key has the wanted value, and every other key
/// in `have` is an inherent feature of the lemma (so e.g. reflexive-voice forms are not
/// returned when the active voice was asked for by leaving `voice` unset).
pub fn features_match(have: &Features, want: &Features, inherent: &Features) -> bool {
    want.iter().all(|(k, v)| have.get(k) == Some(v))
        && have
            .keys()
            .all(|k| want.contains_key(k) || inherent.contains_key(k))
}

/// One row of a paradigm table: alternative endings sharing one feature bundle.
#[derive(Debug, Clone)]
pub struct ParadigmRow {
    pub endings: Vec<String>,
    pub features: Features,
    /// Which of the lemma's stems the endings attach to (0 for single-stem lexicons).
    pub stem: usize,
}

pub struct ParadigmMorphology {
    pub lemmas: Vec<Lemma>,
    /// Per lemma, its stems (one for DPD; up to four principal-part stems for Whitaker).
    /// None = the lemma lacks that stem (e.g. a defective verb); Some("") = endings are whole forms.
    pub stems: Vec<Vec<Option<String>>>,
    pub paradigms: HashMap<String, Vec<ParadigmRow>>,
    index: HashMap<String, Vec<Analysis>>,
    empty: Vec<Analysis>,
}

impl ParadigmMorphology {
    pub fn new(
        lemmas: Vec<Lemma>,
        stems: Vec<Vec<Option<String>>>,
        paradigms: HashMap<String, Vec<ParadigmRow>>,
    ) -> Self {
        assert_eq!(lemmas.len(), stems.len());
        Self { lemmas, stems, paradigms, index: HashMap::new(), empty: Vec::new() }
    }

    /// Morphology from attested forms only, for languages whose sources are annotated
    /// corpora rather than paradigm tables (a treebank gives form + lemma + features per
    /// token). Each lemma gets its own table of the forms seen; nothing is generated
    /// beyond them, so every form the pipeline produces is attested.
    pub fn attested(mut lemmas: Vec<Lemma>, forms: Vec<Vec<(String, Features)>>) -> Self {
        assert_eq!(lemmas.len(), forms.len());
        let mut paradigms = HashMap::new();
        for (l, fs) in lemmas.iter_mut().zip(forms) {
            if l.uninflected {
                continue;
            }
            let key = format!("attested:{}", l.id);
            l.meta.insert("paradigm".into(), key.clone());
            let rows = fs.into_iter().map(|(form, features)| ParadigmRow { endings: vec![form], features, stem: 0 }).collect();
            paradigms.insert(key, rows);
        }
        let stems = vec![vec![Some(String::new())]; lemmas.len()];
        Self::new(lemmas, stems, paradigms)
    }

    /// Index every generated form that occurs in `vocabulary` (the corpus's distinct
    /// tokens). Indexing only attested forms keeps memory small for large lexicons.
    pub fn build_index(&mut self, vocabulary: &HashSet<String>) {
        let mut index: HashMap<String, Vec<Analysis>> = HashMap::new();
        for lemma in 0..self.lemmas.len() {
            for (form, features) in self.paradigm(lemma) {
                if vocabulary.contains(&form) {
                    let a = Analysis { lemma, features: Some(features) };
                    let entry = index.entry(form).or_default();
                    if !entry.contains(&a) {
                        entry.push(a);
                    }
                }
            }
        }
        self.index = index;
    }

    /// Add analyses that map a form to a lemma without features (e.g. a source's list of
    /// forms with enclitics attached). Ignored when the form already has a full analysis
    /// for that lemma.
    pub fn add_untagged(&mut self, form: String, lemma: usize) {
        let entry = self.index.entry(form).or_default();
        if !entry.iter().any(|a| a.lemma == lemma) {
            entry.push(Analysis { lemma, features: None });
        }
    }
}

impl Morphology for ParadigmMorphology {
    fn lemmas(&self) -> &[Lemma] {
        &self.lemmas
    }

    fn analyse(&self, form: &str) -> &[Analysis] {
        self.index.get(form).map(|v| v.as_slice()).unwrap_or(&self.empty)
    }

    fn generate(&self, lemma: usize, want: &Features) -> Vec<String> {
        let l = &self.lemmas[lemma];
        let inherent = &l.inherent;
        if l.uninflected {
            return if features_match(inherent, want, inherent) { vec![l.citation.clone()] } else { Vec::new() };
        }
        // Same as filtering `paradigm()`, without building the whole table: a row's
        // features are the lemma's inherent ones overlaid with the row's own.
        let key = l.meta.get("paradigm").unwrap_or(&l.class);
        let Some(rows) = self.paradigms.get(key) else { return Vec::new() };
        let mut out = Vec::new();
        for row in rows {
            let ok = want.iter().all(|(k, v)| row.features.get(k).or_else(|| inherent.get(k)) == Some(v)) && row.features.keys().all(|k| want.contains_key(k) || inherent.contains_key(k));
            if !ok {
                continue;
            }
            let Some(Some(stem)) = self.stems[lemma].get(row.stem) else { continue };
            for e in &row.endings {
                out.push(format!("{stem}{e}"));
            }
        }
        out
    }

    fn paradigm(&self, lemma: usize) -> Vec<(String, Features)> {
        let l = &self.lemmas[lemma];
        if l.uninflected {
            return vec![(l.citation.clone(), l.inherent.clone())];
        }
        // `meta.paradigm` overrides the class as the table key (attested-form lexicons
        // keep a teaching class like `o masc` while each lemma has its own table).
        let key = l.meta.get("paradigm").unwrap_or(&l.class);
        let Some(rows) = self.paradigms.get(key) else { return Vec::new() };
        let mut out = Vec::new();
        for row in rows {
            let Some(Some(stem)) = self.stems[lemma].get(row.stem) else { continue };
            let mut f = l.inherent.clone();
            f.extend(row.features.clone());
            for e in &row.endings {
                out.push((format!("{stem}{e}"), f.clone()));
            }
        }
        out
    }
}
