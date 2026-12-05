//! CoNLL-U corpora (Universal Dependencies format), as published by the Digital Corpus
//! of Sanskrit (DCS): one file per chapter, `# text` / `# sent_id` / `# sent_counter`
//! comments per sentence, one line per word with lemma, UPOS, features and a MISC
//! column (DCS puts the pre-sandhi form in `Unsandhied=`). Multiword range lines
//! (`2-3`) carry the sandhied surface and are skipped; their members are kept.

use crate::model::{Features, Segment, SourceInfo};
use crate::text::{Corpus, Orthography};
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One word of a CoNLL-U sentence.
#[derive(Debug, Clone)]
pub struct Word {
    /// Normalised form: `Unsandhied=` from MISC when present, else the FORM column.
    pub form: String,
    pub lemma: String,
    pub upos: String,
    /// Raw UD features, e.g. {Case: Nom, Number: Sing}.
    pub feats: BTreeMap<String, String>,
    pub misc: BTreeMap<String, String>,
    /// Segment the word belongs to.
    pub segment: usize,
}

pub struct ConlluCorpus {
    segments: Vec<Segment>,
    pub words: Vec<Word>,
    info: SourceInfo,
}

fn kv(s: &str) -> BTreeMap<String, String> {
    if s == "_" || s.is_empty() {
        return BTreeMap::new();
    }
    s.split('|').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// The chapter number at the end of a DCS chapter title (`MBh, 6, BhaGī 2` → `2`).
fn chapter_number(title: &str) -> String {
    title.rsplit([' ', ',']).find(|s| !s.is_empty()).unwrap_or(title).to_string()
}

impl ConlluCorpus {
    /// Load `files` in the given order. Each sentence becomes one segment with id
    /// `text_id:chapter.sentence` (DCS `sent_counter`). Segment text is the words'
    /// pre-sandhi forms joined by spaces, so frequency counts see dictionary-shaped
    /// words and compound members separately.
    pub fn load(files: &[PathBuf], text_id: &str, info: SourceInfo, orth: &dyn Orthography) -> Result<Self> {
        let mut segments = Vec::new();
        let mut words = Vec::new();
        for path in files {
            let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
            let mut chapter = String::new();
            let mut counter = String::new();
            let mut sub = String::new();
            let mut current: Option<usize> = None;
            for line in text.lines() {
                if let Some(c) = line.strip_prefix("## chapter:") {
                    chapter = chapter_number(c.trim());
                } else if let Some(c) = line.strip_prefix("# sent_counter = ") {
                    counter = c.trim().to_string();
                } else if let Some(c) = line.strip_prefix("# sent_subcounter = ") {
                    sub = c.trim().to_string();
                } else if line.starts_with('#') {
                    continue;
                } else if line.trim().is_empty() {
                    current = None;
                    counter.clear();
                    sub.clear();
                } else {
                    let cols: Vec<&str> = line.split('\t').collect();
                    if cols.len() < 10 || cols[0].contains('-') || cols[0].contains('.') {
                        continue;
                    }
                    let k = *current.get_or_insert_with(|| {
                        let n = segments.len() + 1;
                        let id = match (counter.is_empty(), sub.as_str()) {
                            (true, _) => format!("{text_id}:{chapter}.s{n}"),
                            (false, "" | "1") => format!("{text_id}:{chapter}.{counter}"),
                            (false, s) => format!("{text_id}:{chapter}.{counter}.{s}"),
                        };
                        segments.push(Segment { text_id: text_id.into(), segment_id: id, text: String::new(), display: None });
                        segments.len() - 1
                    });
                    let misc = kv(cols[9]);
                    let raw = misc.get("Unsandhied").map(String::as_str).unwrap_or(cols[1]);
                    let form = orth.normalise(raw);
                    if form.is_empty() {
                        continue;
                    }
                    let seg = &mut segments[k];
                    if !seg.text.is_empty() {
                        seg.text.push(' ');
                    }
                    seg.text.push_str(&form);
                    words.push(Word { form, lemma: cols[2].to_string(), upos: cols[3].to_string(), feats: kv(cols[5]), misc, segment: k });
                }
            }
        }
        if words.is_empty() {
            bail!("no CoNLL-U words in {} files", files.len());
        }
        // Distinct ids even if a source repeats a sentence counter.
        let mut seen: BTreeMap<String, u32> = BTreeMap::new();
        for s in &mut segments {
            let n = seen.entry(s.segment_id.clone()).or_default();
            *n += 1;
            if *n > 1 {
                s.segment_id = format!("{}~{n}", s.segment_id);
            }
        }
        Ok(Self { segments, words, info })
    }

    /// All `*.conllu` files under `dir`, sorted by file name (DCS prefixes a running number).
    pub fn files_in(dir: &Path, filter: impl Fn(&str) -> bool) -> Result<Vec<PathBuf>> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
            .with_context(|| format!("reading {}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().map(|x| x == "conllu").unwrap_or(false))
            .filter(|p| p.file_name().and_then(|n| n.to_str()).map(&filter).unwrap_or(false))
            .collect();
        out.sort();
        Ok(out)
    }
}

impl Corpus for ConlluCorpus {
    fn info(&self) -> SourceInfo {
        self.info.clone()
    }
    fn segments(&self) -> &[Segment] {
        &self.segments
    }
}

/// UD features in Saṅgīti's vocabulary (the same values `agdt_features` produces).
/// Unknown keys and values pass through lowercased.
pub fn ud_features(feats: &BTreeMap<String, String>) -> Features {
    let mut f = Features::new();
    for (k, v) in feats {
        let (key, val) = match (k.as_str(), v.as_str()) {
            ("Case", "Cpd") => continue,
            ("Case", c) => ("case", match c { "Nom" => "nom", "Acc" => "acc", "Ins" => "ins", "Dat" => "dat", "Abl" => "abl", "Gen" => "gen", "Loc" => "loc", "Voc" => "voc", o => o }),
            ("Number", n) => ("number", match n { "Sing" => "sg", "Dual" => "du", "Plur" => "pl", o => o }),
            ("Gender", g) => ("gender", match g { "Masc" => "masc", "Fem" => "fem", "Neut" => "neut", o => o }),
            ("Person", p) => ("person", match p { "1" => "1st", "2" => "2nd", "3" => "3rd", o => o }),
            ("Tense", t) => ("tense", match t { "Pres" => "pres", "Past" => "perf", "Impf" => "impf", "Aor" => "aor", "Fut" => "fut", o => o }),
            ("Mood", m) => ("mood", match m { "Ind" => "ind", "Opt" => "opt", "Imp" => "imp", "Cond" => "cond", "Jus" => "inj", o => o }),
            ("Voice", vo) => ("voice", match vo { "Act" => "act", "Mid" => "mid", "Pass" => "pass", o => o }),
            // Same codes as the Pāli pack, so English rendering, descriptions and the
            // reading phase's grammar keys work unchanged: Conv is the absolutive.
            ("VerbForm", vf) => ("form", match vf {
                "Part" => match feats.get("Tense").map(String::as_str) {
                    Some("Pres") => "prp",
                    Some("Fut") => "fpp",
                    _ => "pp",
                },
                "Inf" => "inf",
                "Conv" => "abs",
                "Gdv" => "ptp",
                o => o,
            }),
            _ => continue,
        };
        f.insert(key.into(), val.to_lowercase());
    }
    // A participle's tense is part of its form (prp, pp); keep tense for finite verbs only.
    if f.contains_key("form") {
        f.remove("tense");
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapters_and_features() {
        assert_eq!(chapter_number("MBh, 6, BhaGī 2"), "2");
        assert_eq!(chapter_number("YS, 1"), "1");
        let f = ud_features(&kv("Case=Nom|Gender=Masc|Number=Sing"));
        assert_eq!(f.get("case").map(String::as_str), Some("nom"));
        assert_eq!(f.get("number").map(String::as_str), Some("sg"));
        assert!(ud_features(&kv("Case=Cpd")).is_empty());
    }
}
