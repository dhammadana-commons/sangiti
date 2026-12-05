//! Treebank XML in the AGDT layout (Perseus Ancient Greek and Latin Dependency
//! Treebanks, GLAUx, Gorman, Harrington, Pedalion): `<sentence>` elements of `<word>`
//! elements with form, lemma, a 9-position `postag`, head and relation. Gives both the
//! segmented text and gold (or tool-assigned) lemmas and features for every token, so a
//! language can be ingested from an annotated corpus without a paradigm lexicon.

use crate::model::{Segment, SourceInfo};
use crate::text::{Corpus, Orthography};
use anyhow::{bail, Context, Result};
use regex::Regex;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// One annotated token.
#[derive(Debug, Clone)]
pub struct Token {
    pub id: String,
    /// Normalised surface form.
    pub form: String,
    pub lemma: String,
    pub postag: String,
    pub head: String,
    pub relation: String,
    /// Optional WordNet-style sense, e.g. `king.n.01` (GLAUx).
    pub sense: Option<String>,
}

pub struct TreebankCorpus {
    segments: Vec<Segment>,
    pub tokens: Vec<Token>,
    info: SourceInfo,
}

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

impl TreebankCorpus {
    /// `cite_attr` names the word attribute holding the citation leaf (e.g. GLAUx
    /// `div_section` = `1.1.1`). Each distinct value becomes one segment, id
    /// `text_id:value`, in document order. Punctuation tokens (postag `u…`) are left out
    /// of the segment text.
    pub fn load(path: &Path, text_id: &str, cite_attr: &str, info: SourceInfo, orth: &dyn Orthography) -> Result<Self> {
        let xml = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let word = Regex::new(r"<word\s([^>]*?)/?>")?;
        let attr = Regex::new(r#"([\w:]+)="([^"]*)""#)?;
        let mut segments: Vec<Segment> = Vec::new();
        let mut index: HashMap<String, usize> = HashMap::new();
        let mut tokens = Vec::new();
        for m in word.captures_iter(&xml) {
            let a: HashMap<&str, String> = attr.captures_iter(&m[1]).map(|c| (c.get(1).unwrap().as_str(), unescape(&c[2]))).collect();
            let (Some(form), Some(postag)) = (a.get("form"), a.get("postag")) else { continue };
            if postag.starts_with('u') || a.get("artificial").is_some() {
                continue;
            }
            let form = orth.normalise(form);
            if form.is_empty() {
                continue;
            }
            let cite = a.get(cite_attr).cloned().unwrap_or_default();
            let k = *index.entry(cite.clone()).or_insert_with(|| {
                segments.push(Segment { text_id: text_id.into(), segment_id: format!("{text_id}:{cite}"), text: String::new(), display: None });
                segments.len() - 1
            });
            let seg = &mut segments[k];
            if !seg.text.is_empty() {
                seg.text.push(' ');
            }
            seg.text.push_str(&form);
            tokens.push(Token {
                id: a.get("id").cloned().unwrap_or_default(),
                form,
                lemma: a.get("lemma").cloned().unwrap_or_default(),
                postag: postag.clone(),
                head: a.get("head").cloned().unwrap_or_default(),
                relation: a.get("relation").cloned().unwrap_or_default(),
                sense: a.get("sense").cloned(),
            });
        }
        if tokens.is_empty() {
            bail!("no <word> elements in {}", path.display());
        }
        Ok(Self { segments, tokens, info })
    }
}

impl Corpus for TreebankCorpus {
    fn info(&self) -> SourceInfo {
        self.info.clone()
    }
    fn segments(&self) -> &[Segment] {
        &self.segments
    }
}

/// Decode an AGDT postag (pos, person, number, tense, mood, voice, gender, case, degree)
/// into Colophon's feature vocabulary. Position 0 (part of speech) is not included.
pub fn agdt_features(postag: &str) -> crate::model::Features {
    let p: Vec<char> = postag.chars().collect();
    let get = |i: usize| p.get(i).copied().unwrap_or('-');
    let mut f = crate::model::Features::new();
    let mut put = |k: &str, v: Option<&str>| {
        if let Some(v) = v {
            f.insert(k.into(), v.into());
        }
    };
    put("person", match get(1) { '1' => Some("1st"), '2' => Some("2nd"), '3' => Some("3rd"), _ => None });
    put("number", match get(2) { 's' => Some("sg"), 'p' => Some("pl"), 'd' => Some("du"), _ => None });
    put("tense", match get(3) { 'p' => Some("pres"), 'i' => Some("impf"), 'r' => Some("perf"), 'l' => Some("plup"), 't' => Some("futp"), 'f' => Some("fut"), 'a' => Some("aor"), _ => None });
    put("mood", match get(4) { 'i' => Some("ind"), 's' => Some("subj"), 'o' => Some("opt"), 'n' => Some("inf"), 'm' => Some("imp"), 'p' => Some("part"), 'g' => Some("gerundive"), 'd' => Some("gerund"), 'u' => Some("supine"), _ => None });
    put("voice", match get(5) { 'a' => Some("act"), 'p' => Some("pass"), 'm' => Some("mid"), 'e' => Some("midpass"), 'd' => Some("dep"), _ => None });
    put("gender", match get(6) { 'm' => Some("masc"), 'f' => Some("fem"), 'n' => Some("neut"), 'c' => Some("common"), _ => None });
    put("case", match get(7) { 'n' => Some("nom"), 'g' => Some("gen"), 'd' => Some("dat"), 'a' => Some("acc"), 'v' => Some("voc"), 'b' => Some("abl"), 'l' => Some("loc"), 'i' => Some("ins"), _ => None });
    put("degree", match get(8) { 'c' => Some("comp"), 's' => Some("sup"), _ => None });
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_postags() {
        let f = agdt_features("v3spia---");
        assert_eq!(f.get("person").map(String::as_str), Some("3rd"));
        assert_eq!(f.get("tense").map(String::as_str), Some("pres"));
        assert_eq!(f.get("voice").map(String::as_str), Some("act"));
        let n = agdt_features("n-p---mg-");
        assert_eq!(n.get("case").map(String::as_str), Some("gen"));
        assert_eq!(n.get("gender").map(String::as_str), Some("masc"));
    }
}
