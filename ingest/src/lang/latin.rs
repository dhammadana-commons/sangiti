//! Latin: orthography, and William Whitaker's WORDS (DICTLINE.GEN stems + INFLECTS.LAT
//! endings) as a stem-and-ending paradigm lexicon. Texts come through the generic TEI
//! loader (`crate::tei`).

use crate::lang::pali::{git_head, glosses};
use crate::model::{Features, Lemma, Pos, SourceInfo};
use crate::morph::{Morphology, ParadigmMorphology, ParadigmRow};
use crate::text::Orthography;
use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

pub struct LatinOrthography;

impl Orthography for LatinOrthography {
    /// Drop vowel-length and diaeresis marks, lowercase, j → i. u/v are kept as written
    /// (both sources write consonantal v), so learners see "vocat", not "uocat".
    fn normalise(&self, s: &str) -> String {
        let t: String = s.nfd().filter(|c| !matches!(*c as u32, 0x0300..=0x036F)).collect::<String>();
        t.nfc().collect::<String>().to_lowercase().replace('j', "i")
    }
    fn tokenise(&self, s: &str) -> Vec<String> {
        s.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).map(str::to_string).collect()
    }
    /// Enclitics: populusque → populus, -ne, -ve.
    fn unsandhi(&self, t: &str) -> Vec<String> {
        ["que", "ne", "ve"].iter().filter_map(|e| t.strip_suffix(e)).filter(|s| s.len() >= 2).map(str::to_string).collect()
    }
}

/// Map Whitaker codes to the curriculum's feature vocabulary.
fn code(kind: &str, v: &str) -> Option<String> {
    let s = match (kind, v) {
        ("case", "NOM") => "nom", ("case", "GEN") => "gen", ("case", "DAT") => "dat", ("case", "ACC") => "acc",
        ("case", "ABL") => "abl", ("case", "VOC") => "voc", ("case", "LOC") => "loc",
        ("number", "S") => "sg", ("number", "P") => "pl",
        ("person", "1") => "1st", ("person", "2") => "2nd", ("person", "3") => "3rd",
        ("tense", "PRES") => "pres", ("tense", "IMPF") => "impf", ("tense", "FUT") => "fut",
        ("tense", "PERF") => "perf", ("tense", "PLUP") => "plup", ("tense", "FUTP") => "futp",
        ("voice", "ACTIVE") => "act", ("voice", "PASSIVE") => "pass",
        ("mood", "IND") => "ind", ("mood", "SUB") => "subj", ("mood", "IMP") => "imp", ("mood", "INF") => "inf",
        ("degree", "POS") => "pos", ("degree", "COMP") => "comp", ("degree", "SUPER") => "super",
        _ => return None,
    };
    Some(s.to_string())
}

/// One INFLECTS.LAT line.
struct Inflection {
    pos: String,
    decl: u32,
    var: u32,
    gender: Option<String>, // M F N C X
    features: Features,
    stem: usize,
    ending: String,
}

fn parse_inflects(text: &str, orth: &dyn Orthography) -> Vec<Inflection> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.split("--").next().unwrap_or("");
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 6 {
            continue;
        }
        let (pos, decl, var) = (f[0], f[1].parse().unwrap_or(99), f[2].parse().unwrap_or(99));
        // Fields between var and the stem key, per part of speech.
        let names: &[&str] = match pos {
            "N" | "PRON" => &["case", "number", "gender"],
            "ADJ" => &["case", "number", "gender", "degree"],
            "V" => &["tense", "voice", "mood", "person", "number"],
            _ => continue,
        };
        let rest = &f[3..];
        if rest.len() < names.len() + 2 {
            continue;
        }
        let mut features = Features::new();
        let mut gender = None;
        for (k, v) in names.iter().zip(rest) {
            if *k == "gender" {
                gender = Some(v.to_string());
            } else if let Some(c) = code(k, v) {
                features.insert(k.to_string(), c);
            }
        }
        let tail = &rest[names.len()..];
        let (Ok(stem), Ok(len)) = (tail[0].parse::<usize>(), tail[1].parse::<usize>()) else { continue };
        let (ending, flags) = if len == 0 { ("", &tail[2..]) } else { (tail.get(2).copied().unwrap_or(""), &tail[3.min(tail.len())..]) };
        // Keep classical, common endings: age X (all) or C (classical); frequency A–C.
        let (age, freq) = (flags.first().copied().unwrap_or("X"), flags.get(1).copied().unwrap_or("A"));
        if !matches!(age, "X" | "C") || !matches!(freq, "A" | "B" | "C") {
            continue;
        }
        if stem == 0 || stem > 4 {
            continue;
        }
        out.push(Inflection { pos: pos.into(), decl, var, gender, features, stem: stem - 1, ending: orth.normalise(ending) });
    }
    out
}

fn gender_fits(row: Option<&str>, lemma: &str) -> bool {
    match row {
        None | Some("X") => true,
        Some("C") => matches!(lemma, "M" | "F" | "C"),
        Some(g) => g == lemma,
    }
}

pub struct WhitakerLexicon {
    pub morphology: ParadigmMorphology,
    pub info: SourceInfo,
}

impl WhitakerLexicon {
    /// `root` is a checkout of github.com/mk270/whitakers-words (DICTLINE.GEN, INFLECTS.LAT).
    pub fn load(root: &Path, orth: &dyn Orthography) -> Result<Self> {
        let inflects = fs::read_to_string(root.join("INFLECTS.LAT")).context("reading INFLECTS.LAT")?;
        let dict = fs::read(root.join("DICTLINE.GEN")).context("reading DICTLINE.GEN")?;
        // DICTLINE is ASCII in the mk270 checkout; decode as Latin-1 to be safe.
        let dict: String = dict.iter().map(|&b| b as char).collect();
        let infl = parse_inflects(&inflects, orth);
        if infl.is_empty() {
            bail!("no inflections parsed from INFLECTS.LAT");
        }

        let mut lemmas = Vec::new();
        let mut stems = Vec::new();
        let mut paradigms: HashMap<String, Vec<ParadigmRow>> = HashMap::new();
        for (n, line) in dict.lines().enumerate() {
            if line.len() < 80 {
                continue;
            }
            let stem_at = |i: usize| -> Option<String> {
                let s = line.get(i * 19..i * 19 + 19).unwrap_or("").trim();
                (!s.is_empty() && s != "zzz").then(|| orth.normalise(s))
            };
            let raw_stem1 = line.get(0..19).unwrap_or("").trim().to_string();
            let tail = &line[76..];
            let f: Vec<&str> = tail.split_whitespace().collect();
            if f.is_empty() {
                continue;
            }
            let meaning_at = |skip: usize| -> String {
                // After the POS fields come five one-letter flags (age area geo freq source).
                f.iter().skip(skip + 5).copied().collect::<Vec<_>>().join(" ")
            };
            let first_gloss = |m: &str| -> Vec<String> {
                // Whitaker separates alternatives with ',' and '/': "order/tell, command" -> "order".
                glosses(m, "").into_iter().filter_map(|g| g.split([',', '/']).next().map(|s| s.trim().to_string())).filter(|g| !g.is_empty() && !g.starts_with('|')).collect()
            };
            let id = format!("ww:{}", n + 1);
            let mut meta = BTreeMap::new();
            let (pos, class, inherent, stem_slots, meaning, is_name) = match f[0] {
                "N" if f.len() > 4 => {
                    let (decl, var, gender, kind) = (f[1], f[2], f[3], f[4]);
                    if matches!(decl, "8" | "9") {
                        continue;
                    }
                    let mut inh = Features::new();
                    if let Some(g) = match gender { "M" => Some("m"), "F" => Some("f"), "N" => Some("n"), _ => None } {
                        inh.insert("gender".into(), g.into());
                    }
                    let class = format!("n{decl}.{var} {gender}");
                    let name = matches!(kind, "N" | "L") || raw_stem1.chars().next().map(char::is_uppercase).unwrap_or(false);
                    (Pos::Noun, class, inh, 2, meaning_at(5), name)
                }
                "V" if f.len() > 3 => {
                    let (conj, var, kind) = (f[1], f[2], f[3]);
                    if matches!(conj, "8" | "9") {
                        continue;
                    }
                    match kind {
                        "TRANS" => { meta.insert("trans".into(), "trans".into()); }
                        "DEP" | "SEMIDEP" | "IMPERS" | "PERFDEF" => { meta.insert("not_a_word".into(), format!("{} verb", kind.to_lowercase())); }
                        _ => {}
                    }
                    (Pos::Verb, format!("v{conj}.{var}"), Features::new(), 4, meaning_at(4), false)
                }
                "ADJ" if f.len() > 3 => {
                    let (decl, var) = (f[1], f[2]);
                    if matches!(decl, "8" | "9") {
                        continue;
                    }
                    (Pos::Adjective, format!("a{decl}.{var}"), Features::new(), 4, meaning_at(4), false)
                }
                "PRON" if f.len() > 3 => {
                    let (decl, var) = (f[1], f[2]);
                    if matches!(decl, "8" | "9") {
                        continue;
                    }
                    (Pos::Pronoun, format!("p{decl}.{var}"), Features::new(), 2, meaning_at(3), false)
                }
                "PREP" | "CONJ" | "ADV" | "INTERJ" => {
                    let skip = if f[0] == "CONJ" || f[0] == "INTERJ" { 1 } else { 2 };
                    let word = stem_at(0).unwrap_or_default();
                    lemmas.push(Lemma {
                        id, headword: word.clone(), citation: word, pos: Pos::Particle, class: String::new(),
                        inherent: Features::new(), glosses: first_gloss(&meaning_at(skip)), meta, is_name: false, uninflected: true,
                    });
                    stems.push(vec![None]);
                    continue;
                }
                _ => continue,
            };
            if !paradigms.contains_key(&class) {
                let (p, d, v, g): (&str, u32, u32, &str) = {
                    let mut it = class[1..].split(|c| c == '.' || c == ' ');
                    let d = it.next().and_then(|x| x.parse().ok()).unwrap_or(99);
                    let v = it.next().and_then(|x| x.parse().ok()).unwrap_or(99);
                    let g = it.next().unwrap_or("X");
                    (match pos { Pos::Noun => "N", Pos::Verb => "V", Pos::Pronoun => "PRON", _ => "ADJ" }, d, v, g)
                };
                let mut rows = Vec::new();
                for i in infl.iter().filter(|i| i.pos == p && (i.decl == d || i.decl == 0) && (i.var == v || i.var == 0)) {
                    let mut features = i.features.clone();
                    match pos {
                        Pos::Noun => {
                            if !gender_fits(i.gender.as_deref(), g) {
                                continue;
                            }
                        }
                        Pos::Adjective | Pos::Pronoun => {
                            // Adjectives and pronouns agree in gender: one row per gender the ending serves.
                            let gs: &[&str] = match i.gender.as_deref() { Some("M") => &["m"], Some("F") => &["f"], Some("N") => &["n"], Some("C") => &["m", "f"], _ => &["m", "f", "n"] };
                            for gg in gs {
                                let mut ff = features.clone();
                                ff.insert("gender".into(), gg.to_string());
                                rows.push(ParadigmRow { endings: vec![i.ending.clone()], features: ff, stem: i.stem });
                            }
                            continue;
                        }
                        _ => {}
                    }
                    features.retain(|_, v| !v.is_empty());
                    rows.push(ParadigmRow { endings: vec![i.ending.clone()], features, stem: i.stem });
                }
                paradigms.insert(class.clone(), rows);
            }
            let st: Vec<Option<String>> = (0..stem_slots).map(stem_at).collect();
            let gl = first_gloss(&meaning);
            let headword = st.first().cloned().flatten().unwrap_or_default();
            lemmas.push(Lemma {
                id, headword: headword.clone(), citation: headword, pos, class, inherent, glosses: gl, meta, is_name, uninflected: false,
            });
            stems.push(st);
        }
        let mut morphology = ParadigmMorphology::new(lemmas, stems, paradigms);
        // Citation forms: nominative singular; 1st singular present active indicative.
        let cite: Vec<(Pos, Features)> = vec![
            (Pos::Noun, [("case", "nom"), ("number", "sg")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()),
            (Pos::Adjective, [("case", "nom"), ("number", "sg"), ("gender", "m"), ("degree", "pos")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()),
            (Pos::Verb, [("tense", "pres"), ("voice", "act"), ("mood", "ind"), ("person", "1st"), ("number", "sg")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()),
        ];
        for i in 0..morphology.lemmas.len() {
            let pos = morphology.lemmas[i].pos;
            if let Some((_, want)) = cite.iter().find(|(p, _)| *p == pos) {
                if let Some(f) = morphology.generate(i, want).into_iter().next() {
                    morphology.lemmas[i].citation = f.clone();
                    morphology.lemmas[i].headword = f;
                }
            }
        }
        let version = git_head(root).unwrap_or_else(|| "unknown".into());
        Ok(Self {
            morphology,
            info: SourceInfo {
                id: "whitakers-words".into(),
                name: "William Whitaker's WORDS (DICTLINE.GEN, INFLECTS.LAT), mk270 edition".into(),
                licence: "Whitaker's permissive licence (free use, attribution)".into(),
                version,
                conditions: "Credit William Whitaker.".into(),
            },
        })
    }
}
