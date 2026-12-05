//! Sanskrit: IAST orthography, a lexicon built from the Digital Corpus of Sanskrit
//! (CoNLL-U: every word has lemma, UD features and its pre-sandhi form), English glosses
//! from Macdonell's Practical Sanskrit Dictionary (Cologne digitisation), and regular
//! paradigms for the classes a first course needs.
//!
//! Forms are pada (pre-sandhi) forms, as beginners' courses teach them: `yogaḥ`, not
//! `yogaś` or `yogo`. Morphology is attested forms (from DCS) plus generated paradigms for
//! a-stem masculine and neuter nouns, ā-stem feminines and thematic presents, the
//! classes regular enough to generate safely.

use crate::conllu::{ud_features, Word};
use crate::lang::pali::git_head;
use crate::model::{Features, Lemma, Pos, SourceInfo};
use crate::morph::ParadigmMorphology;
use crate::text::Orthography;
use anyhow::{Context, Result};
use regex::Regex;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

/// DCS lemmas that are affixes or bound prefixes, not words a learner is taught; ādi is
/// almost always compound-final "and so on", with mixed genders.
const AFFIXES: &[&str] = &["ādi", "a", "an", "tva", "tā", "vat", "maya", "su", "dus", "sa", "ku", "tas", "tra"];

pub struct SanskritOrthography;

impl Orthography for SanskritOrthography {
    /// NFC, lowercase; avagraha and danda punctuation dropped by `tokenise`.
    fn normalise(&self, s: &str) -> String {
        s.nfc().collect::<String>().to_lowercase().trim_start_matches(['\'', '’']).to_string()
    }
    fn tokenise(&self, s: &str) -> Vec<String> {
        s.split(|c: char| !(c.is_alphabetic() || matches!(c as u32, 0x0300..=0x036F)))
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
    }
    fn unsandhi(&self, _t: &str) -> Vec<String> {
        Vec::new()
    }
}

/// SLP1 (the Cologne dictionaries' key spelling) to IAST.
pub fn slp1_to_iast(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        out.push_str(match c {
            'A' => "ā", 'I' => "ī", 'U' => "ū", 'f' => "ṛ", 'F' => "ṝ", 'x' => "ḷ", 'X' => "ḹ",
            'E' => "ai", 'O' => "au", 'M' => "ṃ", 'H' => "ḥ", '~' => "m̐",
            'K' => "kh", 'G' => "gh", 'N' => "ṅ", 'C' => "ch", 'J' => "jh", 'Y' => "ñ",
            'w' => "ṭ", 'W' => "ṭh", 'q' => "ḍ", 'Q' => "ḍh", 'R' => "ṇ",
            'T' => "th", 'D' => "dh", 'P' => "ph", 'B' => "bh", 'S' => "ś", 'z' => "ṣ",
            _ => {
                out.push(c);
                continue;
            }
        });
    }
    out
}

/// Retroflexion of n (natva): n → ṇ after r, ṛ, ṝ or ṣ in the same word when only vowels,
/// gutturals, labials, y, v, h or anusvāra intervene, and the n is followed by a vowel,
/// m, y, v or n.
pub fn natva(word: &str) -> String {
    let c: Vec<char> = word.chars().collect();
    let mut out = c.clone();
    let mut trigger = false;
    let blocks = |x: char| "cjñṭḍṇtdnlśs".contains(x);
    for i in 0..c.len() {
        let x = c[i];
        if "rṛṝṣ".contains(x) {
            trigger = true;
            continue;
        }
        if x == 'n' && trigger {
            let next = c.get(i + 1).copied();
            if next.map(|n| "aāiīuūṛṝeomyvn".contains(n)).unwrap_or(false) {
                out[i] = 'ṇ';
                trigger = false;
                continue;
            }
        }
        if blocks(x) {
            trigger = false;
        }
    }
    out.into_iter().collect()
}

fn feats(pairs: &[(&str, &str)]) -> Features {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

const CASES: [&str; 8] = ["nom", "acc", "ins", "dat", "abl", "gen", "loc", "voc"];

/// Full paradigm of an a-stem masculine or neuter, or ā-stem feminine (pada forms).
pub fn noun_paradigm(citation: &str, class: &str) -> Vec<(String, Features)> {
    let mut out = Vec::new();
    let mut put = |form: String, case: &str, number: &str| out.push((natva(&form), feats(&[("case", case), ("number", number)])));
    match class {
        "a masc" | "a neut" => {
            let Some(s) = citation.strip_suffix('a') else { return Vec::new() };
            let neut = class == "a neut";
            let sg = [
                if neut { format!("{s}am") } else { format!("{s}aḥ") },
                format!("{s}am"),
                format!("{s}ena"),
                format!("{s}āya"),
                format!("{s}āt"),
                format!("{s}asya"),
                format!("{s}e"),
                format!("{s}a"),
            ];
            let du_direct = if neut { format!("{s}e") } else { format!("{s}au") };
            let du = [du_direct.clone(), du_direct.clone(), format!("{s}ābhyām"), format!("{s}ābhyām"), format!("{s}ābhyām"), format!("{s}ayoḥ"), format!("{s}ayoḥ"), du_direct];
            let pl_direct = if neut { format!("{s}āni") } else { format!("{s}āḥ") };
            let pl = [
                pl_direct.clone(),
                if neut { format!("{s}āni") } else { format!("{s}ān") },
                format!("{s}aiḥ"),
                format!("{s}ebhyaḥ"),
                format!("{s}ebhyaḥ"),
                format!("{s}ānām"),
                format!("{s}eṣu"),
                pl_direct,
            ];
            for (i, c) in CASES.iter().enumerate() {
                put(sg[i].clone(), c, "sg");
                put(du[i].clone(), c, "du");
                put(pl[i].clone(), c, "pl");
            }
        }
        "ā fem" => {
            let Some(s) = citation.strip_suffix('ā') else { return Vec::new() };
            let sg = [format!("{s}ā"), format!("{s}ām"), format!("{s}ayā"), format!("{s}āyai"), format!("{s}āyāḥ"), format!("{s}āyāḥ"), format!("{s}āyām"), format!("{s}e")];
            let du = [format!("{s}e"), format!("{s}e"), format!("{s}ābhyām"), format!("{s}ābhyām"), format!("{s}ābhyām"), format!("{s}ayoḥ"), format!("{s}ayoḥ"), format!("{s}e")];
            let pl = [format!("{s}āḥ"), format!("{s}āḥ"), format!("{s}ābhiḥ"), format!("{s}ābhyaḥ"), format!("{s}ābhyaḥ"), format!("{s}ānām"), format!("{s}āsu"), format!("{s}āḥ")];
            for (i, c) in CASES.iter().enumerate() {
                put(sg[i].clone(), c, "sg");
                put(du[i].clone(), c, "du");
                put(pl[i].clone(), c, "pl");
            }
        }
        _ => {}
    }
    out
}

/// Present indicative of a thematic stem (`bhava`, `labha`) in one voice.
pub fn thematic_present(stem: &str, voice: &str) -> Vec<(String, Features)> {
    let Some(s) = stem.strip_suffix('a') else { return Vec::new() };
    let rows: [(&str, &str, String); 9] = if voice == "act" {
        [
            ("1st", "sg", format!("{s}āmi")), ("2nd", "sg", format!("{s}asi")), ("3rd", "sg", format!("{s}ati")),
            ("1st", "du", format!("{s}āvaḥ")), ("2nd", "du", format!("{s}athaḥ")), ("3rd", "du", format!("{s}ataḥ")),
            ("1st", "pl", format!("{s}āmaḥ")), ("2nd", "pl", format!("{s}atha")), ("3rd", "pl", format!("{s}anti")),
        ]
    } else {
        [
            ("1st", "sg", format!("{s}e")), ("2nd", "sg", format!("{s}ase")), ("3rd", "sg", format!("{s}ate")),
            ("1st", "du", format!("{s}āvahe")), ("2nd", "du", format!("{s}ethe")), ("3rd", "du", format!("{s}ete")),
            ("1st", "pl", format!("{s}āmahe")), ("2nd", "pl", format!("{s}adhve")), ("3rd", "pl", format!("{s}ante")),
        ]
    };
    rows.into_iter()
        .map(|(p, n, f)| (f, feats(&[("tense", "pres"), ("mood", "ind"), ("voice", voice), ("person", p), ("number", n)])))
        .collect()
}

/// Voice of a present-system finite form from its ending (DCS marks only the passive).
fn present_voice(form: &str) -> Option<&'static str> {
    const ACT: [&str; 9] = ["mi", "si", "ti", "vaḥ", "thaḥ", "taḥ", "maḥ", "tha", "nti"];
    const MID: [&str; 9] = ["e", "se", "te", "vahe", "ethe", "ete", "mahe", "dhve", "nte"];
    if ACT.iter().any(|e| form.ends_with(e)) {
        Some("act")
    } else if MID.iter().any(|e| form.ends_with(e)) {
        Some("mid")
    } else {
        None
    }
}

/// Thematic present stem and voice from an attested singular present indicative.
fn thematic_stem(form: &str, f: &Features) -> Option<(String, &'static str)> {
    if f.get("tense").map(String::as_str) != Some("pres") || f.get("mood").map(String::as_str) != Some("ind") || f.get("number").map(String::as_str) != Some("sg") || f.contains_key("voice") && f["voice"] == "pass" {
        return None;
    }
    // Not -āmi: athematic stems in -ā give the same 1st singular (gṛhṇāmi, yāmi).
    let endings: [(&str, &str); 4] = [("asi", "act"), ("ati", "act"), ("ate", "mid"), ("ase", "mid")];
    for (e, v) in endings {
        if let Some(s) = form.strip_suffix(e) {
            if s.chars().count() >= 2 {
                return Some((format!("{s}a"), v));
            }
        }
    }
    None
}

/// Preverbs, longest first, with their spellings before a consonant-initial root.
const PREVERBS: &[(&str, &str)] = &[
    ("abhi", "abhi"), ("adhi", "adhi"), ("anu", "anu"), ("apa", "apa"), ("api", "api"), ("ati", "ati"), ("ava", "ava"),
    ("nis", "niṣ"), ("nis", "nir"), ("nis", "niḥ"), ("parā", "parā"), ("pari", "pari"), ("prati", "prati"), ("pra", "pra"),
    ("sam", "saṃ"), ("sam", "sam"), ("upa", "upa"), ("ud", "ud"), ("ud", "ut"), ("ni", "ni"), ("vi", "vi"), ("ā", "ā"),
];

/// Macdonell entries: IAST key → raw entry bodies, in dictionary order.
pub fn macdonell_entries(path: &Path) -> Result<HashMap<String, Vec<String>>> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let head = Regex::new(r"<L>[^<]*<pc>[^<]*<k1>([^<]+)<k2>")?;
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    let mut key: Option<String> = None;
    let mut body = String::new();
    for line in text.lines() {
        if let Some(c) = head.captures(line) {
            key = Some(slp1_to_iast(&c[1]));
            body.clear();
        } else if line.starts_with("<LEND>") {
            if let Some(k) = key.take() {
                out.entry(k).or_default().push(body.trim().to_string());
            }
        } else if key.is_some() {
            body.push_str(line);
            body.push(' ');
        }
    }
    Ok(out)
}

/// Drop markup and parenthetical notes from a stretch of Macdonell text.
fn clean(s: &str) -> String {
    let markup = Regex::new(r"\{@.*?@\}|\{%.*?%\}|\{#.*?#\}|<ab>.*?</ab>|<lex>.*?</lex>|<cl>.*?</cl>|<hom>.*?</hom>|<per>.*?</per>|<lang>.*?</lang>|<[^>]+>|〈.*?〉|\[.*?\]|🞄|¦").unwrap();
    let mut t = markup.replace_all(s, " ").to_string();
    let paren = Regex::new(r"\([^()]*\)").unwrap();
    while paren.is_match(&t) {
        t = paren.replace_all(&t, " ").to_string();
    }
    t
}

/// The first English sense in a cleaned stretch: the first comma/semicolon piece made of
/// plain lowercase English words.
fn first_sense(s: &str) -> Option<String> {
    let english = Regex::new(r"^[a-z][a-z' \-]*[a-z]$").unwrap();
    for piece in clean(s).split([',', ';', ':', '.', '=']) {
        let p = piece.split_whitespace().collect::<Vec<_>>().join(" ");
        if p.len() >= 2 && english.is_match(&p) && p != "id" && !p.starts_with("of ") {
            return Some(p);
        }
    }
    None
}

/// Gloss and name flag for a noun of `gender` (m, f, n): the sense after the matching
/// gender label, else the first sense. A sense that opens with "N." is a proper name.
fn noun_gloss(entries: &[String], gender: &str) -> (Option<String>, bool) {
    let tag = format!("<lex>{gender}.</lex>");
    for e in entries {
        if let Some(i) = e.find(&tag) {
            let rest = &e[i + tag.len()..];
            let is_name = rest.trim_start().starts_with("<ab>N.</ab>");
            let upto = rest.find("<lex>").map(|j| &rest[..j]).unwrap_or(rest);
            if let Some(g) = first_sense(upto) {
                return (Some(g), is_name);
            }
            return (None, is_name);
        }
    }
    (entries.iter().find_map(|e| first_sense(e.split_once(',').map(|x| x.1).unwrap_or(e))), false)
}

/// Gloss of a root (entries written in capitals, `VAD, Ⅰ. …`), or of a preverb + root
/// (`{@adhi,@} go to, approach` inside the root's entry).
fn verb_gloss(md: &HashMap<String, Vec<String>>, lemma: &str) -> Option<String> {
    let is_root = |e: &String| e.split_once('¦').map(|x| x.1.trim_start()).and_then(|b| b.chars().next()).map(|c| c.is_uppercase()).unwrap_or(false);
    if let Some(es) = md.get(lemma) {
        if let Some(e) = es.iter().find(|e| is_root(e)) {
            let body = e.split_once('¦').map(|x| x.1).unwrap_or(e);
            return first_sense(body.split_once(',').map(|x| x.1).unwrap_or(body));
        }
    }
    for (pv, spelled) in PREVERBS {
        let Some(root) = lemma.strip_prefix(spelled) else { continue };
        if root.is_empty() {
            continue;
        }
        let roots = [root.to_string(), root.replacen("cch", "ch", 1)];
        for r in roots {
            let Some(es) = md.get(&r) else { continue };
            for e in es.iter().filter(|e| is_root(e)) {
                let marker = format!("{{@{pv},@}}");
                if let Some(i) = e.find(&marker) {
                    let rest = &e[i + marker.len()..];
                    let upto = rest.find("{@").map(|j| &rest[..j]).unwrap_or(rest);
                    if let Some(g) = first_sense(upto) {
                        return Some(g);
                    }
                }
            }
        }
    }
    None
}

fn pos_of(upos: &str) -> Pos {
    match upos {
        "NOUN" => Pos::Noun,
        "VERB" => Pos::Verb,
        "ADJ" | "NUM" => Pos::Adjective,
        "PRON" => Pos::Pronoun,
        "ADV" | "PART" | "CONJ" | "SCONJ" | "CCONJ" | "INTJ" | "ADP" => Pos::Particle,
        _ => Pos::Other,
    }
}

pub struct SanskritLexicon {
    pub morphology: ParadigmMorphology,
    pub token_forms: Vec<(String, usize)>,
    pub info: SourceInfo,
}

impl SanskritLexicon {
    /// Build from DCS words (a wider set than the target text is fine: more attested
    /// forms) and Macdonell's dictionary (`md.txt`).
    pub fn from_words(words: &[Word], md_path: &Path) -> Result<Self> {
        let md = macdonell_entries(md_path)?;
        let mut by_lemma: BTreeMap<&str, Vec<&Word>> = BTreeMap::new();
        for w in words {
            if w.lemma.is_empty() || w.lemma == "_" || w.lemma.chars().any(|c| c.is_ascii_digit() || c.is_ascii_punctuation()) {
                continue;
            }
            by_lemma.entry(w.lemma.as_str()).or_default().push(w);
        }
        // Transitivity: a verb's finite forms share a sentence with an accusative noun.
        let mut acc_segments: HashSet<usize> = HashSet::new();
        for w in words {
            if w.upos == "NOUN" && w.feats.get("Case").map(String::as_str) == Some("Acc") {
                acc_segments.insert(w.segment);
            }
        }
        let mut lemmas = Vec::new();
        let mut forms = Vec::new();
        for (lemma, ws) in &by_lemma {
            let mut tags: HashMap<&str, u32> = HashMap::new();
            for w in ws {
                *tags.entry(w.upos.as_str()).or_default() += 1;
            }
            let tag = tags.iter().max_by_key(|(c, n)| (**n, **c)).map(|(c, _)| *c).unwrap_or("X");
            let pos = pos_of(tag);
            let citation = lemma.to_string();
            let mut inherent = Features::new();
            let mut meta = BTreeMap::new();
            let mut fs: Vec<(String, Features)> = Vec::new();
            let uninflected = matches!(pos, Pos::Particle | Pos::Other);
            let mut is_name = false;
            let gloss;
            if !uninflected {
                for w in ws.iter().filter(|w| w.upos == tag) {
                    let mut f = ud_features(&w.feats);
                    if pos == Pos::Noun {
                        f.retain(|k, _| k == "case" || k == "number");
                    }
                    if pos == Pos::Verb && f.contains_key("person") && f.get("tense").map(String::as_str) == Some("pres") && !f.contains_key("voice") {
                        if let Some(v) = present_voice(&w.form) {
                            f.insert("voice".into(), v.into());
                        }
                    }
                    if f.is_empty() {
                        continue;
                    }
                    if !fs.iter().any(|(x, y)| x == &w.form && y == &f) {
                        fs.push((w.form.clone(), f));
                    }
                }
            }
            let class = match pos {
                Pos::Noun => {
                    let mut g: HashMap<String, u32> = HashMap::new();
                    for w in ws.iter().filter(|w| w.upos == "NOUN") {
                        if let Some(v) = ud_features(&w.feats).remove("gender") {
                            *g.entry(v).or_default() += 1;
                        }
                    }
                    let gender = g.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))).map(|x| x.0).unwrap_or_else(|| "masc".into());
                    inherent.insert("gender".into(), gender.clone());
                    let (gl, name) = md.get(*lemma).map(|es| noun_gloss(es, &gender[..1])).unwrap_or((None, false));
                    gloss = gl;
                    is_name = name;
                    let stem = if citation.ends_with('ā') { "ā" } else if citation.ends_with('a') { "a" } else { citation.chars().last().map(|c| if "aeiouāīūṛ".contains(c) { "vowel" } else { "consonant" }).unwrap_or("") };
                    let class = format!("{stem} {gender}");
                    let generated = noun_paradigm(&citation, &class);
                    if !generated.is_empty() {
                        // A regular class: the generated table replaces attested forms, which
                        // include annotation slips (a neuter tagged masculine: jñānāḥ).
                        fs = generated;
                    }
                    // Nouns the texts almost never use in the plural (abstracts: sukha
                    // "happiness") keep only singular forms, so no "happinesses".
                    let n = ws.iter().filter(|w| w.upos == "NOUN" && w.feats.contains_key("Number")).count();
                    let pl = ws.iter().filter(|w| w.upos == "NOUN" && w.feats.get("Number").map(String::as_str) == Some("Plur")).count();
                    if n >= 10 && pl * 20 < n {
                        fs.retain(|(_, f)| f.get("number").map(String::as_str) == Some("sg"));
                        meta.insert("singular_only".into(), format!("{pl} of {n} tokens plural"));
                    }
                    class
                }
                Pos::Verb => {
                    gloss = verb_gloss(&md, lemma);
                    let finite: Vec<&&Word> = ws.iter().filter(|w| w.feats.contains_key("Person")).collect();
                    let with_acc = finite.iter().filter(|w| acc_segments.contains(&w.segment)).count();
                    if with_acc >= 2 && with_acc * 10 >= finite.len() * 3 {
                        meta.insert("trans".into(), "trans".into());
                    }
                    // A stem counts only if its generated present explains at least two
                    // thirds of the attested present indicatives in that voice, so one
                    // annotation slip (kirāmi under kṛ) can't make karoti "thematic".
                    let pres_ind = |voice: &str| -> Vec<&String> {
                        fs.iter()
                            .filter(|(_, f)| f.get("tense").map(String::as_str) == Some("pres") && f.get("mood").map(String::as_str) == Some("ind") && f.get("voice").map(String::as_str) == Some(voice))
                            .map(|(x, _)| x)
                            .collect()
                    };
                    let stem = fs.iter().filter_map(|(f, feat)| thematic_stem(f, feat)).find(|(stem, voice)| {
                        let gen: HashSet<String> = thematic_present(stem, voice).into_iter().map(|(f, _)| f).collect();
                        let att = pres_ind(voice);
                        let hit = att.iter().filter(|f| gen.contains(f.as_str())).count();
                        hit * 3 >= att.len() * 2
                    });
                    match stem {
                        Some((stem, voice)) => {
                            meta.insert("present_stem".into(), stem.clone());
                            // Generated present indicative replaces the attested one in this voice.
                            fs.retain(|(_, f)| !(f.get("tense").map(String::as_str) == Some("pres") && f.get("mood").map(String::as_str) == Some("ind") && f.get("voice").map(String::as_str) == Some(voice)));
                            for (f, feat) in thematic_present(&stem, voice) {
                                if !fs.iter().any(|(x, y)| x == &f && y == &feat) {
                                    fs.push((f, feat));
                                }
                            }
                            format!("thematic {voice}")
                        }
                        None => "other".into(),
                    }
                }
                Pos::Pronoun => {
                    gloss = md.get(*lemma).and_then(|es| es.iter().find_map(|e| first_sense(e.split_once(',').map(|x| x.1).unwrap_or(e))));
                    // DCS tags personal pronouns with case and number only; the person is
                    // the lemma's, and templates agree it with the verb.
                    let person = match *lemma {
                        "mad" => Some("1st"),
                        "tvad" => Some("2nd"),
                        _ => None,
                    };
                    if let Some(p) = person {
                        for (_, f) in fs.iter_mut() {
                            f.insert("person".into(), p.into());
                        }
                    }
                    match *lemma {
                        "mad" | "tvad" => "personal pron",
                        "tad" | "etad" | "idam" | "adas" | "enad" => "demonstrative pron",
                        "yad" => "relative pron",
                        "ka" => "interrogative pron",
                        _ => "",
                    }
                    .to_string()
                }
                Pos::Adjective => {
                    gloss = md.get(*lemma).and_then(|es| es.iter().find_map(|e| first_sense(e.split_once(',').map(|x| x.1).unwrap_or(e))));
                    String::new()
                }
                _ => {
                    gloss = md.get(*lemma).and_then(|es| es.iter().find_map(|e| first_sense(e.split_once(',').map(|x| x.1).unwrap_or(e))));
                    String::new()
                }
            };
            // DCS splits derivational affixes and prefixes off as lemmas of their own
            // (-tva, -tā "-ness", a- "un-", -vat "-like"); they are never taught as words.
            if AFFIXES.contains(lemma) {
                meta.insert("not_a_word".into(), "affix".into());
            }
            lemmas.push(Lemma {
                id: format!("dcs:{lemma}"),
                headword: lemma.to_string(),
                citation,
                pos,
                class,
                inherent,
                glosses: gloss.into_iter().collect(),
                meta,
                is_name,
                uninflected,
            });
            forms.push(fs);
        }
        let index: HashMap<&str, usize> = by_lemma.keys().enumerate().map(|(i, l)| (*l, i)).collect();
        let mut token_forms: Vec<(String, usize)> = words.iter().filter_map(|w| index.get(w.lemma.as_str()).map(|&i| (w.form.clone(), i))).collect();
        token_forms.sort();
        token_forms.dedup();
        let repo = md_path.parent().and_then(|p| p.parent()).unwrap_or(Path::new("."));
        Ok(Self {
            morphology: ParadigmMorphology::attested(lemmas, forms),
            token_forms,
            info: SourceInfo {
                id: "cdsl:md".into(),
                name: "Macdonell, A Practical Sanskrit Dictionary (1893), Cologne Digital Sanskrit Dictionaries".into(),
                licence: "CC-BY-NC-SA-3.0".into(),
                version: git_head(repo).unwrap_or_else(|| "unknown".into()),
                conditions: "Digitisation © The Sanskrit Library and Thomas Malten: non-commercial, share-alike, credit as given in the header.".into(),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slp1() {
        assert_eq!(slp1_to_iast("BU"), "bhū");
        assert_eq!(slp1_to_iast("aSva"), "aśva");
        assert_eq!(slp1_to_iast("kfzRa"), "kṛṣṇa");
    }

    #[test]
    fn retroflex_n() {
        assert_eq!(natva("rāmena"), "rāmeṇa");
        assert_eq!(natva("devena"), "devena");
        assert_eq!(natva("putrānām"), "putrāṇām");
        assert_eq!(natva("arthena"), "arthena");
    }

    #[test]
    fn paradigms() {
        let p = noun_paradigm("deva", "a masc");
        let get = |c: &str, n: &str| p.iter().find(|(_, f)| f["case"] == c && f["number"] == n).unwrap().0.clone();
        assert_eq!(get("nom", "sg"), "devaḥ");
        assert_eq!(get("acc", "pl"), "devān");
        assert_eq!(get("loc", "pl"), "deveṣu");
        let v = thematic_present("bhava", "act");
        assert!(v.iter().any(|(f, x)| f == "bhavanti" && x["person"] == "3rd" && x["number"] == "pl"));
        assert_eq!(thematic_stem("labhate", &feats(&[("tense", "pres"), ("mood", "ind"), ("number", "sg")])), Some(("labha".into(), "mid")));
        assert_eq!(thematic_stem("asti", &feats(&[("tense", "pres"), ("mood", "ind"), ("number", "sg")])), None);
    }

    #[test]
    fn glosses() {
        let e = vec!["{#yoga#}¦ yóg-a, <lex>m.</lex> [√ yuj] yoking; team".to_string()];
        assert_eq!(noun_gloss(&e, "m").0.as_deref(), Some("yoking"));
        let mut md = HashMap::new();
        md.insert("vad".to_string(), vec!["{#vad#}¦ VAD, <cl>Ⅰ.</cl> {@váda,@} 〈1.〉 <lex>P.</lex> speak, utter".to_string()]);
        md.insert("gam".to_string(), vec!["{#gam#}¦ GAM, <cl>Ⅰ.</cl> {@gáccha,@} go, move. {@adhi,@} go to, approach".to_string()]);
        assert_eq!(verb_gloss(&md, "vad").as_deref(), Some("speak"));
        assert_eq!(verb_gloss(&md, "adhigam").as_deref(), Some("go to"));
    }
}
