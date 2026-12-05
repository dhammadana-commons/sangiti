//! Language-neutral data model shared by every adapter.
//!
//! An adapter (see `lang/`) turns a language's sources into these types; everything
//! downstream (frequency, vocabulary, generation, verification, output) only sees them.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Grammatical features of one inflected form, e.g. {case: nom, number: sg, gender: masc}.
/// Keys and values are plain strings so a new language needs no code changes here.
pub type Features = BTreeMap<String, String>;

/// Coarse part of speech, used by curricula to pick slots. Finer classes live in `Lemma::class`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Pos {
    Noun,
    Verb,
    Adjective,
    Pronoun,
    /// Inflected article; filled by agreement with a noun slot (see `Slot::agree`).
    Article,
    Particle,
    Other,
}

/// One dictionary headword.
#[derive(Debug, Clone, Serialize)]
pub struct Lemma {
    /// Stable id, prefixed by its source, e.g. `dpd:47031`.
    pub id: String,
    /// Headword as the source writes it, e.g. `purisa 1`.
    pub headword: String,
    /// Headword without homonym numbers, e.g. `purisa`.
    pub citation: String,
    pub pos: Pos,
    /// Inflection class (paradigm id), e.g. `a masc` or `ati pr`. Empty if uninflected.
    pub class: String,
    /// Features every form of this lemma shares (e.g. gender for nouns).
    pub inherent: Features,
    /// English glosses, best first.
    pub glosses: Vec<String>,
    /// Source-specific facts curricula may filter on (e.g. `trans` = `trans`).
    pub meta: BTreeMap<String, String>,
    /// True for proper names and other entries unsuitable as general vocabulary.
    pub is_name: bool,
    /// True for words with a single, invariant form (the citation form).
    pub uninflected: bool,
}

/// One analysis of a surface form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Analysis {
    pub lemma: usize,
    /// None when the source can map the form to a lemma but not to features
    /// (e.g. forms with enclitics attached).
    pub features: Option<Features>,
}

/// One addressable unit of a source text (a sentence or verse line).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segment {
    /// Work id, e.g. `mn1`.
    pub text_id: String,
    /// Stable segment id from the source, e.g. `mn1:1.2`.
    pub segment_id: String,
    /// Normalised text (see `Orthography`).
    pub text: String,
    /// The text as the edition prints it (capitals, punctuation), for showing to learners.
    #[serde(default)]
    pub display: Option<String>,
}

/// Provenance for anything the pipeline reads. Every item carries the ids of its sources.
#[derive(Debug, Clone, Serialize)]
pub struct SourceInfo {
    pub id: String,
    pub name: String,
    pub licence: String,
    pub version: String,
    pub conditions: String,
}

pub fn features_from_pairs(pairs: &[(&str, &str)]) -> Features {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

pub fn features_label(f: &Features) -> String {
    f.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ")
}
