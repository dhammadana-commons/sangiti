//! Ancient Greek: orthography, and a lexicon built from an annotated corpus (GLAUx /
//! AGDT treebank XML: every token carries lemma and morphology) plus English glosses
//! from the token senses and from Dodson's Greek lexicon (CC0).
//!
//! No open paradigm generator covers Attic Greek well, so morphology is attested-only
//! (`ParadigmMorphology::attested`): a lesson can only use forms the target text has.

use crate::lang::pali::git_head;
use crate::model::{Features, Lemma, Pos, SourceInfo};
use crate::morph::ParadigmMorphology;
use crate::text::Orthography;
use crate::treebank::{agdt_features, Token};
use anyhow::{Context, Result};
use regex::Regex;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

const GRAVE: char = '\u{0300}';
const ACUTE: char = '\u{0301}';

pub struct GreekOrthography;

impl Orthography for GreekOrthography {
    /// NFC, lowercase (final sigma handled), grave → acute (the grave is a
    /// sentence-position variant of the acute), one apostrophe for elision.
    fn normalise(&self, s: &str) -> String {
        let t: String = s
            .nfd()
            .map(|c| match c {
                GRAVE => ACUTE,
                '\'' | 'ʼ' | '\u{1FBD}' | '\u{1FBF}' => '’',
                _ => c,
            })
            .collect();
        t.nfc().collect::<String>().to_lowercase()
    }
    fn tokenise(&self, s: &str) -> Vec<String> {
        s.split(|c: char| !(c.is_alphabetic() || c == '’' || matches!(c as u32, 0x0300..=0x036F)))
            .filter(|w| !w.is_empty() && *w != "’")
            .map(str::to_string)
            .collect()
    }
    /// A word before an enclitic can carry a second accent (ἄνθρωπός τις): drop it.
    fn unsandhi(&self, t: &str) -> Vec<String> {
        let d: Vec<char> = t.nfd().collect();
        let acutes: Vec<usize> = d.iter().enumerate().filter(|(_, c)| **c == ACUTE).map(|(i, _)| i).collect();
        if acutes.len() < 2 {
            return Vec::new();
        }
        let last = *acutes.last().unwrap();
        let s: String = d.iter().enumerate().filter(|(i, _)| *i != last).map(|(_, c)| *c).collect();
        vec![s.nfc().collect()]
    }
}

/// Accent- and breathing-free lowercase form, for matching word endings and keys.
pub fn bare(s: &str) -> String {
    s.nfd().filter(|c| !matches!(*c as u32, 0x0300..=0x036F)).collect::<String>().to_lowercase()
}

/// Teaching class of a noun: declension guessed from the citation ending, plus gender.
fn noun_class(citation: &str, gender: &str) -> String {
    let b = bare(citation);
    let decl = if b.ends_with("μα") {
        "3"
    } else if b.ends_with("ος") || b.ends_with("ον") {
        "o"
    } else if b.ends_with('η') || b.ends_with('α') || b.ends_with("ης") || b.ends_with("ας") {
        "a"
    } else {
        "3"
    };
    format!("{decl} {gender}")
}

fn verb_class(citation: &str) -> &'static str {
    let b = bare(citation);
    if b.ends_with("μαι") {
        "ομαι"
    } else if b.ends_with("μι") {
        "μι"
    } else if b.ends_with('ω') {
        "ω"
    } else {
        "other"
    }
}

fn pos_of(tag: char) -> Pos {
    match tag {
        'n' => Pos::Noun,
        'v' => Pos::Verb,
        'a' => Pos::Adjective,
        'p' => Pos::Pronoun,
        'l' => Pos::Article,
        'd' | 'c' | 'r' | 'g' | 'i' | 'm' | 'e' => Pos::Particle,
        _ => Pos::Other,
    }
}

/// Dodson's brief definitions, keyed by accent-preserving normalised headword.
/// "I say, speak; I mean" → "say"; "a man, husband" → "man".
pub fn dodson_glosses(path: &Path, orth: &GreekOrthography) -> Result<HashMap<String, String>> {
    let xml = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let entry = Regex::new(r#"(?s)<entry n="([^"|]+)\|[^"]*">.*?<def role="brief">(.*?)</def>"#)?;
    let mut out = HashMap::new();
    for c in entry.captures_iter(&xml) {
        let key = orth.normalise(c[1].trim());
        let def = c[2].split([',', ';', '(']).next().unwrap_or("").trim().to_string();
        let mut words: Vec<&str> = def.split_whitespace().collect();
        if words.first() == Some(&"I") {
            words.remove(0);
            if words.first() == Some(&"am") {
                words[0] = "be";
            }
        } else if matches!(words.first(), Some(&"a") | Some(&"an") | Some(&"the")) {
            words.remove(0);
        }
        if !words.is_empty() {
            out.entry(key).or_insert_with(|| words.join(" "));
        }
    }
    Ok(out)
}

pub struct GreekLexicon {
    pub morphology: ParadigmMorphology,
    /// Every attested (form, lemma) pair, including elided and minority-POS tokens.
    pub token_forms: Vec<(String, usize)>,
    pub info: SourceInfo,
}

impl GreekLexicon {
    pub fn from_treebank(tokens: &[Token], dodson: &Path, orth: &GreekOrthography) -> Result<Self> {
        let glosses = dodson_glosses(dodson, orth)?;
        // Group tokens by lemma.
        let mut by_lemma: BTreeMap<&str, Vec<&Token>> = BTreeMap::new();
        for t in tokens {
            if t.lemma.is_empty() || t.lemma.chars().any(|c| c.is_ascii_digit() || c.is_ascii_punctuation()) {
                continue;
            }
            by_lemma.entry(t.lemma.as_str()).or_default().push(t);
        }
        // Verbs taking an accusative object at least 3 times are transitive.
        let by_id: HashMap<&str, &Token> = tokens.iter().map(|t| (t.id.as_str(), t)).collect();
        let mut objects: HashMap<&str, u32> = HashMap::new();
        for t in tokens {
            if t.relation.starts_with("OBJ") && t.postag.chars().nth(7) == Some('a') {
                if let Some(h) = by_id.get(t.head.as_str()) {
                    *objects.entry(h.lemma.as_str()).or_default() += 1;
                }
            }
        }
        let mut lemmas = Vec::new();
        let mut forms = Vec::new();
        for (lemma, toks) in &by_lemma {
            let mut tags: HashMap<char, u32> = HashMap::new();
            for t in toks {
                *tags.entry(t.postag.chars().next().unwrap_or('-')).or_default() += 1;
            }
            let tag = tags.iter().max_by_key(|(c, n)| (**n, **c)).map(|(c, _)| *c).unwrap_or('-');
            let pos = pos_of(tag);
            let citation = orth.normalise(lemma);
            let mut inherent = Features::new();
            let mut meta = BTreeMap::new();
            let class = match pos {
                Pos::Noun => {
                    let mut g: HashMap<String, u32> = HashMap::new();
                    for t in toks.iter().filter(|t| t.postag.starts_with('n')) {
                        if let Some(v) = agdt_features(&t.postag).remove("gender") {
                            *g.entry(v).or_default() += 1;
                        }
                    }
                    let gender = g.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))).map(|x| x.0).unwrap_or_else(|| "common".into());
                    inherent.insert("gender".into(), gender.clone());
                    noun_class(&citation, &gender)
                }
                Pos::Verb => {
                    if objects.get(lemma).copied().unwrap_or(0) >= 3 {
                        meta.insert("trans".into(), "trans".into());
                    }
                    verb_class(&citation).to_string()
                }
                _ => String::new(),
            };
            // Gloss: the token senses' majority synset for nouns, else Dodson.
            let mut senses: HashMap<&str, u32> = HashMap::new();
            for t in toks {
                if let Some(s) = &t.sense {
                    *senses.entry(s.as_str()).or_default() += 1;
                }
            }
            let sense = senses.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0))).and_then(|(s, _)| s.split('.').next().map(|w| w.replace('_', " ")));
            // Nouns: Dodson when it gives a single word (χωρίον "place", not WordNet's
            // "topographic point"), else the sense, else Dodson's phrase.
            let dodson = glosses.get(&citation).map(|g| g.to_lowercase());
            let gloss = match pos {
                Pos::Noun => dodson.clone().filter(|g| !g.contains(' ')).or(sense).or(dodson),
                _ => dodson.or(sense),
            };
            // A lemma whose commonest form is a dictionary word of its own (δέω "bind",
            // mostly met as impersonal δεῖ "it is necessary") would mistranslate.
            if pos == Pos::Verb {
                let mut fc: HashMap<&str, usize> = HashMap::new();
                for t in toks {
                    *fc.entry(t.form.as_str()).or_default() += 1;
                }
                if let Some((f, n)) = fc.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0))) {
                    if f != citation && glosses.contains_key(f) && n * 3 >= toks.len() {
                        meta.insert("not_a_word".into(), format!("mostly {f}, its own dictionary word"));
                    }
                }
            }
            let uninflected = matches!(pos, Pos::Particle | Pos::Other);
            let mut fs: Vec<(String, Features)> = Vec::new();
            if !uninflected {
                for t in toks.iter().filter(|t| t.postag.starts_with(tag)) {
                    let mut f = agdt_features(&t.postag);
                    if pos == Pos::Noun {
                        f.retain(|k, _| k == "case" || k == "number");
                    }
                    if f.is_empty() {
                        continue;
                    }
                    // κελεύουσί (accent thrown back from a following enclitic) → κελεύουσι.
                    let form = orth.unsandhi(&t.form).pop().unwrap_or_else(|| t.form.clone());
                    if !fs.iter().any(|(x, y)| x == &form && y == &f) {
                        fs.push((form, f));
                    }
                }
            }
            lemmas.push(Lemma {
                id: format!("glaux:{lemma}"),
                headword: lemma.to_string(),
                citation,
                pos,
                class,
                inherent,
                glosses: gloss.into_iter().collect(),
                meta,
                is_name: lemma.chars().next().map(char::is_uppercase).unwrap_or(false),
                uninflected,
            });
            forms.push(fs);
        }
        let index: HashMap<&str, usize> = by_lemma.keys().enumerate().map(|(i, l)| (*l, i)).collect();
        let mut token_forms: Vec<(String, usize)> = tokens.iter().filter_map(|t| index.get(t.lemma.as_str()).map(|&i| (t.form.clone(), i))).collect();
        token_forms.sort();
        token_forms.dedup();
        let dodson_dir = dodson.parent().unwrap_or(Path::new("."));
        Ok(Self {
            morphology: ParadigmMorphology::attested(lemmas, forms),
            token_forms,
            info: SourceInfo {
                id: "dodson".into(),
                name: "Dodson, Greek Lexicon (biblicalhumanities)".into(),
                licence: "CC0-1.0".into(),
                version: git_head(dodson_dir).unwrap_or_else(|| "unknown".into()),
                conditions: "Public domain dedication; credited anyway.".into(),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalises_accents_and_elision() {
        let o = GreekOrthography;
        assert_eq!(o.normalise("καὶ"), "καί");
        assert_eq!(o.normalise("Δ'"), "δ’");
        assert_eq!(o.tokenise("ὁ ἀνήρ, δ’ ἔχει·"), vec!["ὁ", "ἀνήρ", "δ’", "ἔχει"]);
        assert_eq!(o.unsandhi("ἄνθρωπός"), vec!["ἄνθρωπος".to_string()]);
    }

    #[test]
    fn classes() {
        assert_eq!(noun_class("ἵππος", "masc"), "o masc");
        assert_eq!(noun_class("ἡμέρα", "fem"), "a fem");
        assert_eq!(noun_class("στράτευμα", "neut"), "3 neut");
        assert_eq!(verb_class("λέγω"), "ω");
        assert_eq!(verb_class("βούλομαι"), "ομαι");
    }
}
