//! Pāli adapter: SuttaCentral bilara-data (corpus) and the Digital Pāḷi Dictionary
//! (lexicon and paradigms).
//!
//! Input assumptions are checked, not trusted: see `docs/ingestion-contract.md`.

use crate::model::{Features, Lemma, Pos, Segment, SourceInfo};
use crate::morph::{ParadigmMorphology, ParadigmRow};
use crate::text::{Corpus, Orthography};
use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

// ---------------------------------------------------------------- orthography

pub struct PaliOrthography;

impl Orthography for PaliOrthography {
    fn normalise(&self, s: &str) -> String {
        // Niggahīta is written ṃ (DPD), ṁ (SuttaCentral) or ŋ (older e-texts). Unify on ṃ.
        let s: String = s.nfc().collect::<String>().to_lowercase();
        s.replace('ṁ', "ṃ").replace('ŋ', "ṃ").replace('ɲ', "ñ")
    }

    fn tokenise(&self, s: &str) -> Vec<String> {
        s.split(|c: char| c.is_whitespace() || matches!(c, '-' | '—' | '–' | '/'))
            .map(|w| w.chars().filter(|c| c.is_alphabetic()).collect::<String>())
            .filter(|w| !w.is_empty())
            // "pe" (peyyāla) marks an abbreviated repetition in the edition, not a word.
            .filter(|w| w != "pe" && w != "pa")
            .collect()
    }

    fn unsandhi(&self, t: &str) -> Vec<String> {
        // Quotation particle: X + ti / iti. "bhāsissāmīti" -> "bhāsissāmi", "dhammanti" -> "dhammaṃ".
        let mut out = Vec::new();
        if let Some(base) = t.strip_suffix("ti") {
            if let Some(b) = base.strip_suffix('n') {
                out.push(format!("{b}ṃ"));
            }
            out.push(base.to_string());
            let mut chars: Vec<char> = base.chars().collect();
            if let Some(last) = chars.last_mut() {
                let short = match *last { 'ī' => Some('i'), 'ū' => Some('u'), 'ā' => Some('a'), _ => None };
                if let Some(s) = short {
                    *last = s;
                    out.push(chars.iter().collect());
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------- corpus

/// One collection (e.g. the Majjhima Nikāya) from SuttaCentral bilara-data.
pub struct BilaraCorpus {
    segments: Vec<Segment>,
    info: SourceInfo,
}

impl BilaraCorpus {
    /// `root` is a bilara-data checkout; `collection` a path under `root/pli/ms`, e.g.
    /// `sutta/dn`, `sutta/kn/snp`, `vinaya` or `abhidhamma/ds`. A bare sutta collection
    /// (`mn`) is read as `sutta/mn`. Sub-folders (SN and AN vaggas, KN books) are read too.
    pub fn load(root: &Path, collection: &str, orth: &dyn Orthography) -> Result<Self> {
        Self::load_with(root, collection, orth, false)
    }

    /// As `load`; with `verses`, each verse is one segment. Bilara splits verse texts such as
    /// the Dhammapada into half-lines (`dhp1:1` … `dhp1:6`); a half-line is rarely a sentence,
    /// so the half-lines of one verse (same id before the `:`, or before the last `.` where
    /// poems number their verses: `thig5.1:2.1`) are joined, keeping the first
    /// segment id. The work (`text_id`) is then the file, e.g. the chapter `dhp1-20`, which is
    /// also SuttaCentral's page for it.
    pub fn load_with(root: &Path, collection: &str, orth: &dyn Orthography, verses: bool) -> Result<Self> {
        let base = root.join("root/pli/ms");
        let dir = if base.join("sutta").join(collection).is_dir() { base.join("sutta").join(collection) } else { base.join(collection) };
        let mut files = Vec::new();
        collect_root_files(&dir, &mut files).with_context(|| format!("reading {}", dir.display()))?;
        if files.is_empty() {
            bail!("no *_root-pli-ms.json files under {}", dir.display());
        }
        // Natural order on the path below `dir`: mn2 before mn10, sn1.2 before sn1.10, sn2 after sn1.
        files.sort_by_key(|p| {
            let rel = p.strip_prefix(&dir).unwrap_or(p).to_string_lossy().to_string();
            (segment_key(&rel), rel)
        });
        let mut segments: Vec<Segment> = Vec::new();
        for f in files {
            let file_work = f.file_name().unwrap().to_string_lossy().trim_end_matches("_root-pli-ms.json").to_string();
            let mut last_verse = String::new();
            let raw = fs::read(&f)?;
            let text = String::from_utf8(raw).with_context(|| format!("{} is not UTF-8", f.display()))?;
            // serde_json preserves file order only with an ordered map; sort by segment id instead.
            let map: BTreeMap<String, String> = serde_json::from_str(&text)
                .with_context(|| format!("{} is not a flat JSON object of segment id -> text", f.display()))?;
            let mut segs: Vec<(String, String)> = map.into_iter().collect();
            segs.sort_by(|a, b| segment_key(&a.0).cmp(&segment_key(&b.0)));
            for (id, t) in segs {
                // Some books (Niddesa, Paṭisambhidāmagga, Paṭṭhāna…) mark lemmas in bold with
                // inline <b>…</b>; the tags are markup, not text.
                let t = strip_tags(&t);
                let (text_id, _) = id.split_once(':').with_context(|| format!("segment id without ':' : {id}"))?;
                // Segments x:0 and x:0.n are titles and headings, not running text.
                if id.split_once(':').map(|(_, n)| n == "0" || n.starts_with("0.")).unwrap_or(false) {
                    continue;
                }
                if verses {
                    // A chapter's last verse ends with its colophon ("Yamakavaggo paṭhamo."),
                    // which is not part of the verse.
                    let words: Vec<&str> = t.split_whitespace().collect();
                    if words.len() == 2 && words[0].ends_with("vaggo") {
                        continue;
                    }
                    let display = t.nfc().collect::<String>().replace('ṁ', "ṃ").trim().to_string();
                    // The verse is the id before the ':' in the Dhammapada (`dhp1:3`), and
                    // the part before the last '.' where verses are numbered within a poem,
                    // as in the Theragāthā, Therīgāthā and Sutta Nipāta (`thig5.1:2.3` is
                    // half-line 3 of verse 2 of poem 5.1).
                    let verse = match id.split_once(':') {
                        Some((_, n)) if n.contains('.') => &id[..id.rfind('.').unwrap()],
                        _ => text_id,
                    };
                    if verse == last_verse {
                        let s = segments.last_mut().unwrap();
                        s.text = format!("{} {}", s.text, orth.normalise(&t));
                        s.display = Some(format!("{} {}", s.display.take().unwrap_or_default(), display));
                    } else {
                        last_verse = verse.to_string();
                        segments.push(Segment { text_id: file_work.clone(), segment_id: id.clone(), text: orth.normalise(&t), display: Some(display) });
                    }
                    continue;
                }
                segments.push(Segment { text_id: text_id.to_string(), segment_id: id.clone(), text: orth.normalise(&t), display: Some(t.nfc().collect::<String>().replace('ṁ', "ṃ").trim().to_string()) });
            }
        }
        let version = git_head(root).unwrap_or_else(|| "unknown".into());
        Ok(Self {
            segments,
            info: SourceInfo {
                id: format!("suttacentral:{}", collection.rsplit('/').next().unwrap_or(collection)),
                name: format!("SuttaCentral bilara-data, Mahāsaṅgīti Pāli, {collection}"),
                licence: "CC0-1.0".into(),
                version,
                conditions: "SuttaCentral asks that its texts not be used for AI projects. Used here for counting only; no text is sent to an AI.".into(),
            },
        })
    }
}

fn strip_tags(s: &str) -> String {
    if !s.contains('<') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut depth = false;
    for c in s.chars() {
        match c {
            '<' => depth = true,
            '>' if depth => depth = false,
            _ if !depth => out.push(c),
            _ => {}
        }
    }
    out
}

fn collect_root_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            collect_root_files(&p, out)?;
        } else if p.to_string_lossy().ends_with("_root-pli-ms.json") {
            out.push(p);
        }
    }
    Ok(())
}

fn segment_key(id: &str) -> Vec<u32> {
    id.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse().unwrap_or(0)).collect()
}

impl Corpus for BilaraCorpus {
    fn info(&self) -> SourceInfo {
        self.info.clone()
    }
    fn segments(&self) -> &[Segment] {
        &self.segments
    }
}

pub fn git_head(dir: &Path) -> Option<String> {
    let out = std::process::Command::new("git").arg("-C").arg(dir).args(["rev-parse", "HEAD"]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

// ---------------------------------------------------------------- lexicon

pub struct DpdLexicon {
    pub morphology: ParadigmMorphology,
    /// Forms with enclitics attached, from DPD's `inflections_api_ca_eva_iti` column.
    pub enclitic_forms: Vec<(String, usize)>,
    pub info: SourceInfo,
    /// DPD's example sentences (`example_1/2` with `source_1/2`, `sutta_1/2`): canonical
    /// quotations with a reference, raw as DPD gives them.
    pub examples: Vec<DpdExample>,
}

#[derive(Debug, Clone)]
pub struct DpdExample {
    /// DPD's reference, e.g. `MN91`, `DHP408`, `SN48.50`.
    pub source: String,
    /// DPD's sutta or chapter name, e.g. `brahmāyusuttaṃ`.
    pub sutta: String,
    /// The quotation, with DPD's `<b>` marks and apostrophes for elision.
    pub text: String,
}

/// DPD `family_set` values whose members are living beings (people, gods, animals).
const ANIMATE_SETS: &[&str] = &[
    "agent nouns", "occupations", "people", "family members", "animals", "names of animals", "types of ascetics",
    "types of monastics", "types of ariyas", "types of supernatural beings", "castes", "epithets of the Buddha",
    "epithets of arahants", "great disciples", "types of elephants", "epithets of devas", "epithets of Sakka",
    "previous Buddhas", "ten kinds of wives", "names of monks", "names of nuns", "names of arahants", "names of deities",
    "names of laypeople", "names of Brahmans", "names of royalty", "names of ascetics", "names of paccekabuddhas",
    "six ascetic teachers", "pureland deities",
];

/// Head nouns of English glosses that name a living being ("wise *man*", "lay *disciple*").
const ANIMATE_HEADS: &[&str] = &[
    "man", "men", "woman", "women", "person", "people", "creature", "human", "mortal", "monk", "nun", "ascetic",
    "recluse", "renunciant", "renunciate", "monastic", "mendicant", "brahman", "priest", "king", "queen", "prince",
    "princess", "god", "goddess", "deity", "disciple", "pupil", "follower", "student", "son", "daughter", "child",
    "mother", "father", "brother", "sister", "wife", "husband", "friend", "companion", "teacher", "master", "enemy",
    "foe", "adversary", "opponent", "sage", "seer", "householder", "layperson", "layman", "laywoman", "devotee",
    "elephant", "horse", "cow", "bull", "ox", "bird", "animal", "dog", "deer", "lion", "tiger", "snake", "serpent",
    "fish", "monkey", "crow", "jackal", "servant", "slave", "minister", "merchant", "trader", "farmer", "hunter",
    "thief", "robber", "warrior", "soldier", "leader", "chief", "lord", "guest", "doctor", "physician", "carpenter",
    "barber", "fool", "idiot", "buddha", "arahant", "spirit", "ghost", "demon", "yakkha", "relative", "kinsman",
    "partner", "lover", "guy", "fellow", "doer", "giver", "speaker", "maker",
];

/// Whether a DPD noun names a living being, from DPD's own data: its semantic set
/// (`family_set`), else the head word of its first three English glosses. Deterministic;
/// a curriculum's reviewed `[meta]` overrides it.
pub fn dpd_animacy(family_set: &str, meaning_1: &str, meaning_2: &str) -> &'static str {
    let sets: Vec<&str> = family_set.split(';').map(str::trim).collect();
    if sets.iter().any(|s| ANIMATE_SETS.contains(s)) {
        return "animate";
    }
    for g in glosses(meaning_1, meaning_2).iter().take(3) {
        let g = g.to_lowercase();
        let w: Vec<&str> = g.split_whitespace().collect();
        // A gerund-led gloss names an act, not its doer ("becoming a monastic").
        if w.is_empty() || w[0].ends_with("ing") {
            continue;
        }
        let tail2 = if w.len() >= 2 { format!("{} {}", w[w.len() - 2], w[w.len() - 1]) } else { String::new() };
        if ANIMATE_HEADS.contains(w.last().unwrap()) || tail2 == "living being" || tail2 == "human being" || g.starts_with("one who") || g.starts_with("who ") {
            return "animate";
        }
    }
    "inanimate"
}

/// DPD reference prefix (`MN`, `DHP`, `TH`…) for a SuttaCentral collection (`mn`, `kn/dhp`).
pub fn dpd_prefix(collection: &str) -> Option<&'static str> {
    Some(match collection.rsplit('/').next()? {
        "mn" => "MN",
        "dn" => "DN",
        "sn" => "SN",
        "an" => "AN",
        "dhp" => "DHP",
        "ud" => "UD",
        "iti" => "ITI",
        "snp" => "SNP",
        "thag" => "TH",
        "thig" => "THI",
        _ => return None,
    })
}

impl DpdLexicon {
    /// Every DPD example from the canon (not commentaries or grammars), normalised and
    /// joined as SuttaCentral writes it: a usage sample for deterministic counts only.
    pub fn example_texts(&self, orth: &dyn Orthography) -> Vec<String> {
        let canon = ["MN", "DN", "SN", "AN", "DHP", "UD", "ITI", "SNP", "TH", "THI", "VIN", "JA", "KHP"];
        let mut seen = std::collections::HashSet::new();
        self.examples
            .iter()
            .filter(|e| canon.iter().any(|p| e.source.strip_prefix(p).map(|r| r.starts_with(|c: char| c.is_ascii_digit())).unwrap_or(false)))
            .map(|e| orth.normalise(&e.text.replace("<b>", "").replace("</b>", "").replace(['\'', '’'], "")))
            .filter(|t| seen.insert(t.clone()))
            .collect()
    }

    /// DPD example sentences quoted from one SuttaCentral collection, split into
    /// sentences (prose) or kept whole (verse), cleaned of DPD's markup. Each comes with
    /// its DPD reference turned into a SuttaCentral text number (`MN91` -> `mn`, `91`).
    pub fn examples_from(&self, collection: &str, orth: &dyn Orthography) -> Vec<crate::reading::Example> {
        let Some(prefix) = dpd_prefix(collection) else { return Vec::new() };
        let sc = collection.rsplit('/').next().unwrap_or(collection).to_string();
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for e in &self.examples {
            // "MN91" but not "MNa91" (commentary) or "THI71" for prefix "TH".
            let Some(num) = e.source.strip_prefix(prefix) else { continue };
            if !num.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                continue;
            }
            let clean = e.text.replace("<b>", "").replace("</b>", "");
            // Prose: one sentence at a time. Verse: the whole quotation (one verse).
            let parts: Vec<String> = if clean.contains('\n') {
                vec![clean.split('\n').map(str::trim).collect::<Vec<_>>().join(" ")]
            } else {
                let mut v = Vec::new();
                let mut cur = String::new();
                for ch in clean.chars() {
                    cur.push(ch);
                    if matches!(ch, '.' | '?' | '!') {
                        v.push(std::mem::take(&mut cur));
                    }
                }
                v.push(cur);
                v.into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
            };
            for p in parts {
                // DPD marks elision with an apostrophe (n'atthi); SuttaCentral writes the
                // word joined (natthi). Read it joined, show it as DPD prints it.
                let text = orth.normalise(&p.replace(['\'', '’'], ""));
                if !seen.insert(text.clone()) {
                    continue;
                }
                let display = crate::english::capitalise(p.trim());
                out.push(crate::reading::Example {
                    collection: sc.clone(),
                    number: num.to_string(),
                    citation: format!("{} {}", crate::reading::collection_label(&sc), num),
                    work: e.sutta.split(',').last().unwrap_or("").trim().to_string(),
                    text,
                    display,
                    source: "Digital Pāḷi Dictionary".into(),
                });
            }
        }
        out
    }
}

/// Map one DPD grammar tag (e.g. `masc nom sg`, `reflx pr 3rd pl`) to features.
pub fn dpd_tag_features(tag: &str) -> Option<Features> {
    let mut f = Features::new();
    for t in tag.split_whitespace() {
        let (k, v) = match t {
            "masc" | "fem" | "nt" | "x" => ("gender", t),
            "nom" | "acc" | "instr" | "dat" | "abl" | "gen" | "loc" | "voc" => ("case", t),
            "sg" | "pl" => ("number", t),
            "1st" | "2nd" | "3rd" => ("person", t),
            "pr" | "imp" | "opt" | "fut" | "aor" | "perf" | "imperf" | "cond" => ("tense", t),
            "reflx" => ("voice", t),
            "in" | "comps" => return None, // "in comps": compound-initial form, not a word
            other => ("other", other),
        };
        f.insert(k.to_string(), v.to_string());
    }
    (!f.is_empty()).then_some(f)
}

fn dpd_pos(pos: &str) -> (Pos, Features) {
    match pos {
        "masc" | "fem" | "nt" => (Pos::Noun, [("gender".to_string(), pos.to_string())].into()),
        "pr" => (Pos::Verb, Features::new()),
        "adj" | "pp" | "prp" | "ptp" => (Pos::Adjective, Features::new()),
        "pron" => (Pos::Pronoun, Features::new()),
        "ind" | "prefix" | "sandhi" | "idiom" => (Pos::Particle, Features::new()),
        _ => (Pos::Other, Features::new()),
    }
}

/// First gloss of a DPD meaning: `man; male; person` -> `man`; strips parentheses.
pub fn glosses(meaning_1: &str, meaning_2: &str) -> Vec<String> {
    let src = if meaning_1.trim().is_empty() { meaning_2 } else { meaning_1 };
    src.split(';')
        .map(|g| {
            let mut s = String::new();
            let mut depth = 0;
            for c in g.chars() {
                match c {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ if depth == 0 => s.push(c),
                    _ => {}
                }
            }
            s.split_whitespace().collect::<Vec<_>>().join(" ")
        })
        .filter(|g| !g.is_empty())
        .collect()
}

impl DpdLexicon {
    /// `root` is a dpd-db checkout with `db/backup_tsv/dpd_headwords_part_*.tsv` and
    /// `db/inflections/templates/*.tsv`.
    pub fn load(root: &Path, orth: &dyn Orthography) -> Result<Self> {
        let paradigms = load_templates(&root.join("db/inflections/templates"), orth)?;
        let dir = root.join("db/backup_tsv");
        let mut parts: Vec<PathBuf> = fs::read_dir(&dir)
            .with_context(|| format!("reading {}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("dpd_headwords_part_"))
            .collect();
        parts.sort();
        if parts.is_empty() {
            bail!("no dpd_headwords_part_*.tsv in {}", dir.display());
        }
        let mut lemmas = Vec::new();
        let mut stems = Vec::new();
        let mut enclitic_forms = Vec::new();
        let mut examples = Vec::new();
        for p in parts {
            let mut rdr = csv::ReaderBuilder::new().delimiter(b'\t').flexible(true).from_path(&p)?;
            let headers = rdr.headers()?.clone();
            let col = |name: &str| headers.iter().position(|h| h == name).with_context(|| format!("column {name} missing in {}", p.display()));
            let (c_id, c_lemma, c_pos, c_m1, c_m2, c_stem, c_pattern, c_trans, c_plus, c_api) = (
                col("id")?, col("lemma_1")?, col("pos")?, col("meaning_1")?, col("meaning_2")?, col("stem")?,
                col("pattern")?, col("trans")?, col("plus_case")?, col("inflections_api_ca_eva_iti")?,
            );
            let (c_grammar, c_compound, c_root) = (col("grammar")?, col("compound_type")?, col("root_key")?);
            let c_set = col("family_set")?;
            let c_ex: Vec<(usize, usize, usize)> =
                vec![(col("source_1")?, col("sutta_1")?, col("example_1")?), (col("source_2")?, col("sutta_2")?, col("example_2")?)];
            for rec in rdr.records() {
                let rec = rec?;
                let g = |i: usize| rec.get(i).unwrap_or("");
                let headword = orth.normalise(g(c_lemma));
                let citation = headword.split_whitespace().next().unwrap_or("").to_string();
                let (pos, inherent) = dpd_pos(g(c_pos));
                let m1 = g(c_m1);
                let first_gloss = m1.split(';').next().unwrap_or("");
                let is_name = first_gloss.contains("name of") || first_gloss.contains("proper name") || first_gloss.contains("family name") || first_gloss.contains("clan name");
                let stem_raw = g(c_stem);
                let grammar = g(c_grammar);
                let dpd_pos = g(c_pos);
                // Entries that are not independent inflecting words: letters, roots, affixes;
                // compound-initial forms ("in comps"); and headwords that are themselves an
                // inflected form of another lemma ("masc, nom pl of bhikkhu").
                // Grammarians' senses ("(gram) next letter", "second consonant of each vagga")
                // are metalanguage, not words a learner meets in the suttas.
                let gram_term = g(c_set).split(';').any(|x| x.trim() == "grammatical terms") || m1.trim_start().starts_with("(gram)");
                let not_a_word = matches!(dpd_pos, "letter" | "root" | "suffix" | "prefix" | "cs" | "ve")
                    || gram_term
                    || grammar.contains("in comps")
                    || grammar.split(',').any(|p| p.trim() == "prefix")
                    || is_form_entry(grammar);
                // "*" marks paradigms written out in full in the template (empty stem); "!" marks
                // an irregular stem used as is.
                let stem = if stem_raw == "*" { String::new() } else { orth.normalise(&stem_raw.replace('!', "")) };
                let uninflected = stem_raw == "-" && !not_a_word;
                let class = if stem_raw == "-" || not_a_word { String::new() } else { g(c_pattern).to_string() };
                let mut meta = BTreeMap::new();
                meta.insert("dpd_pos".into(), g(c_pos).to_string());
                if !g(c_trans).is_empty() { meta.insert("trans".into(), g(c_trans).to_string()); }
                // Semantic tags for sentence templates (generate.rs `select_*`): nouns are
                // animate or inanimate; a transitive verb wants a living being as its subject.
                if matches!(dpd_pos, "masc" | "fem" | "nt") {
                    meta.insert("animacy".into(), dpd_animacy(g(c_set), m1, g(c_m2)).into());
                }
                if matches!(g(c_trans), "trans" | "ditrans") {
                    meta.insert("select_subject".into(), "animacy=animate".into());
                }
                if !g(c_plus).is_empty() { meta.insert("plus_case".into(), g(c_plus).to_string()); }
                if !g(c_compound).is_empty() || grammar.split(',').any(|p| p.trim() == "comp") {
                    meta.insert("compound".into(), "yes".into());
                }
                if not_a_word { meta.insert("not_a_word".into(), "yes".into()); }
                if !g(c_root).is_empty() { meta.insert("root".into(), g(c_root).to_string()); }
                if !grammar.is_empty() { meta.insert("grammar".into(), grammar.to_string()); }
                if grammar.split(|c: char| c == ',' || c.is_whitespace()).any(|w| w == "caus") {
                    meta.insert("causative".into(), "yes".into());
                }
                for &(cs, cu, ce) in &c_ex {
                    if !g(ce).trim().is_empty() && !g(cs).is_empty() {
                        examples.push(DpdExample { source: g(cs).to_string(), sutta: g(cu).to_string(), text: g(ce).to_string() });
                    }
                }
                let idx = lemmas.len();
                for f in g(c_api).split(',').filter(|f| !f.is_empty()) {
                    enclitic_forms.push((orth.normalise(f), idx));
                }
                // A headword that is one inflected form of another word ("bhante: voc sg of
                // bhadanta") is still that word on the page: map the form to it, without
                // features, so readers can gloss it.
                if is_form_entry(grammar) && !m1.is_empty() && !grammar.contains("in comps") {
                    enclitic_forms.push((citation.clone(), idx));
                    meta.insert("form_entry".into(), "yes".into());
                }
                lemmas.push(Lemma {
                    id: format!("dpd:{}", g(c_id)),
                    headword,
                    citation,
                    pos,
                    class,
                    inherent,
                    glosses: if pos == Pos::Verb {
                        // DPD glosses verbs in the 3rd person singular ("goes"); the core wants
                        // base forms. Glosses that aren't 3sg-shaped can't be converted safely.
                        {
                            // Copular senses ("is") go last: "becomes" makes a better lesson gloss.
                            let mut v: Vec<String> = glosses(m1, g(c_m2)).iter().filter_map(|g| crate::english::base_form(g)).collect();
                            v.sort_by_key(|g| g.starts_with("be ") || g == "be");
                            v
                        }
                    } else {
                        glosses(m1, g(c_m2))
                    },
                    meta,
                    is_name,
                    uninflected,
                });
                stems.push(vec![Some(stem)]);
            }
        }
        let mut paradigms = paradigms;
        merge_derived_forms(&mut lemmas, &mut stems, &mut paradigms);
        let version = git_head(root).unwrap_or_else(|| "unknown".into());
        Ok(Self {
            morphology: ParadigmMorphology::new(lemmas, stems, paradigms),
            enclitic_forms,
            examples,
            info: SourceInfo {
                id: "dpd".into(),
                name: "Digital Pāḷi Dictionary (Bodhirasa Bhikkhu)".into(),
                licence: "CC-BY-NC-SA-4.0".into(),
                version,
                conditions: "Non-commercial, share-alike: everything derived from DPD inherits CC BY-NC-SA 4.0.".into(),
            },
        })
    }
}

/// DPD gives each non-finite form and aorist of a verb its own headword ("gantvā: abs of
/// gacchati", "gacchanta: prp of gacchati", "agamāsi: aor of gacchati"). A learner meets them
/// as forms of one verb, and frequency is counted by root, so they are folded into the
/// present-tense verb's paradigm with a `form` feature (abs, inf, ger, prp, pp, ptp) or
/// their own `tense` (aor), and the separate headwords stop being words of their own.
fn merge_derived_forms(lemmas: &mut [Lemma], stems: &mut [Vec<Option<String>>], paradigms: &mut HashMap<String, Vec<ParadigmRow>>) {
    const KINDS: [&str; 13] = ["abs", "inf", "ger", "aor", "imperf", "perf", "cond", "opt", "imp", "fut", "prp", "pp", "ptp"];
    let mut parents: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, l) in lemmas.iter().enumerate() {
        if l.meta.get("dpd_pos").map(String::as_str) == Some("pr") && !l.meta.contains_key("not_a_word") && !l.class.is_empty() {
            parents.entry(l.citation.clone()).or_default().push(i);
        }
    }
    let mut children: BTreeMap<usize, Vec<(usize, &'static str)>> = BTreeMap::new();
    for (i, l) in lemmas.iter().enumerate() {
        let Some(kind) = l.meta.get("dpd_pos").and_then(|p| KINDS.iter().find(|k| **k == p.as_str())) else { continue };
        if l.meta.contains_key("not_a_word") && !l.uninflected && l.class.is_empty() {
            continue;
        }
        let grammar = l.meta.get("grammar").cloned().unwrap_or_default();
        // "aor of gacchati", "pp of karoti, in comps" (compound-only forms stay out).
        let Some(parent) = grammar.split(',').find_map(|part| {
            let w: Vec<&str> = part.split_whitespace().collect();
            (w.len() == 3 && w[0] == *kind && w[1] == "of").then(|| w[2].to_string())
        }) else { continue };
        if grammar.contains("in comps") {
            continue;
        }
        let Some(ps) = parents.get(&parent) else { continue };
        let root = l.meta.get("root");
        for &p in ps {
            if root.is_some() && lemmas[p].meta.get("root").is_some() && lemmas[p].meta.get("root") != root {
                continue;
            }
            children.entry(p).or_default().push((i, kind));
        }
    }
    let mut folded: Vec<(usize, String)> = Vec::new();
    for (p, kids) in children {
        let Some(base) = paradigms.get(&lemmas[p].class).cloned() else { continue };
        let mut rows = base;
        let mut seen: std::collections::HashSet<(String, String)> = Default::default();
        for (c, kind) in kids {
            let child = &lemmas[c];
            let extra: Vec<ParadigmRow> = if child.uninflected {
                vec![ParadigmRow { endings: vec![child.citation.clone()], features: Features::new(), stem: 0 }]
            } else {
                paradigms.get(&child.class).cloned().unwrap_or_default()
            };
            let Some(child_stem) = stems[c].first().cloned().flatten() else { continue };
            let stem_text = if child.uninflected { String::new() } else { child_stem };
            let idx = match stems[p].iter().position(|s| s.as_deref() == Some(stem_text.as_str())) {
                Some(k) if k > 0 => k,
                _ => {
                    stems[p].push(Some(stem_text.clone()));
                    stems[p].len() - 1
                }
            };
            for mut r in extra {
                if !matches!(kind, "aor" | "imperf" | "perf" | "cond" | "opt" | "imp" | "fut") {
                    r.features.insert("form".into(), kind.to_string());
                }
                r.endings.retain(|e| seen.insert((format!("{stem_text}{e}"), crate::model::features_label(&r.features))));
                if r.endings.is_empty() {
                    continue;
                }
                r.stem = idx;
                rows.push(r);
            }
            folded.push((c, lemmas[p].id.clone()));
        }
        let key = format!("dpd-derived:{}", lemmas[p].id);
        lemmas[p].meta.insert("paradigm".into(), key.clone());
        paradigms.insert(key, rows);
    }
    for (c, parent) in folded {
        let l = &mut lemmas[c];
        l.meta.insert("derived_of".into(), parent);
        l.meta.insert("not_a_word".into(), "yes".into());
        l.class.clear();
        l.uninflected = false;
    }
}

/// "masc, nom pl of bhikkhu", "pr, opt 3rd sg of bhavati": the headword is itself one
/// inflected form of another lemma, so its "paradigm" would only add spurious analyses.
fn is_form_entry(grammar: &str) -> bool {
    grammar.split(',').any(|part| {
        let w: Vec<&str> = part.split_whitespace().collect();
        match w.iter().position(|x| *x == "of") {
            Some(i) => w[..i].iter().any(|x| *x == "sg" || *x == "pl"),
            None => false,
        }
    })
}

/// DPD inflection templates: first row is a header; each later row is a label followed
/// by (endings, tag) pairs, endings comma-separated.
fn load_templates(dir: &Path, orth: &dyn Orthography) -> Result<HashMap<String, Vec<ParadigmRow>>> {
    let mut out = HashMap::new();
    for e in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let p = e?.path();
        if p.extension().map(|x| x != "tsv").unwrap_or(true) {
            continue;
        }
        let text = fs::read_to_string(&p).with_context(|| format!("{} is not UTF-8", p.display()))?;
        let mut lines = text.lines();
        let header = lines.next().unwrap_or("");
        let name = header.split('\t').next().unwrap_or("").trim().to_string();
        let mut rows = Vec::new();
        for line in lines {
            let cells: Vec<&str> = line.split('\t').collect();
            for pair in cells.get(1..).unwrap_or(&[]).chunks(2) {
                let (endings, tag) = (pair[0].trim(), pair.get(1).map(|s| s.trim()).unwrap_or(""));
                if endings.is_empty() || tag.is_empty() {
                    continue;
                }
                let Some(features) = dpd_tag_features(tag) else { continue };
                let endings = endings.split(',').map(|e| orth.normalise(e.trim())).filter(|e| !e.is_empty()).collect();
                rows.push(ParadigmRow { endings, features, stem: 0 });
            }
        }
        if !name.is_empty() {
            out.insert(name, rows);
        }
    }
    if out.is_empty() {
        bail!("no inflection templates in {}", dir.display());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::dpd_animacy;

    #[test]
    fn animacy_from_dpd_fields() {
        assert_eq!(dpd_animacy("", "monk; monastic; mendicant", ""), "animate");
        assert_eq!(dpd_animacy("agent nouns", "speaker; preacher", ""), "animate");
        assert_eq!(dpd_animacy("", "being; becoming; existence", ""), "inanimate"); // bhava
        assert_eq!(dpd_animacy("", "being; living being; creature", ""), "animate"); // satta
        assert_eq!(dpd_animacy("", "(vinaya) novice ordination; renunciation; becoming a monastic", ""), "inanimate");
        assert_eq!(dpd_animacy("", "wise man; sage", ""), "animate");
        assert_eq!(dpd_animacy("", "village; hamlet", ""), "inanimate");
        assert_eq!(dpd_animacy("bodyparts", "nose", ""), "inanimate");
    }
}
