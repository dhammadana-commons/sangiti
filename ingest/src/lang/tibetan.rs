//! Classical Tibetan: Unicode Tibetan (Uchen) orthography, Wylie (EWTS) romanisation as a
//! reading aid, and a lexicon built from a hand-tagged CoNLL-U corpus (the SOAS Classical
//! Tibetan Corpus: every token has a lemma, a UD part of speech and features).
//!
//! Tibetan writes grammatical particles as separate syllables (or fused onto the last
//! syllable of the word before: རྒྱལ་པོའི "of the king"). The corpus tags them as tokens of
//! their own. This adapter folds a content word and the particle that marks its role into
//! one "inflected form", so the generic engine can treat Tibetan like any language with
//! case endings:
//!
//! - noun (or pronoun, determiner, adjective) + case particle → `case = gen | agn | ter |
//!   all | loc | ela | abl | com`; a noun with no particle is `case = abs` (absolutive);
//! - verb + statement ending (སོ, ཏོ, འོ …) → `mood = ind`; + imperative particle (ཅིག,
//!   ཤིག) → `mood = imp`; verb + case particle → `case = …` as for nouns.
//!
//! The particles' spellings depend on the last letter of the word they follow, by rules
//! every grammar states (`particle`). Noun paradigms are generated from those rules
//! (`noun_paradigm`) and checked against the corpus in `report`; verb forms are the
//! attested ones, with tense from the corpus tags.

use crate::lang::pali::git_head;
use crate::model::{Features, Lemma, Pos, Segment, SourceInfo};
use crate::morph::ParadigmMorphology;
use crate::text::{Corpus, Orthography};
use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

pub const TSHEG: char = '\u{0F0B}';
const SHAD: char = '\u{0F0D}';

fn is_punct(c: char) -> bool {
    matches!(c as u32, 0x0F00..=0x0F14 | 0x0F34 | 0x0F36 | 0x0F38 | 0x0F3A..=0x0F3D) || c.is_whitespace() || c.is_ascii_punctuation()
}

pub struct TibetanOrthography;

impl Orthography for TibetanOrthography {
    /// NFC; the non-breaking tsheg (U+0F0C) becomes the ordinary one; leading and trailing
    /// tsheg and shad are dropped, so ཆོས་ and ཆོས are the same word.
    fn normalise(&self, s: &str) -> String {
        let t: String = s.nfc().map(|c| if c == '\u{0F0C}' { TSHEG } else { c }).collect();
        t.split_whitespace()
            .map(|w| w.trim_matches(|c: char| is_punct(c)))
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }
    /// Segment text is already split into words (spaces between words; tsheg inside them).
    fn tokenise(&self, s: &str) -> Vec<String> {
        s.split_whitespace()
            .map(|w| w.trim_matches(|c: char| is_punct(c)).to_string())
            .filter(|w| w.chars().any(is_letter))
            .collect()
    }
    fn unsandhi(&self, _t: &str) -> Vec<String> {
        Vec::new()
    }
    /// Words joined by tsheg, closed by a shad. After ང a tsheg is kept before the shad
    /// (ང་།), as Tibetan spelling requires.
    fn sentence(&self, words: &[String]) -> String {
        let s = self.join_words(words);
        if s.ends_with('ང') {
            format!("{s}{TSHEG}{SHAD}")
        } else {
            format!("{s}{SHAD}")
        }
    }
    fn join_words(&self, words: &[String]) -> String {
        words.join(&TSHEG.to_string())
    }
}

fn is_letter(c: char) -> bool {
    matches!(c as u32, 0x0F40..=0x0F6C | 0x0F90..=0x0FBC)
}

// ---------------------------------------------------------------- romanisation

const BASE: [&str; 45] = [
    "k", "kh", "g", "g+h", "ng", "c", "ch", "j", "", "ny", "T", "Th", "D", "D+h", "N", "t", "th", "d", "d+h", "n", "p", "ph", "b", "b+h", "m",
    "ts", "tsh", "dz", "dz+h", "w", "zh", "z", "'", "y", "r", "l", "sh", "Sh", "s", "h", "", "k+Sh", "R", "kk", "rr",
];

fn letter(c: char) -> Option<&'static str> {
    let u = c as u32;
    let i = match u {
        0x0F40..=0x0F6C => u - 0x0F40,
        0x0F90..=0x0FBC => u - 0x0F90,
        _ => return None,
    } as usize;
    match u {
        0x0FBA => Some("w"),
        0x0FBB => Some("y"),
        0x0FBC => Some("r"),
        0x0FAD => Some("w"),
        0x0FB8 => Some(""),
        _ => BASE.get(i).copied(),
    }
}

fn vowel(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{0F71}' => "A",
        '\u{0F72}' => "i",
        '\u{0F73}' => "I",
        '\u{0F74}' => "u",
        '\u{0F75}' => "U",
        '\u{0F7A}' => "e",
        '\u{0F7B}' => "ai",
        '\u{0F7C}' => "o",
        '\u{0F7D}' => "au",
        '\u{0F80}' => "-i",
        '\u{0F81}' => "-I",
        _ => return None,
    })
}

fn mark(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{0F7E}' => "M",
        '\u{0F7F}' => "H",
        '\u{0F82}' => "~M`",
        '\u{0F83}' => "~M",
        '\u{0F84}' => "?",
        _ => return None,
    })
}

/// Letters that can stand before a root letter as a prefix, with the roots each allows.
fn prefix_allows(prefix: &str, root: &str) -> bool {
    let ok: &[&str] = match prefix {
        "g" => &["c", "ny", "t", "d", "n", "ts", "zh", "z", "y", "sh", "s"],
        "d" => &["k", "g", "ng", "p", "b", "m"],
        "b" => &["k", "g", "c", "t", "d", "ts", "zh", "z", "sh", "s", "r", "l"],
        "m" => &["kh", "g", "ng", "ch", "j", "ny", "th", "d", "n", "tsh", "dz"],
        "'" => &["kh", "g", "ch", "j", "th", "d", "ph", "b", "tsh", "dz"],
        _ => &[],
    };
    ok.contains(&root)
}

/// One stack: a base letter with any letters written below it, then vowel signs and marks.
#[derive(Default, Debug)]
struct Stack {
    letters: Vec<&'static str>,
    vowels: String,
    marks: String,
}

/// One syllable (the text between two tsheg) in Wylie. The inherent vowel `a` goes after
/// the root letter, found by the usual rules when no vowel sign marks it: a stacked letter
/// is the root; otherwise the second letter is when the first is a valid prefix for it
/// (དམག dmag, འགལ 'gal), else the first (གངས gangs, དག dag).
fn syllable_wylie(s: &str) -> String {
    let mut stacks: Vec<Stack> = Vec::new();
    let mut other = String::new();
    for c in s.chars() {
        let u = c as u32;
        if (0x0F40..=0x0F6C).contains(&u) {
            stacks.push(Stack { letters: vec![letter(c).unwrap_or("?")], ..Default::default() });
        } else if (0x0F90..=0x0FBC).contains(&u) {
            match stacks.last_mut() {
                Some(st) => st.letters.push(letter(c).unwrap_or("?")),
                None => stacks.push(Stack { letters: vec![letter(c).unwrap_or("?")], ..Default::default() }),
            }
        } else if let Some(v) = vowel(c) {
            match stacks.last_mut() {
                Some(st) => st.vowels.push_str(v),
                None => other.push_str(v),
            }
        } else if let Some(m) = mark(c) {
            match stacks.last_mut() {
                Some(st) => st.marks.push_str(m),
                None => other.push_str(m),
            }
        } else if (0x0F20..=0x0F29).contains(&u) {
            other.push(char::from_digit(u - 0x0F20, 10).unwrap_or('?'));
        } else {
            other.push(c);
        }
    }
    if stacks.is_empty() {
        return other;
    }
    let has_vowel = stacks.iter().any(|s| !s.vowels.is_empty());
    let n = stacks.len();
    let root = if has_vowel {
        None
    } else if let Some(i) = stacks.iter().position(|s| s.letters.len() > 1) {
        Some(i)
    } else if (n == 3 && stacks[2].letters == ["'"]) || (n >= 3 && prefix_allows(stacks[0].letters[0], stacks[1].letters[0])) {
        Some(1)
    } else {
        Some(0)
    };
    let mut out = String::new();
    for (k, st) in stacks.iter().enumerate() {
        let mut body = st.letters.concat();
        // A subjoined letter after a base needs no '+' when the pair is a Tibetan stack;
        // Sanskrit stacks (d+h) are written without '+' too where unambiguous (dh).
        if st.letters.len() > 1 {
            body = st.letters.iter().map(|l| l.replace('+', "")).collect::<Vec<_>>().concat();
        }
        // g.y: a prefix ག before a root ཡ, which "gy" would read as ག with ཡ below.
        if k == 1 && stacks[0].letters == ["g"] && st.letters[0] == "y" && stacks[0].vowels.is_empty() {
            out.push('.');
        }
        out.push_str(&body.replace('+', ""));
        if !st.vowels.is_empty() {
            // ཨ carries its vowel alone (ཨོ "o"); a long vowel sign joins the next one (ཱི "I").
            let v = match st.vowels.as_str() {
                "Ai" => "I",
                "Au" => "U",
                "A-i" => "-I",
                v => v,
            };
            out.push_str(v);
        } else if root == Some(k) {
            out.push('a');
        }
        out.push_str(&st.marks);
    }
    out.push_str(&other);
    out
}

/// Unicode Tibetan to Wylie (EWTS), syllable by syllable: tsheg becomes a space, shad "/".
/// Used only as a reading aid shown under the Tibetan; the course is taught in Uchen.
pub fn wylie(s: &str) -> String {
    let mut out = String::new();
    let mut syl = String::new();
    let flush = |syl: &mut String, out: &mut String| {
        if !syl.is_empty() {
            if !out.is_empty() && !out.ends_with(' ') && !out.ends_with('/') {
                out.push(' ');
            }
            out.push_str(&syllable_wylie(syl));
            syl.clear();
        }
    };
    for c in s.nfc() {
        match c {
            TSHEG | '\u{0F0C}' => {
                flush(&mut syl, &mut out);
                out.push(' ');
            }
            SHAD | '\u{0F0E}' => {
                flush(&mut syl, &mut out);
                out.push('/');
            }
            c if c.is_whitespace() => {
                flush(&mut syl, &mut out);
                out.push(' ');
            }
            c => syl.push(c),
        }
    }
    flush(&mut syl, &mut out);
    out.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------- particles

/// How a word ends, which decides the spelling of the particle after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Final {
    /// A vowel, or the silent འ that marks one (དགའ).
    Vowel,
    /// Ends in འ (the particle replaces it: དགའ + འི → དགའི).
    A,
    Letter(char),
}

/// The last letter of a word's last syllable, as Tibetan grammar counts it.
pub fn final_of(word: &str) -> Final {
    let syl = word.trim_end_matches(|c: char| is_punct(c)).rsplit(TSHEG).next().unwrap_or("");
    let chars: Vec<char> = syl.chars().collect();
    let Some(&last) = chars.last() else { return Final::Vowel };
    if vowel(last).is_some() {
        return Final::Vowel;
    }
    let stacks = chars.iter().filter(|c| (0x0F40..=0x0F6C).contains(&(**c as u32))).count();
    let has_vowel = chars.iter().any(|c| vowel(*c).is_some());
    let base_final = (0x0F40..=0x0F6C).contains(&(last as u32));
    // One stack and no vowel sign: the inherent a is the last sound (ཀ ka, སྐྱ skya).
    if !base_final || (stacks == 1 && !has_vowel) {
        return Final::Vowel;
    }
    if last == 'འ' {
        return Final::A;
    }
    // A second suffix (ས after ག ང བ མ): the rules follow ས.
    Final::Letter(last)
}

/// Spellings of a particle after a word with the given ending. `Some(true)` in the second
/// field means the particle fuses onto the last syllable (no tsheg before it).
pub fn particle(kind: &str, fin: Final) -> Vec<(&'static str, bool)> {
    use Final::*;
    let after_vowel = matches!(fin, Vowel | A);
    let l = match fin {
        Letter(c) => c,
        _ => '\0',
    };
    match kind {
        // Genitive: གི after ག ང; ཀྱི after ད བ ས; གྱི after ན མ ར ལ; འི (or ཡི) after a vowel.
        "gen" => match l {
            'ག' | 'ང' => vec![("གི", false)],
            'ད' | 'བ' | 'ས' => vec![("ཀྱི", false)],
            'ན' | 'མ' | 'ར' | 'ལ' => vec![("གྱི", false)],
            _ if after_vowel => vec![("འི", true), ("ཡི", false)],
            _ => vec![],
        },
        // Agentive: the genitive plus ས; after a vowel, a fused ས (or ཡིས).
        "agn" => match l {
            'ག' | 'ང' => vec![("གིས", false)],
            'ད' | 'བ' | 'ས' => vec![("ཀྱིས", false)],
            'ན' | 'མ' | 'ར' | 'ལ' => vec![("གྱིས", false)],
            _ if after_vowel => vec![("ས", true), ("ཡིས", false)],
            _ => vec![],
        },
        // Terminative: སུ after ས; ཏུ after ག བ; དུ after ང ད ན མ ར ལ; ར (or རུ) after a vowel.
        "ter" => match l {
            'ས' => vec![("སུ", false)],
            'ག' | 'བ' => vec![("ཏུ", false)],
            'ང' | 'ད' | 'མ' => vec![("དུ", false)],
            // After ན ར ལ, old texts often write ཏུ (the lost second suffix ད, "da-drag").
            'ན' | 'ར' | 'ལ' => vec![("དུ", false), ("ཏུ", false)],
            _ if after_vowel => vec![("ར", true), ("རུ", false)],
            _ => vec![],
        },
        "all" => vec![("ལ", false)],
        "loc" => vec![("ན", false)],
        "ela" => vec![("ནས", false)],
        "abl" => vec![("ལས", false)],
        "com" => vec![("དང", false)],
        // Statement ending: the last letter again + ོ (སོ); འོ after a vowel; ཏོ after ན ར ལ
        // that once had the second suffix ད (གྱུར་ཏོ).
        "ind" => match l {
            'ག' => vec![("གོ", false)],
            'ང' => vec![("ངོ", false)],
            'ད' => vec![("དོ", false)],
            'ན' => vec![("ནོ", false), ("ཏོ", false)],
            'བ' => vec![("བོ", false)],
            'མ' => vec![("མོ", false)],
            'ར' => vec![("རོ", false), ("ཏོ", false)],
            'ལ' => vec![("ལོ", false), ("ཏོ", false)],
            'ས' => vec![("སོ", false)],
            _ if after_vowel => vec![("འོ", false)],
            _ => vec![],
        },
        // Imperative: ཅིག after ག ད བ; ཤིག after ས; ཞིག otherwise.
        "imp" => match l {
            'ག' | 'ད' | 'བ' => vec![("ཅིག", false)],
            'ན' | 'ར' | 'ལ' => vec![("ཞིག", false), ("ཅིག", false)],
            'ས' => vec![("ཤིག", false)],
            _ => vec![("ཞིག", false)],
        },
        _ => vec![],
    }
}

/// Attach a particle to a word: fused particles join the last syllable (replacing a final
/// འ: མཐའ + ར → མཐར, དགའ + འི → དགའི), others follow a tsheg.
pub fn attach(word: &str, p: &str, fused: bool) -> String {
    if fused {
        let base = if word.ends_with('འ') && (p.starts_with('འ') || stacks(word) > 1) { &word[..word.len() - 'འ'.len_utf8()] } else { word };
        format!("{base}{p}")
    } else {
        format!("{word}{TSHEG}{p}")
    }
}

fn stacks(word: &str) -> usize {
    word.rsplit(TSHEG).next().unwrap_or("").chars().filter(|c| (0x0F40..=0x0F6C).contains(&(*c as u32))).count()
}

pub const NOUN_CASES: [&str; 9] = ["abs", "gen", "agn", "ter", "all", "loc", "ela", "abl", "com"];

/// Every case form of a noun, from the particle rules.
pub fn noun_paradigm(citation: &str) -> Vec<(String, Features)> {
    let fin = final_of(citation);
    let mut out = Vec::new();
    for case in NOUN_CASES {
        let f: Features = [("case".to_string(), case.to_string())].into_iter().collect();
        if case == "abs" {
            out.push((citation.to_string(), f));
            continue;
        }
        for (p, fused) in particle(case, fin) {
            out.push((attach(citation, p, fused), f.clone()));
        }
    }
    out
}

/// The teaching class of a noun: which set of particle spellings it takes.
pub fn noun_class(citation: &str) -> &'static str {
    match final_of(citation) {
        Final::Vowel | Final::A => "vowel",
        Final::Letter('ག') | Final::Letter('ང') => "g ng",
        Final::Letter('ད') | Final::Letter('བ') | Final::Letter('ས') => "d b s",
        Final::Letter(_) => "n m r l",
    }
}

// ---------------------------------------------------------------- corpus

/// One token of the corpus after folding particles into their hosts.
#[derive(Debug, Clone)]
pub struct TWord {
    pub form: String,
    pub lemma: String,
    pub upos: String,
    /// Feature readings (several when the tag is ambiguous: Tense=Past/Pres).
    pub readings: Vec<Features>,
    pub segment: usize,
    /// For verbs: an agentive-marked word stands between the previous verb and this one.
    pub agent_before: bool,
}

struct Tok {
    form: String,
    lemma: String,
    upos: String,
    feats: BTreeMap<String, String>,
}

fn kv(s: &str) -> BTreeMap<String, String> {
    if s == "_" || s.is_empty() {
        return BTreeMap::new();
    }
    s.split('|').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

const CASES: [(&str, &str); 8] = [("Gen", "gen"), ("Agn", "agn"), ("Ter", "ter"), ("All", "all"), ("Loc", "loc"), ("Ela", "ela"), ("Abl", "abl"), ("Com", "com")];

fn host(upos: &str) -> bool {
    matches!(upos, "NOUN" | "PROPN" | "PRON" | "DET" | "ADJ" | "NUM" | "VERB" | "AUX")
}

fn verb_readings(feats: &BTreeMap<String, String>) -> Vec<Features> {
    let mut base = Features::new();
    if feats.get("VerbForm").map(String::as_str) == Some("Vnoun") {
        base.insert("form".into(), "vnoun".into());
    }
    if feats.get("Polarity").map(String::as_str) == Some("Neg") {
        base.insert("polarity".into(), "neg".into());
    }
    let mut tenses: Vec<String> = feats.get("Tense").map(|t| t.split('/').map(|x| x.to_lowercase()).collect()).unwrap_or_default();
    if feats.get("Mood").map(String::as_str) == Some("Imp") {
        tenses = vec!["imp".into()];
    }
    if tenses.is_empty() {
        return vec![base];
    }
    tenses
        .into_iter()
        .map(|t| {
            let mut f = base.clone();
            f.insert("tense".into(), t);
            f
        })
        .collect()
}

pub struct TibetanCorpus {
    segments: Vec<Segment>,
    pub words: Vec<TWord>,
    info: SourceInfo,
    /// Particle tokens folded into a host, and how many of their spellings the rules predict.
    pub folded: u64,
    pub predicted: u64,
    pub mispredicted: HashMap<String, u32>,
}

/// The citation form of a corpus lemma: `གྱི་√case` → `གྱི`.
pub fn citation(lemma: &str) -> String {
    let l = lemma.split('√').next().unwrap_or(lemma);
    TibetanOrthography.normalise(l)
}

impl TibetanCorpus {
    /// Load a CTC CoNLL-U file. Segments are its sentences (shad-delimited units) with the
    /// corpus's own ids (`mdzangs_blun:129a:T24`: folio and token number in the Derge print).
    pub fn load(path: &Path, text_id: &str, info: SourceInfo) -> Result<Self> {
        let orth = TibetanOrthography;
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let mut segments = Vec::new();
        let mut words = Vec::new();
        let (mut folded, mut predicted) = (0u64, 0u64);
        let mut mispredicted: HashMap<String, u32> = HashMap::new();
        let mut id = String::new();
        let mut display = String::new();
        let mut toks: Vec<Tok> = Vec::new();
        let mut flush = |id: &str, display: &str, toks: &mut Vec<Tok>, segments: &mut Vec<Segment>, words: &mut Vec<TWord>| {
            if toks.iter().all(|t| t.upos == "PUNCT") {
                toks.clear();
                return;
            }
            let k = segments.len();
            let mut out: Vec<TWord> = Vec::new();
            let mut i = 0;
            let mut agent = false;
            while i < toks.len() {
                let t = &toks[i];
                if t.upos == "PUNCT" {
                    i += 1;
                    continue;
                }
                let mut form = t.form.clone();
                let mut readings = if matches!(t.upos.as_str(), "VERB" | "AUX") { verb_readings(&t.feats) } else { vec![Features::new()] };
                let noun_like = matches!(t.upos.as_str(), "NOUN" | "PROPN" | "PRON" | "DET" | "ADJ" | "NUM");
                let mut case = None;
                let mut mood = None;
                if host(&t.upos) {
                    if let Some(n) = toks.get(i + 1) {
                        let c = n.feats.get("Case").and_then(|c| CASES.iter().find(|(u, _)| u == c)).map(|(_, v)| *v);
                        let m = n.feats.get("Mood").map(String::as_str);
                        if n.upos == "ADP" && c.is_some() {
                            case = c;
                        } else if n.upos == "PART" && matches!(t.upos.as_str(), "VERB" | "AUX") && matches!(m, Some("Ind") | Some("Imp")) {
                            mood = Some(if m == Some("Ind") { "ind" } else { "imp" });
                        }
                        if case.is_some() || mood.is_some() {
                            // Check the rules against the corpus spelling.
                            let host_form = orth.normalise(&t.form);
                            let p = orth.normalise(&n.form);
                            let kind = case.or(mood).unwrap();
                            let rule = particle(kind, final_of(&host_form));
                            folded += 1;
                            if rule.iter().any(|(r, _)| *r == p) {
                                predicted += 1;
                            } else {
                                *mispredicted.entry(format!("{kind}: {host_form} + {p}")).or_default() += 1;
                            }
                            form.push_str(&n.form);
                            i += 1;
                        }
                    }
                }
                let form = orth.normalise(&form);
                if form.is_empty() {
                    i += 1;
                    continue;
                }
                for r in readings.iter_mut() {
                    if let Some(c) = case {
                        r.insert("case".into(), c.into());
                    } else if noun_like {
                        r.insert("case".into(), "abs".into());
                    }
                    if let Some(m) = mood {
                        r.insert("mood".into(), m.into());
                    }
                }
                let is_verb = matches!(t.upos.as_str(), "VERB" | "AUX");
                out.push(TWord { form, lemma: t.lemma.clone(), upos: t.upos.clone(), readings, segment: k, agent_before: is_verb && agent });
                if is_verb {
                    agent = false;
                } else if case == Some("agn") {
                    agent = true;
                }
                i += 1;
            }
            toks.clear();
            if out.is_empty() {
                return;
            }
            let text = out.iter().map(|w| w.form.as_str()).collect::<Vec<_>>().join(" ");
            segments.push(Segment { text_id: text_id.into(), segment_id: id.to_string(), text, display: Some(display.trim().to_string()) });
            words.extend(out);
        };
        for line in text.lines() {
            if let Some(s) = line.strip_prefix("# sent_id = ") {
                id = s.trim().to_string();
            } else if let Some(s) = line.strip_prefix("# text = ") {
                display = s.to_string();
            } else if line.starts_with('#') {
                continue;
            } else if line.trim().is_empty() {
                flush(&id, &display, &mut toks, &mut segments, &mut words);
            } else {
                let cols: Vec<&str> = line.split('\t').collect();
                if cols.len() < 10 || cols[0].contains('-') || cols[0].contains('.') {
                    continue;
                }
                toks.push(Tok { form: cols[1].to_string(), lemma: cols[2].to_string(), upos: cols[3].to_string(), feats: kv(cols[5]) });
            }
        }
        flush(&id, &display, &mut toks, &mut segments, &mut words);
        if words.is_empty() {
            bail!("no CoNLL-U words in {}", path.display());
        }
        Ok(Self { segments, words, info, folded, predicted, mispredicted })
    }
}

impl Corpus for TibetanCorpus {
    fn info(&self) -> SourceInfo {
        self.info.clone()
    }
    fn segments(&self) -> &[Segment] {
        &self.segments
    }
}

// ---------------------------------------------------------------- lexicon

fn pos_of(upos: &str) -> Pos {
    match upos {
        "NOUN" | "PROPN" => Pos::Noun,
        "VERB" | "AUX" => Pos::Verb,
        "ADJ" | "NUM" => Pos::Adjective,
        "PRON" | "DET" => Pos::Pronoun,
        "ADV" | "PART" | "SCONJ" | "CCONJ" | "INTJ" | "ADP" => Pos::Particle,
        _ => Pos::Other,
    }
}

pub struct TibetanLexicon {
    pub morphology: ParadigmMorphology,
    /// Every (surface form, lemma) the corpus shows, for tokens whose features the
    /// generated or attested tables don't list.
    pub token_forms: Vec<(String, usize)>,
    pub info: SourceInfo,
}

impl TibetanLexicon {
    /// Lemmas from the corpus tags. Glosses come from the curriculum's reviewed `[glosses]`
    /// table (applied by the pipeline); a word without one is never taught.
    pub fn from_words(words: &[TWord]) -> Result<Self> {
        let mut by_lemma: BTreeMap<&str, Vec<&TWord>> = BTreeMap::new();
        for w in words {
            if w.lemma.is_empty() || w.lemma == "_" || w.upos == "PUNCT" || w.upos == "NOTAG" {
                continue;
            }
            by_lemma.entry(w.lemma.as_str()).or_default().push(w);
        }
        let mut lemmas = Vec::new();
        let mut forms = Vec::new();
        let mut attested: Vec<Vec<(String, Features)>> = Vec::new();
        for (lemma, ws) in &by_lemma {
            let mut tags: HashMap<&str, u32> = HashMap::new();
            for w in ws {
                *tags.entry(w.upos.as_str()).or_default() += 1;
            }
            let tag = tags.iter().max_by_key(|(c, n)| (**n, **c)).map(|(c, _)| *c).unwrap_or("X");
            let pos = pos_of(tag);
            let cit = citation(lemma);
            if cit.is_empty() {
                continue;
            }
            let mut meta = BTreeMap::new();
            meta.insert("reading".into(), wylie(&cit));
            let uninflected = matches!(pos, Pos::Particle | Pos::Other);
            let mut fs: Vec<(String, Features)> = Vec::new();
            if !uninflected {
                for w in ws.iter().filter(|w| pos_of(&w.upos) == pos) {
                    for r in &w.readings {
                        if !fs.iter().any(|(x, y)| x == &w.form && y == r) {
                            fs.push((w.form.clone(), r.clone()));
                        }
                    }
                }
            }
            attested.push(fs.clone());
            let class = match pos {
                Pos::Noun => {
                    // The particle rules are regular: the generated table replaces the
                    // attested one (corpus slips stay out of exercises; `report` counts them).
                    fs = noun_paradigm(&cit);
                    noun_class(&cit).to_string()
                }
                Pos::Verb => {
                    // Valency: transitive verbs take an agent (agentive particle) in their
                    // clause; motion and change verbs almost never do. Measured on the
                    // stretch since the previous verb (thresholds set on this corpus:
                    // go/come/arise ≈ 0.07, stay ≈ 0.04, hear/see/kill ≈ 0.3).
                    let n = ws.iter().filter(|w| pos_of(&w.upos) == Pos::Verb).count();
                    let with_agent = ws.iter().filter(|w| w.agent_before).count();
                    if n >= 5 {
                        let share = with_agent as f64 / n as f64;
                        meta.insert("agent_share".into(), format!("{share:.2}"));
                        if share >= 0.15 {
                            meta.insert("valency".into(), "trans".into());
                        } else if share <= 0.09 {
                            meta.insert("valency".into(), "intrans".into());
                        }
                    }
                    if tag == "AUX" { "copula".into() } else { "verb".into() }
                }
                _ => String::new(),
            };
            let is_name = tag == "PROPN";
            lemmas.push(Lemma {
                id: format!("ctc:{lemma}"),
                headword: lemma.to_string(),
                citation: cit,
                pos,
                class,
                inherent: Features::new(),
                glosses: Vec::new(),
                meta,
                is_name,
                uninflected,
            });
            forms.push(fs);
        }
        // Homographs: a word spelt like a commoner one (the noun ནས "barley" and the particle
        // ནས, the noun མ "mother" and the negative མ) can't be told apart in exercises, and
        // the corpus counts by spelling share their tokens out. Only the commonest of a
        // spelling (by the corpus's own tags) is taught.
        let gold: Vec<usize> = lemmas.iter().map(|l| by_lemma.get(l.headword.as_str()).map(|v| v.len()).unwrap_or(0)).collect();
        let mut best: HashMap<String, usize> = HashMap::new();
        for (i, l) in lemmas.iter().enumerate() {
            let e = best.entry(l.citation.clone()).or_insert(i);
            if gold[i] > gold[*e] {
                *e = i;
            }
        }
        for i in 0..lemmas.len() {
            let w = best[&lemmas[i].citation];
            if w != i {
                let other = format!("homograph of the commoner {} ({}×)", lemmas[w].headword, gold[w]);
                lemmas[i].meta.insert("not_a_word".into(), other);
                // Its generated table would claim the commoner word's tokens (every bare
                // ནས would count as "barley"): keep only the forms the corpus tags as it.
                if lemmas[i].pos == Pos::Noun {
                    forms[i] = std::mem::take(&mut attested[i]);
                }
            }
        }
        let index: HashMap<&str, usize> = lemmas.iter().enumerate().map(|(i, l)| (l.headword.as_str(), i)).collect();
        let mut token_forms: Vec<(String, usize)> = words.iter().filter_map(|w| index.get(w.lemma.as_str()).map(|&i| (w.form.clone(), i))).collect();
        token_forms.sort();
        token_forms.dedup();
        Ok(Self {
            morphology: ParadigmMorphology::attested(lemmas, forms),
            token_forms,
            info: SourceInfo {
                id: "sangiti:xct-glosses".into(),
                name: "Saṅgīti reviewed English glosses for Classical Tibetan (curriculum [glosses] table)".into(),
                licence: "CC-BY-4.0".into(),
                version: "curriculum".into(),
                conditions: "Our own glosses, proposals until a scholar approves them.".into(),
            },
        })
    }
}

/// Wylie for every Tibetan syllable in `text` (the course's generated files), for the app's
/// `romanise` lookup: the reading aid shown under Tibetan words.
pub fn romanise_table(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut syl = String::new();
    for c in text.nfc().chain(std::iter::once(' ')) {
        let u = c as u32;
        if (0x0F40..=0x0FBC).contains(&u) && !is_punct(c) {
            syl.push(c);
        } else if !syl.is_empty() {
            let w = syllable_wylie(&syl);
            out.insert(std::mem::take(&mut syl), w);
        }
    }
    out
}

/// Source info for the Classical Tibetan Corpus checkout at `repo`.
pub fn ctc_info(repo: &Path, text: &str) -> SourceInfo {
    SourceInfo {
        id: format!("ctc:{text}"),
        name: format!("Classical Tibetan Corpus (Garrett, Hill, Rode, Solmsdorf, Wangyal), {text}"),
        licence: "CC-BY-4.0".into(),
        version: git_head(repo).unwrap_or_else(|| "unknown".into()),
        conditions: "Attribution: Edward Garrett, Nathan Hill, Samyo Rode, Nikolai Solmsdorf and Sonam Wangyal; AHRC projects Tibetan in Digital Communication and Lexicography in Motion (SOAS). Lemmas and tags are theirs.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wylie_basics() {
        assert_eq!(wylie("བཅོམ་ལྡན་འདས"), "bcom ldan 'das");
        assert_eq!(wylie("རྒྱལ་པོའི"), "rgyal po'i");
        assert_eq!(wylie("དམག"), "dmag");
        assert_eq!(wylie("གངས"), "gangs");
        assert_eq!(wylie("དགའ"), "dga'");
        assert_eq!(wylie("འགལ"), "'gal");
        assert_eq!(wylie("གཡག"), "g.yag");
        assert_eq!(wylie("བསྒྲུབས"), "bsgrubs");
        assert_eq!(wylie("མ་ག་དྷཱ"), "ma ga dhA");
        assert_eq!(wylie("ཨོཾ"), "oM");
        assert_eq!(wylie("ཐོས་སོ།"), "thos so/");
        assert_eq!(wylie("ཀ"), "ka");
        assert_eq!(wylie("དག"), "dag");
        assert_eq!(wylie("ཆོས"), "chos");
        assert_eq!(wylie("མཚན"), "mtshan");
    }

    #[test]
    fn particles() {
        let gen = |w: &str| noun_paradigm(w).into_iter().filter(|(_, f)| f["case"] == "gen").map(|(x, _)| x).collect::<Vec<_>>();
        assert_eq!(gen("རྒྱལ་པོ"), ["རྒྱལ་པོའི", "རྒྱལ་པོ་ཡི"]);
        assert_eq!(gen("ཆོས"), ["ཆོས་ཀྱི"]);
        assert_eq!(gen("ལུག"), ["ལུག་གི"]);
        assert_eq!(gen("མི"), ["མིའི", "མི་ཡི"]);
        assert_eq!(gen("ཡུལ"), ["ཡུལ་གྱི"]);
        assert_eq!(gen("དགའ"), ["དགའི", "དགའ་ཡི"]);
        let ter = |w: &str| noun_paradigm(w).into_iter().filter(|(_, f)| f["case"] == "ter").map(|(x, _)| x).collect::<Vec<_>>();
        assert_eq!(ter("དཔེ"), ["དཔེར", "དཔེ་རུ"]);
        assert_eq!(ter("ཆོས"), ["ཆོས་སུ"]);
        assert_eq!(ter("ཐབས"), ["ཐབས་སུ"]);
        assert_eq!(ter("ལག"), ["ལག་ཏུ"]);
        assert_eq!(noun_class("ཀ"), "vowel");
        assert_eq!(noun_class("སྐྱ"), "vowel");
    }

    #[test]
    fn sentences() {
        let o = TibetanOrthography;
        assert_eq!(o.sentence(&["རྒྱལ་པོས".into(), "ཆོས".into(), "ཐོས་སོ".into()]), "རྒྱལ་པོས་ཆོས་ཐོས་སོ།");
        assert_eq!(o.sentence(&["བྱུང".into()]), "བྱུང་།");
        assert_eq!(o.normalise("ཆོས་ "), "ཆོས");
    }
}

#[cfg(test)]
mod pack_tests {
    /// The language pack's script lessons give each glyph's Wylie; it must agree with ours.
    #[test]
    fn script_lessons_match_wylie() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/languages/xct.toml");
        let lang = crate::seed::LanguageFile::load(std::path::Path::new(path)).unwrap();
        for g in &lang.script {
            for l in &g.letters {
                assert_eq!(super::wylie(&l.glyph), l.roman, "{} in {}", l.glyph, g.title);
            }
        }
    }
}
