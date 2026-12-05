//! Curriculum files: a lesson sequence plus, for encoded lessons, what vocabulary each
//! lesson introduces and which sentence templates it unlocks. Language-neutral: all
//! language knowledge is in the TOML (class names, feature values, word order).

use crate::model::{Features, Pos};
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Deserialize)]
pub struct Curriculum {
    pub id: String,
    pub language: String,
    pub title: String,
    /// Credit for the lesson sequence (order only; never text, vocabulary or exercises).
    pub sequence_credit: String,
    /// Where the lesson order comes from: required, shown in course credits.
    pub order_source: OrderSource,
    pub target_text: String,
    /// How teaching text names the target text, e.g. "the Majjhima" (see `{text_name}`).
    #[serde(default)]
    pub text_name: Option<String>,
    #[serde(default)]
    pub items_per_direction: usize,
    pub lesson: Vec<Lesson>,
    /// Reviewed English glosses that replace the dictionary's, keyed by citation form
    /// (a dictionary's first sense is often not the one the text uses).
    #[serde(default)]
    pub glosses: BTreeMap<String, String>,
    /// Reviewed word metadata merged into each lemma's `meta`, keyed by citation form, for
    /// facts no source gives but templates need: `"རྒྱལ་པོ" = { animate = "yes" }`, or what
    /// kind of object a verb takes. Slots and vocabulary rules filter on it with
    /// `require_meta`, so a template can keep "the king offered the gem" and leave out
    /// "the gem offered the king".
    #[serde(default)]
    pub meta: BTreeMap<String, BTreeMap<String, String>>,
    /// Reviewed vocabulary corrections (see `VocabularyOverrides`).
    #[serde(default)]
    pub vocabulary: VocabularyOverrides,
    /// Reading extracts from the target text (phase one after each lesson, phase two stages).
    #[serde(default)]
    pub reading: Option<crate::reading::ReadingSpec>,
    /// Makes this a bridge course for graduates of another course (see `BridgeSpec`):
    /// its lessons only define the grammar they already know and are not taught again.
    #[serde(default)]
    pub bridge: Option<crate::reading::BridgeSpec>,
    /// Remaining lessons in sequence: topics only, not yet encoded.
    #[serde(default)]
    pub outline: Vec<OutlineEntry>,
}

/// Reviewed corrections to automatic vocabulary choice, for a text where the counts mislead.
#[derive(Debug, Default, Deserialize)]
pub struct VocabularyOverrides {
    /// Citation forms to teach even though a proper name shares them (by default the
    /// engine skips those, e.g. *citta* "mind" vs Citta the householder, because counts
    /// can't tell them apart). Only for words the text clearly uses as common nouns.
    #[serde(default)]
    pub allow_name_homonyms: Vec<String>,
    /// Headwords (`atta 2.1`) or citation forms (`vāti`) never to teach: lemmas that the
    /// frequency count credits with another word's tokens (e.g. *vā* "or" counted as *vāti* "blow").
    #[serde(default)]
    pub exclude: Vec<String>,
}

/// The grammar a curriculum's lesson order follows. Only the order is used, restated in
/// our own words; `licence` records the book's status (e.g. public domain, all rights
/// reserved), `note` what was and wasn't taken.
#[derive(Debug, Deserialize, serde::Serialize, Clone)]
pub struct OrderSource {
    pub title: String,
    pub author: String,
    pub edition: String,
    pub licence: String,
    pub note: String,
    #[serde(default)]
    pub url: Option<String>,
}

/// A paradigm table shown in a lesson's teaching section, filled from the morphology.
#[derive(Debug, Deserialize, Clone)]
pub struct TableSpec {
    pub title: String,
    /// "paradigm" (default): forms of one word by feature. "usage": for languages without
    /// paradigms, the commonest phrases of the target text containing the `example` word,
    /// each with a word-by-word gloss (attested by construction).
    #[serde(default)]
    pub kind: Option<String>,
    /// Usage tables: words of context after and before the example word (default 1 and 0),
    /// and the most phrases to show (default 8).
    #[serde(default)]
    pub after: Option<usize>,
    #[serde(default)]
    pub before: Option<usize>,
    #[serde(default)]
    pub limit: Option<usize>,
    pub pos: Pos,
    /// Inflection class of the example word; the lesson's first new word of this class
    /// is used, else the commonest in the text.
    #[serde(default)]
    pub class: Option<String>,
    /// Citation form of the example word, overriding the automatic choice.
    #[serde(default)]
    pub example: Option<String>,
    /// Feature shown down the rows and across the columns, e.g. "case" and "number".
    /// Not used by usage tables.
    #[serde(default)]
    pub rows: String,
    #[serde(default)]
    pub cols: String,
    /// Values to show, in order (default: every value present, in grammar order).
    #[serde(default)]
    pub row_values: Vec<String>,
    #[serde(default)]
    pub col_values: Vec<String>,
    /// Fixed features for every cell, e.g. { tense = "pres", mood = "ind", voice = "act" }.
    #[serde(default)]
    pub filter: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub struct OutlineEntry {
    pub number: u32,
    pub topic: String,
}

#[derive(Debug, Deserialize)]
pub struct Lesson {
    pub number: u32,
    pub topic: String,
    /// Teaching text shown before the exercises (Markdown). Original wording only: never
    /// copied from the grammar the order follows. Reviewed by scholars like the items.
    #[serde(default)]
    pub explain: Option<String>,
    #[serde(default)]
    pub table: Vec<TableSpec>,
    /// New lemmas introduced, per part of speech.
    pub vocab: Vec<VocabRule>,
    pub template: Vec<Template>,
}

#[derive(Debug, Deserialize)]
pub struct VocabRule {
    pub pos: Pos,
    pub count: usize,
    /// Allowed inflection classes (cumulative classes are the union over lessons). Empty:
    /// any class (uninflected languages).
    #[serde(default)]
    pub classes: Vec<String>,
    /// Named words to teach here, by citation form, most frequent first: function words
    /// (negatives, particles) are grammar, taught in the lesson that teaches their
    /// construction rather than by frequency alone. Other candidates are skipped.
    #[serde(default)]
    pub words: Vec<String>,
    /// Lemma metadata that must match, e.g. { trans = "trans" }.
    #[serde(default)]
    pub require_meta: BTreeMap<String, String>,
    /// Compounds are excluded unless allowed (the brief: compounds are never generated).
    #[serde(default)]
    pub allow_compounds: bool,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Template {
    pub id: String,
    pub slots: Vec<Slot>,
    /// Canonical target-language order of slot names.
    pub target_order: Vec<String>,
    /// English pattern with {Slot} placeholders. Nouns render with "the".
    pub english: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Slot {
    pub name: String,
    #[serde(default)]
    pub pos: Option<Pos>,
    /// Required features. A value starting with `$` is a variable shared across slots
    /// (agreement); variables range over `values` below.
    #[serde(default)]
    pub features: BTreeMap<String, String>,
    #[serde(default)]
    pub require_meta: BTreeMap<String, String>,
    /// For `pos = "article"`: the noun slot whose case, number and gender the article
    /// takes. That slot must come earlier in `slots`. Articles add no English word (the
    /// noun's "the" already covers them).
    #[serde(default)]
    pub agree: Option<String>,
    /// For an accusative noun slot: the verb slot it is the object of (default: the first
    /// verb slot). Decides the English preposition ("goes to the village").
    #[serde(default)]
    pub object_of: Option<String>,
    /// Fixed word (e.g. a postposition), looked up by headword and verified like any form.
    #[serde(default)]
    pub literal: Option<Literal>,
    /// Render a noun without an article in English ("there is no form", "form is
    /// emptiness"), for constructions where "the" would be wrong.
    #[serde(default)]
    pub bare: bool,
    /// English form of a verb slot when the language marks no tense or person:
    /// "base" ("does not {V}" → "does not arise") or "ing" ("relying on"). Default: 3rd
    /// person singular present ("arises").
    #[serde(default)]
    pub english_form: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Literal {
    pub headword: String,
    /// Other words the grader accepts in its place (e.g. saha for saddhiṃ).
    #[serde(default)]
    pub accept: Vec<String>,
    pub english: String,
}

/// Values a `$variable` can take.
pub const VARIABLE_VALUES: &[&str] = &["sg", "pl"];
/// Values a `$variable` bound to `person` takes.
pub const PERSON_VALUES: &[&str] = &["1st", "2nd", "3rd"];

impl Curriculum {
    pub fn load(path: &Path) -> Result<Self> {
        let mut value = load_value(path, 0)?;
        // A course that extends another can change single lessons or reading stages without
        // copying the whole list: each `[[lesson_patch]]` / `[[stage_patch]]` names a
        // `number` and sets the fields it gives (e.g. a verse course reusing the
        // Dhammapada's sequence with explanations that suit its own text).
        apply_patches(&mut value, "lesson_patch", &["lesson"])?;
        apply_patches(&mut value, "stage_patch", &["reading", "stage"])?;
        // `text_name` (e.g. "the Majjhima") fills `{text_name}` / `{Text_name}` in teaching
        // text, so a shared lesson sequence can name each course's own text.
        if let Some(name) = value.get("text_name").and_then(|v| v.as_str()).map(str::to_string) {
            let mut cap = name.clone();
            if let Some(f) = cap.get(0..1) {
                cap = f.to_uppercase() + &cap[1..];
            }
            fill(&mut value, &name, &cap);
        }
        let mut c: Curriculum = value.try_into().with_context(|| format!("parsing {}", path.display()))?;
        if let Some(b) = c.bridge.as_mut() {
            let dir = path.parent().unwrap_or(Path::new(".")).join(&b.prior_items);
            b.load_known(&dir)?;
            if c.reading.is_none() {
                bail!("{}: a bridge needs a [reading] section", path.display());
            }
        }
        if c.order_source.title.trim().is_empty() || c.order_source.licence.trim().is_empty() {
            bail!("{}: order_source needs a title and a licence status", path.display());
        }
        for l in &c.lesson {
            for t in &l.template {
                for name in &t.target_order {
                    if !t.slots.iter().any(|s| &s.name == name) {
                        bail!("lesson {} template {}: target_order names unknown slot {name}", l.number, t.id);
                    }
                }
                for s in &t.slots {
                    if s.literal.is_none() && s.pos.is_none() {
                        bail!("lesson {} template {} slot {}: needs pos or literal", l.number, t.id, s.name);
                    }
                    if s.pos == Some(Pos::Article) && s.agree.is_none() {
                        bail!("lesson {} template {} slot {}: article needs agree", l.number, t.id, s.name);
                    }
                    if let Some(a) = &s.agree {
                        let before = t.slots.iter().take_while(|x| x.name != s.name).any(|x| &x.name == a && x.pos == Some(Pos::Noun));
                        if !before {
                            bail!("lesson {} template {} slot {}: agree must name an earlier noun slot", l.number, t.id, s.name);
                        }
                    }
                    if let Some(o) = &s.object_of {
                        if !t.slots.iter().any(|x| &x.name == o && x.pos == Some(Pos::Verb)) {
                            bail!("lesson {} template {} slot {}: object_of must name a verb slot", l.number, t.id, s.name);
                        }
                    }
                    // Articles add no English; agreeing adjectives attach to their noun's English.
                    if s.pos == Some(Pos::Article) || (matches!(s.pos, Some(Pos::Adjective) | Some(Pos::Pronoun)) && s.agree.is_some()) {
                        continue;
                    }
                    if !t.english.contains(&format!("{{{}}}", s.name)) && !t.english.contains(&format!("{{subj:{}}}", s.name)) {
                        bail!("lesson {} template {}: english pattern lacks {{{}}}", l.number, t.id, s.name);
                    }
                }
            }
        }
        Ok(c)
    }
}

/// Read a curriculum file as TOML, resolving `extends = "other.toml"` (a path relative to
/// this file): the other file is loaded first and this file's keys are laid over it.
/// Tables merge key by key (so `[glosses]` or `[reading]` can change single entries);
/// anything else, arrays included, is replaced whole. Lets one lesson sequence serve
/// many target texts without copying it.
fn load_value(path: &Path, depth: usize) -> Result<toml::Value> {
    if depth > 4 {
        bail!("{}: extends nests too deep", path.display());
    }
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut v: toml::Value = toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    let parent = match v.as_table_mut().and_then(|t| t.remove("extends")) {
        None => return Ok(v),
        Some(toml::Value::String(p)) => p,
        Some(_) => bail!("{}: extends must be a file name", path.display()),
    };
    let base_path = path.parent().unwrap_or(Path::new(".")).join(parent);
    let mut base = load_value(&base_path, depth + 1)?;
    merge(&mut base, v);
    Ok(base)
}

fn apply_patches(value: &mut toml::Value, key: &str, path: &[&str]) -> Result<()> {
    let Some(patches) = value.as_table_mut().and_then(|t| t.remove(key)) else { return Ok(()) };
    let patches = patches.as_array().cloned().with_context(|| format!("[[{key}]] must be an array of tables"))?;
    let mut target = Some(&mut *value);
    for p in path {
        target = target.and_then(|v| v.get_mut(*p));
    }
    let list = target.and_then(|v| v.as_array_mut()).with_context(|| format!("[[{key}]]: nothing to patch"))?;
    for patch in patches {
        let fields = patch.as_table().with_context(|| format!("[[{key}]] entries must be tables"))?;
        let n = fields.get("number").and_then(|x| x.as_integer()).with_context(|| format!("[[{key}]] needs a number"))?;
        let entry = list
            .iter_mut()
            .find(|e| e.get("number").and_then(|x| x.as_integer()) == Some(n))
            .with_context(|| format!("[[{key}]]: no entry numbered {n}"))?;
        let entry = entry.as_table_mut().unwrap();
        for (k, v) in fields {
            entry.insert(k.clone(), v.clone());
        }
    }
    Ok(())
}

fn fill(v: &mut toml::Value, name: &str, cap: &str) {
    match v {
        toml::Value::String(s) if s.contains("{text_name}") || s.contains("{Text_name}") => {
            *s = s.replace("{text_name}", name).replace("{Text_name}", cap);
        }
        toml::Value::Table(t) => t.iter_mut().for_each(|(_, x)| fill(x, name, cap)),
        toml::Value::Array(a) => a.iter_mut().for_each(|x| fill(x, name, cap)),
        _ => {}
    }
}

fn merge(base: &mut toml::Value, over: toml::Value) {
    match (base, over) {
        (toml::Value::Table(b), toml::Value::Table(o)) => {
            for (k, v) in o {
                match b.get_mut(&k) {
                    Some(bv) if bv.is_table() && v.is_table() => merge(bv, v),
                    _ => {
                        b.insert(k, v);
                    }
                }
            }
        }
        (b, o) => *b = o,
    }
}

/// Resolve `$var` placeholders in a slot's features.
pub fn bind(features: &BTreeMap<String, String>, vars: &BTreeMap<String, String>) -> Features {
    features
        .iter()
        .map(|(k, v)| {
            let v = v.strip_prefix('$').and_then(|name| vars.get(name)).cloned().unwrap_or_else(|| v.clone());
            (k.clone(), v)
        })
        .collect()
}
