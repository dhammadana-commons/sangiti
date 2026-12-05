//! Literary (Classical and Buddhist) Chinese: CoNLL-U from `scripts/lzh-annotate.py`
//! (CBETA text, UD-Kanbun segmentation and tags, pypinyin readings) plus a terms file of
//! reviewed corrections.
//!
//! Chinese words don't inflect, so every lemma is uninflected: its only form is the word
//! itself and the morphology is a lookup. What the tools get wrong for Buddhist Chinese is
//! fixed from the terms file (`languages/lzh-terms.toml`): multi-character terms the
//! segmenter splits (般若, 涅槃, transliterated names) are merged back into one word, and a
//! word's part of speech, Mandarin reading and English gloss can be set. The terms file is
//! our own work (a proposal until a scholar reviews it), not copied from a dictionary.

use crate::model::{Features, Lemma, Pos, Segment, SourceInfo};
use crate::morph::ParadigmMorphology;
use crate::text::{Corpus, Orthography};
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

fn is_han(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x3134F)
}

pub struct ChineseOrthography;

impl Orthography for ChineseOrthography {
    fn normalise(&self, s: &str) -> String {
        s.nfc().collect::<String>().trim().to_string()
    }
    /// Segment text is the corpus's words separated by spaces (see `ChineseCorpus`).
    fn tokenise(&self, s: &str) -> Vec<String> {
        s.split_whitespace().filter(|w| w.chars().any(is_han)).map(str::to_string).collect()
    }
    fn unsandhi(&self, _token: &str) -> Vec<String> {
        Vec::new()
    }
    /// Chinese is written without spaces between words; a sentence ends with 。.
    fn sentence(&self, words: &[String]) -> String {
        format!("{}。", words.concat())
    }
    fn join_words(&self, words: &[String]) -> String {
        words.concat()
    }
}

/// One entry of the terms file.
#[derive(Debug, Deserialize, Clone)]
pub struct Term {
    pub word: String,
    /// noun, verb, adjective, pronoun, particle, other
    #[serde(default)]
    pub pos: Option<Pos>,
    /// Mandarin pinyin with tone marks, overriding the tool's (般若 bōrě, not bānruò).
    #[serde(default)]
    pub reading: Option<String>,
    /// English glosses, best first (our own wording).
    #[serde(default)]
    pub gloss: Option<String>,
    /// A proper name or a mantra syllable: readable (glossed) but never taught as vocabulary.
    #[serde(default)]
    pub name: bool,
    /// Takes an object ("attain nirvāṇa"): templates may ask for `trans = "yes"`.
    #[serde(default)]
    pub trans: bool,
    /// Semantic classes templates can select with `require_meta` (e.g.
    /// `affliction = "yes"`, or for verbs `takes = "goal"`), so generated sentences pair
    /// words that make sense together.
    #[serde(default)]
    pub meta: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub struct TermsFile {
    #[serde(default)]
    pub term: Vec<Term>,
}

impl TermsFile {
    pub fn load(path: &Path) -> Result<Self> {
        let s = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        toml::from_str(&s).with_context(|| format!("parsing {}", path.display()))
    }
}

/// One word after merging: form, UD part of speech, tool gloss and reading.
#[derive(Debug, Clone)]
struct Word {
    form: String,
    upos: String,
    gloss: Option<String>,
    reading: String,
}

pub struct ChineseCorpus {
    segments: Vec<Segment>,
    words: Vec<Vec<Word>>,
    info: SourceInfo,
}

fn kv(s: &str) -> BTreeMap<String, String> {
    s.split('|').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

impl ChineseCorpus {
    /// Load the annotated CoNLL-U and merge each run of tokens that spells a multi-character
    /// term (longest first). Segment ids are `text_id:sentence`; `# text` is kept as the
    /// display text (with the edition's punctuation).
    pub fn load(path: &Path, text_id: &str, info: SourceInfo, terms: &TermsFile) -> Result<Self> {
        let raw = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let multi: Vec<&Term> = {
            let mut m: Vec<&Term> = terms.term.iter().filter(|t| t.word.chars().count() > 1).collect();
            m.sort_by_key(|t| std::cmp::Reverse(t.word.chars().count()));
            m
        };
        let mut segments = Vec::new();
        let mut words = Vec::new();
        let (mut counter, mut display) = (String::new(), String::new());
        let mut toks: Vec<Word> = Vec::new();
        let flush = |counter: &mut String, display: &mut String, toks: &mut Vec<Word>, segments: &mut Vec<Segment>, words: &mut Vec<Vec<Word>>| {
            if toks.is_empty() {
                return;
            }
            let merged = merge(std::mem::take(toks), &multi);
            let n = segments.len() + 1;
            let id = if counter.is_empty() { format!("{text_id}:{n}") } else { format!("{text_id}:{counter}") };
            let text = merged.iter().map(|w| w.form.as_str()).collect::<Vec<_>>().join(" ");
            segments.push(Segment { text_id: text_id.into(), segment_id: id, text, display: (!display.is_empty()).then(|| display.clone()) });
            words.push(merged);
            counter.clear();
            display.clear();
        };
        for line in raw.lines() {
            if let Some(c) = line.strip_prefix("# sent_counter = ") {
                counter = c.trim().to_string();
            } else if let Some(t) = line.strip_prefix("# text = ") {
                display = t.trim().to_string();
            } else if line.starts_with('#') {
                continue;
            } else if line.trim().is_empty() {
                flush(&mut counter, &mut display, &mut toks, &mut segments, &mut words);
            } else {
                let c: Vec<&str> = line.split('\t').collect();
                if c.len() < 10 || c[0].contains('-') || c[3] == "PUNCT" {
                    continue;
                }
                let misc = kv(c[9]);
                toks.push(Word {
                    form: c[1].nfc().collect(),
                    upos: c[3].to_string(),
                    gloss: misc.get("Gloss").map(|g| g.replace('-', " ")),
                    reading: misc.get("Reading").cloned().unwrap_or_default(),
                });
            }
        }
        flush(&mut counter, &mut display, &mut toks, &mut segments, &mut words);
        if segments.is_empty() {
            bail!("no sentences in {}", path.display());
        }
        Ok(Self { segments, words, info })
    }

    /// Every word of the text, in order.
    fn all_words(&self) -> impl Iterator<Item = &Word> {
        self.words.iter().flatten()
    }
}

/// Merge runs of tokens that spell a listed term, longest term first.
fn merge(toks: Vec<Word>, multi: &[&Term]) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    let mut i = 0;
    'outer: while i < toks.len() {
        for t in multi {
            let mut s = String::new();
            for j in i..toks.len() {
                s.push_str(&toks[j].form);
                if s.len() > t.word.len() || !t.word.starts_with(s.as_str()) {
                    break;
                }
                if s == t.word {
                    let reading = toks[i..=j].iter().map(|w| w.reading.as_str()).collect::<String>();
                    out.push(Word { form: s, upos: "X".into(), gloss: None, reading });
                    i = j + 1;
                    continue 'outer;
                }
            }
        }
        out.push(toks[i].clone());
        i += 1;
    }
    out
}

impl Corpus for ChineseCorpus {
    fn info(&self) -> SourceInfo {
        self.info.clone()
    }
    fn segments(&self) -> &[Segment] {
        &self.segments
    }
}

fn pos_of(upos: &str) -> Pos {
    match upos {
        "NOUN" | "PROPN" => Pos::Noun,
        "VERB" => Pos::Verb,
        "ADJ" => Pos::Adjective,
        "PRON" => Pos::Pronoun,
        "NUM" | "SYM" | "X" => Pos::Other,
        _ => Pos::Particle, // ADV, PART, ADP, AUX, SCONJ, CCONJ, INTJ
    }
}

pub struct ChineseLexicon {
    pub morphology: ParadigmMorphology,
    pub info: SourceInfo,
    /// Words with no gloss from either the terms file or the tagger (reported, not taught).
    pub unglossed: Vec<String>,
}

impl ChineseLexicon {
    /// One lemma per distinct word form (Chinese words don't inflect; a word used as noun
    /// and verb, like 空 "empty, emptiness", is one word). Part of speech: the terms file,
    /// else the tagger's commonest tag for the form.
    pub fn build(corpus: &ChineseCorpus, terms: &TermsFile, info: SourceInfo) -> Self {
        let by_word: HashMap<&str, &Term> = terms.term.iter().map(|t| (t.word.as_str(), t)).collect();
        let mut order: Vec<String> = Vec::new();
        let mut tags: HashMap<String, BTreeMap<String, u32>> = HashMap::new();
        let mut glosses: HashMap<String, BTreeMap<String, u32>> = HashMap::new();
        let mut readings: HashMap<String, String> = HashMap::new();
        for w in corpus.all_words() {
            if !tags.contains_key(&w.form) {
                order.push(w.form.clone());
            }
            *tags.entry(w.form.clone()).or_default().entry(w.upos.clone()).or_default() += 1;
            if let Some(g) = &w.gloss {
                *glosses.entry(w.form.clone()).or_default().entry(g.clone()).or_default() += 1;
            }
            readings.entry(w.form.clone()).or_insert_with(|| w.reading.clone());
        }
        let commonest = |m: Option<&BTreeMap<String, u32>>| m.and_then(|m| m.iter().max_by_key(|(_, n)| **n).map(|(k, _)| k.clone()));
        let mut lemmas = Vec::new();
        let mut unglossed = Vec::new();
        for form in &order {
            let term = by_word.get(form.as_str());
            let upos = commonest(tags.get(form)).unwrap_or_default();
            let pos = term.and_then(|t| t.pos).unwrap_or_else(|| pos_of(&upos));
            let gloss = term.and_then(|t| t.gloss.clone()).or_else(|| commonest(glosses.get(form)));
            if gloss.is_none() {
                unglossed.push(form.clone());
            }
            let reading = term.and_then(|t| t.reading.clone()).unwrap_or_else(|| readings.get(form).cloned().unwrap_or_default());
            let mut meta = BTreeMap::new();
            if !reading.is_empty() {
                meta.insert("reading".to_string(), reading);
            }
            if term.map(|t| t.trans).unwrap_or(false) {
                meta.insert("trans".to_string(), "yes".to_string());
            }
            if let Some(t) = term {
                meta.insert("reviewed_term".to_string(), "yes".to_string());
                meta.extend(t.meta.clone());
            }
            lemmas.push(Lemma {
                id: format!("lzh:{form}"),
                headword: form.clone(),
                citation: form.clone(),
                pos,
                class: format!("{pos:?}").to_lowercase(),
                inherent: Features::new(),
                glosses: gloss.map(|g| g.split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default(),
                meta,
                is_name: term.map(|t| t.name).unwrap_or(false) || upos == "PROPN" && term.is_none(),
                uninflected: true,
            });
        }
        let forms = vec![Vec::new(); lemmas.len()];
        Self { morphology: ParadigmMorphology::attested(lemmas, forms), info, unglossed }
    }
}
