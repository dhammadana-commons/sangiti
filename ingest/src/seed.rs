//! Turn a language file, a curriculum and its committed ingestion outputs into an
//! idempotent SQL script for Saṅgīti's database (db/migrations). Re-running it updates
//! content in place; review state (item status, reviews) is never touched.

use crate::curriculum::Curriculum;
use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::Value;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

#[derive(Deserialize)]
pub struct LanguageFile {
    pub id: String,
    pub name: String,
    pub native_name: Option<String>,
    pub icon: Option<String>,
    #[serde(default)]
    pub sort: i32,
    #[serde(default)]
    pub input: toml::Table,
    #[serde(default)]
    pub text: Vec<TextEntry>,
    /// Writing-system lessons, interleaved into every curriculum's path.
    #[serde(default)]
    pub script: Vec<ScriptGroup>,
}

/// One script lesson: a group of letters (or sound rules for romanised languages) taught
/// before grammar lesson `before_lesson`.
#[derive(Deserialize, Clone)]
pub struct ScriptGroup {
    pub title: String,
    pub before_lesson: u32,
    /// Teaching text (Markdown, original wording).
    #[serde(default)]
    pub explain: String,
    /// Drill directions: "glyph->roman", "roman->glyph" (scripts) or "sound->glyph"
    /// (romanised languages: pick the letter that a description fits).
    #[serde(default = "default_drill")]
    pub drill: Vec<String>,
    pub letters: Vec<Letter>,
}

fn default_drill() -> Vec<String> {
    vec!["glyph->roman".into(), "roman->glyph".into()]
}

#[derive(Deserialize, serde::Serialize, Clone)]
pub struct Letter {
    pub glyph: String,
    pub roman: String,
    /// How it sounds, in plain English.
    pub sound: String,
    /// What it means, for scripts whose signs carry meaning (Chinese radicals and
    /// characters). Drilled with "glyph->meaning" and "meaning->glyph".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meaning: Option<String>,
}

pub struct ScriptLesson {
    pub number: u32,
    pub topic: String,
    pub sort: f64,
    pub intro: Value,
    pub items: Vec<Value>,
}

/// Script lessons for a curriculum: numbered from 101 so they never clash with grammar
/// lessons; `sort` places each just before its grammar lesson.
pub fn script_lessons(lang: &LanguageFile, c: &Curriculum) -> Vec<ScriptLesson> {
    let mut out = Vec::new();
    let mut before_count: std::collections::HashMap<u32, u32> = Default::default();
    for (k, g) in lang.script.iter().enumerate() {
        let n = before_count.entry(g.before_lesson).or_default();
        *n += 1;
        let number = 101 + k as u32;
        let sort = g.before_lesson as f64 - 1.0 + 0.1 * *n as f64;
        let intro = serde_json::json!({ "number": number, "topic": g.title, "explain": g.explain, "letters": g.letters, "tables": [], "words": [] });
        let mut items = Vec::new();
        for (i, l) in g.letters.iter().enumerate() {
            // Distractors: the next letters in the group that aren't equivalent answers.
            let same = |o: &Letter| o.roman == l.roman || o.glyph == l.glyph || o.sound == l.sound || (o.meaning.is_some() && o.meaning == l.meaning);
            let meaning = |o: &Letter| o.meaning.clone().unwrap_or_default();
            let others: Vec<&Letter> = (1..g.letters.len()).map(|d| &g.letters[(i + d) % g.letters.len()]).filter(|o| !same(o)).take(3).collect();
            for dir in &g.drill {
                // Every letter in the group with the same prompt is a right answer (σ and ς are both "s").
                let accepted: Vec<String> = match dir.as_str() {
                    "glyph->roman" => g.letters.iter().filter(|o| o.glyph == l.glyph).map(|o| o.roman.clone()).collect(),
                    "roman->glyph" => g.letters.iter().filter(|o| o.roman == l.roman).map(|o| o.glyph.clone()).collect(),
                    "glyph->meaning" => g.letters.iter().filter(|o| o.glyph == l.glyph).map(meaning).collect(),
                    "meaning->glyph" => g.letters.iter().filter(|o| o.meaning == l.meaning).map(|o| o.glyph.clone()).collect(),
                    _ => g.letters.iter().filter(|o| o.sound == l.sound).map(|o| o.glyph.clone()).collect(),
                };
                let (prompt, answer, tiles): (String, String, Vec<String>) = match dir.as_str() {
                    "glyph->roman" => (l.glyph.clone(), l.roman.clone(), std::iter::once(&l.roman).chain(others.iter().map(|o| &o.roman)).cloned().collect()),
                    "roman->glyph" => (l.roman.clone(), l.glyph.clone(), std::iter::once(&l.glyph).chain(others.iter().map(|o| &o.glyph)).cloned().collect()),
                    "glyph->meaning" if l.meaning.is_some() => (l.glyph.clone(), meaning(l), std::iter::once(l).chain(others.iter().copied()).map(meaning).collect()),
                    "meaning->glyph" if l.meaning.is_some() => (meaning(l), l.glyph.clone(), std::iter::once(&l.glyph).chain(others.iter().map(|o| &o.glyph)).cloned().collect()),
                    "sound->glyph" => (l.sound.clone(), l.glyph.clone(), std::iter::once(&l.glyph).chain(others.iter().map(|o| &o.glyph)).cloned().collect()),
                    _ => continue,
                };
                let mut tiles = tiles;
                tiles.sort();
                tiles.dedup();
                items.push(serde_json::json!({
                    "id": format!("{}-s{}-{}-{}", c.id, k + 1, dir.replace("->", "2"), i + 1),
                    "lesson": number,
                    "direction": dir,
                    "template": "script",
                    "prompt": prompt,
                    "answer": answer,
                    "accepted_answers": accepted,
                    "tiles": tiles,
                    "slots": [],
                    "verification": { "status": "pass", "checks": [], "note": l.sound },
                    "sources": [format!("language-pack:{}", lang.id)],
                }));
            }
        }
        out.push(ScriptLesson { number, topic: g.title.clone(), sort, intro, items });
    }
    out
}

#[derive(Deserialize)]
pub struct TextEntry {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub icon: Option<String>,
    pub source: Option<String>,
    pub url: Option<String>,
}

impl LanguageFile {
    pub fn load(path: &Path) -> Result<Self> {
        let s = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        toml::from_str(&s).with_context(|| format!("parsing {}", path.display()))
    }
}

/// SQL string literal.
fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn qo(s: &Option<String>) -> String {
    s.as_deref().map(q).unwrap_or_else(|| "null".into())
}

fn qj(v: &Value) -> String {
    format!("{}::jsonb", q(&v.to_string()))
}

/// Check a course against docs/course-spec.md. Errors stop `seed-sql`; warnings don't.
pub fn check_course(lang: &LanguageFile, c: &Curriculum, items_dir: &Path) -> (Vec<String>, Vec<String>) {
    let mut err = Vec::new();
    let mut warn = Vec::new();
    if !lang.icon.as_deref().map(|i| i.contains("<svg")).unwrap_or(false) {
        err.push(format!("{}: language icon must be an SVG", lang.id));
    }
    if !lang.input.contains_key("keyboard") {
        err.push(format!("{}: no [input.keyboard]", lang.id));
    }
    if !lang.script.iter().any(|g| g.before_lesson <= 1) {
        err.push(format!("{}: no [[script]] lesson before lesson 1", lang.id));
    }
    match lang.text.iter().find(|t| t.id == c.target_text) {
        None => err.push(format!("{}: target text {} has no [[text]] entry in the language pack", c.id, c.target_text)),
        Some(t) if t.source.is_none() || t.url.is_none() => err.push(format!("{}: text {} needs source and url", c.id, t.id)),
        _ => {}
    }
    if c.order_source.title.trim().is_empty() || c.order_source.licence.trim().is_empty() {
        err.push(format!("{}: [order_source] needs title and licence", c.id));
    }
    if c.bridge.is_some() {
        // A bridge teaches no lessons: it needs its reading units and nothing else.
        let stages = fs::read_to_string(items_dir.join("readings.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|r| r["stages"].as_array().map(|a| a.len())).unwrap_or(0);
        if stages == 0 {
            err.push(format!("{}: bridge has no reading units in {}/readings.json (rebuild)", c.id, items_dir.display()));
        }
        check_units(c, items_dir, &mut err);
        return (err, warn);
    }
    for l in &c.lesson {
        if l.explain.as_deref().map(str::trim).unwrap_or("").is_empty() {
            err.push(format!("{} lesson {}: no explain text", c.id, l.number));
        }
        if l.table.is_empty() {
            err.push(format!("{} lesson {}: no [[lesson.table]]", c.id, l.number));
        }
        let words: usize = l.vocab.iter().map(|v| v.count).sum();
        if !(6..=14).contains(&words) {
            warn.push(format!("{} lesson {}: {words} new words (spec: about 10)", c.id, l.number));
        }
    }
    let intros: Vec<Value> = fs::read_to_string(items_dir.join("lessons.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if intros.is_empty() {
        err.push(format!("{}: no lessons.json in {} (rebuild)", c.id, items_dir.display()));
    }
    for v in &intros {
        if v.get("tables").and_then(Value::as_array).map(|a| a.is_empty()).unwrap_or(true) {
            err.push(format!("{} lesson {}: tables came out empty (check class/example)", c.id, v["number"]));
        }
    }
    let mut counts: std::collections::BTreeMap<(u64, bool), usize> = Default::default();
    // Cumulative vocabulary: per lesson, (sentence items, items mixing a new and an earlier word).
    let mut mixing: std::collections::BTreeMap<u64, (usize, usize)> = Default::default();
    for line in fs::read_to_string(items_dir.join("items.jsonl")).unwrap_or_default().lines() {
        if let Ok(v) = serde_json::from_str::<Value>(line) {
            let to_en = v["direction"].as_str().map(|d| d.ends_with("->en")).unwrap_or(false);
            *counts.entry((v["lesson"].as_u64().unwrap_or(0), to_en)).or_default() += 1;
            let t = v["template"].as_str().unwrap_or("");
            if !t.starts_with("grammar:") && !t.starts_with("passage:") {
                let slots = v["slots"].as_array().cloned().unwrap_or_default();
                // Literals and articles are fixed words, not vocabulary.
                // Items without a `fixed` flag predate it: there, empty features marked a fixed word.
                let word = |s: &Value| match s["fixed"].as_bool() {
                    Some(fixed) => !fixed,
                    None => !s["features"].as_object().map(|f| f.is_empty()).unwrap_or(true),
                };
                let has_new = slots.iter().any(|s| word(s) && s["new_in_lesson"].as_bool().unwrap_or(false));
                let has_old = slots.iter().any(|s| word(s) && !s["new_in_lesson"].as_bool().unwrap_or(false));
                let e = mixing.entry(v["lesson"].as_u64().unwrap_or(0)).or_default();
                e.0 += 1;
                e.1 += (has_new && has_old) as usize;
            }
            // Every word form shown to a learner must occur in the target text.
            let unattested = v["verification"]["checks"].as_array().into_iter().flatten().any(|k| k["name"] == "form attested" && k["ok"] == false);
            if unattested {
                err.push(format!("{} item {}: uses a form the target text never has ({})", c.id, v["id"].as_str().unwrap_or("?"), v["answer"].as_str().unwrap_or("")));
            }
        }
    }
    // From the second lesson on, sentences mix new and earlier words (course-spec §3).
    let first = c.lesson.iter().map(|l| l.number as u64).min().unwrap_or(0);
    for (lesson, (n, mixed)) in &mixing {
        if *lesson > first && *mixed < (*n).min(8) {
            err.push(format!("{} lesson {lesson}: only {mixed} of {n} sentences mix new and earlier words (need at least {})", c.id, (*n).min(8)));
        }
    }
    for l in &c.lesson {
        for to_en in [false, true] {
            let n = counts.get(&(l.number as u64, to_en)).copied().unwrap_or(0);
            if n < 20 {
                warn.push(format!("{} lesson {}: {n} exercises {} (spec: about 30)", c.id, l.number, if to_en { "into English" } else { "from English" }));
            }
        }
    }
    check_units(c, items_dir, &mut err);
    (err, warn)
}

/// Phase two (course-spec §4): units continue to the coverage target, and every unit with
/// passages has exercises on them, all attested.
fn check_units(c: &Curriculum, items_dir: &Path, err: &mut Vec<String>) {
    let Some(spec) = &c.reading else { return };
    let Some(r) = fs::read_to_string(items_dir.join("readings.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return };
    let stages = r["stages"].as_array().cloned().unwrap_or_default();
    let last = r["coverage"].as_array().and_then(|a| a.iter().rfind(|c| c["phase"] == 2).cloned());
    if let Some(cv) = last {
        let share = cv["token_share"].as_f64().unwrap_or(0.0);
        if share + 1e-9 < spec.target_coverage && stages.len() < spec.max_units {
            err.push(format!("{}: phase two stops at {:.1}% coverage after {} units, below target {:.0}% with units to spare (rebuild)", c.id, share * 100.0, stages.len(), spec.target_coverage * 100.0));
        }
    }
    if !spec.exercises {
        return;
    }
    let items = fs::read_to_string(items_dir.join("items.jsonl")).unwrap_or_default();
    let mut per_unit: std::collections::BTreeMap<u64, usize> = Default::default();
    for v in items.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        if v["template"].as_str().unwrap_or("").starts_with("passage:") {
            *per_unit.entry(v["lesson"].as_u64().unwrap_or(0)).or_default() += 1;
        }
    }
    let extracts = r["extracts"].as_array().cloned().unwrap_or_default();
    for st in &stages {
        let n = st["number"].as_u64().unwrap_or(0);
        let has_passages = extracts.iter().any(|e| e["phase"] == 2 && e["unit"].as_u64() == Some(n));
        if has_passages && per_unit.get(&(crate::reading::UNIT_LESSON_BASE as u64 + n)).copied().unwrap_or(0) == 0 {
            err.push(format!("{} unit {n}: has passages but no passage exercises (rebuild)", c.id));
        }
    }
}

pub fn seed_sql(lang: &LanguageFile, c: &Curriculum, items_dir: &Path) -> Result<String> {
    let (errors, warnings) = check_course(lang, c, items_dir);
    for w in &warnings {
        eprintln!("warning: {w}");
    }
    if !errors.is_empty() {
        anyhow::bail!("course does not meet docs/course-spec.md:\n  {}", errors.join("\n  "));
    }
    // A bridge's only items are its passage exercises; built before those existed, it
    // carries the prior course's licence.
    let jsonl_dir = match &c.bridge {
        Some(b) if !items_dir.join("items.jsonl").exists() => b.prior_dir.as_path(),
        _ => items_dir,
    };
    let jsonl = fs::read_to_string(jsonl_dir.join("items.jsonl"))?;
    // A curriculum's licence follows its items' (which follow their sources).
    let licence = jsonl
        .lines()
        .find_map(|l| serde_json::from_str::<Value>(l).ok()?.get("licence")?.as_str().map(str::to_string))
        .context("items.jsonl has no items with a licence")?;
    let licence = licence.as_str();
    let mut s = String::new();
    writeln!(s, "-- Generated by sangiti-ingest seed-sql. Safe to re-run: upserts content, keeps review state.")?;
    writeln!(s, "begin;")?;
    let mut input = serde_json::to_value(&lang.input)?;
    // A generated romanisation table (romanise.json, e.g. Tibetan syllable -> Wylie) joins the
    // pack's own `input.romanise`; in the database, tables from several courses accumulate.
    let generated: Option<serde_json::Map<String, Value>> = fs::read_to_string(items_dir.join("romanise.json")).ok().and_then(|t| serde_json::from_str(&t).ok());
    if let (Some(g), Some(obj)) = (&generated, input.as_object_mut()) {
        let r = obj.entry("romanise").or_insert_with(|| Value::Object(Default::default()));
        if let Some(r) = r.as_object_mut() {
            for (k, v) in g {
                r.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
    }
    let input_update = if generated.is_some() {
        "excluded.input || jsonb_build_object('romanise', coalesce(public.languages.input->'romanise', '{}'::jsonb) || coalesce(excluded.input->'romanise', '{}'::jsonb))"
    } else {
        "excluded.input"
    };
    writeln!(
        s,
        "insert into public.languages (id, name, native_name, icon, sort, input) values ({}, {}, {}, {}, {}, {})\n  on conflict (id) do update set name = excluded.name, native_name = excluded.native_name, icon = excluded.icon, sort = excluded.sort, input = {input_update};",
        q(&lang.id), q(&lang.name), qo(&lang.native_name), qo(&lang.icon), lang.sort, qj(&input)
    )?;
    for t in &lang.text {
        writeln!(
            s,
            "insert into public.texts (id, language_id, title, subtitle, icon, source, url) values ({}, {}, {}, {}, {}, {}, {})\n  on conflict (id) do update set title = excluded.title, subtitle = excluded.subtitle, icon = excluded.icon, source = excluded.source, url = excluded.url;",
            q(&t.id), q(&lang.id), q(&t.title), qo(&t.subtitle), qo(&t.icon), qo(&t.source), qo(&t.url)
        )?;
    }
    let order = serde_json::to_value(&c.order_source)?;
    writeln!(
        s,
        "insert into public.curricula (id, language_id, text_id, title, credit, licence, order_source) values ({}, {}, {}, {}, {}, {}, {})\n  on conflict (id) do update set title = excluded.title, credit = excluded.credit, licence = excluded.licence, order_source = excluded.order_source, updated_at = now();",
        q(&c.id), q(&c.language), q(&c.target_text), q(&c.title), q(&c.sequence_credit), q(licence), qj(&order)
    )?;
    // Phase-two units are lessons of kind 'reading' (numbered from UNIT_LESSON_BASE), so
    // their passage exercises are items like any other: reviewed in the studio, drilled
    // and reviewed in the app.
    reading_lessons_sql(&mut s, c, items_dir)?;
    if c.bridge.is_some() {
        let mut ids = Vec::new();
        if jsonl_dir == items_dir {
            items_sql(&mut s, c, &jsonl, &mut ids)?;
        }
        stale_items_sql(&mut s, c, &ids)?;
        reading_sql(&mut s, c, items_dir)?;
        writeln!(s, "commit;")?;
        return Ok(s);
    }
    // Teaching sections (lessons.json from the build), keyed by lesson number.
    let intros: Vec<Value> = fs::read_to_string(items_dir.join("lessons.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    for l in &c.lesson {
        let intro = intros.iter().find(|v| v.get("number").and_then(Value::as_u64) == Some(l.number as u64)).cloned().unwrap_or(Value::Object(Default::default()));
        // A changed explanation goes back to review; an unchanged one keeps its status.
        writeln!(
            s,
            "insert into public.lessons (curriculum_id, number, topic, kind, sort, intro) values ({}, {}, {}, 'grammar', {}, {})\n  on conflict (curriculum_id, number) do update set topic = excluded.topic, kind = excluded.kind, sort = excluded.sort,\n  intro = case when lessons.intro_status = 'corrected' then excluded.intro || jsonb_build_object('explain', lessons.intro->'explain') else excluded.intro end,\n  intro_status = case when lessons.intro_status = 'corrected' then 'corrected' when lessons.intro->'explain' is distinct from excluded.intro->'explain' then 'proposed' else lessons.intro_status end;",
            q(&c.id), l.number, q(&l.topic), l.number, qj(&intro)
        )?;
    }
    for sl in script_lessons(lang, c) {
        writeln!(
            s,
            "insert into public.lessons (curriculum_id, number, topic, kind, sort, intro) values ({}, {}, {}, 'script', {}, {})\n  on conflict (curriculum_id, number) do update set topic = excluded.topic, kind = excluded.kind, sort = excluded.sort, intro = excluded.intro;",
            q(&c.id), sl.number, q(&sl.topic), sl.sort, qj(&sl.intro)
        )?;
    }

    let mut vocab = csv::Reader::from_path(items_dir.join("vocabulary.csv"))?;
    let headers = vocab.headers()?.clone();
    let col = |name: &str| headers.iter().position(|h| h.trim_start_matches('\u{feff}') == name).with_context(|| format!("vocabulary.csv: no {name} column"));
    let (cl, cp, ch, ci, cg, cf) = (col("lesson")?, col("pos")?, col("headword")?, col("lemma id")?, col("gloss")?, col("frequency in target text")?);
    for r in vocab.records() {
        let r = r?;
        writeln!(
            s,
            "insert into public.vocabulary values ({}, {}, {}, {}, {}, {}, {})\n  on conflict (curriculum_id, lemma_id) do update set lesson = excluded.lesson, headword = excluded.headword, pos = excluded.pos, gloss = excluded.gloss, frequency = excluded.frequency;",
            q(&c.id), &r[cl], q(&r[ci]), q(&r[ch]), q(&r[cp]), q(&r[cg]), &r[cf]
        )?;
    }

    let mut ids = Vec::new();
    items_sql(&mut s, c, &jsonl, &mut ids)?;
    for sl in script_lessons(lang, c) {
        for v in &sl.items {
            let get = |k: &str| v.get(k).cloned().unwrap_or(Value::Null);
            let text = |k: &str| get(k).as_str().unwrap_or_default().to_string();
            ids.push(q(&text("id")));
            writeln!(
                s,
                "insert into public.items (id, curriculum_id, lesson, direction, template, prompt, answer, accepted_answers, tiles, slots, verification, sources, licence)\n  values ({}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {})\n  on conflict (id) do update set prompt = excluded.prompt, answer = excluded.answer, accepted_answers = excluded.accepted_answers, tiles = excluded.tiles, verification = excluded.verification\n    where items.status not in ('corrected', 'rejected');",
                q(&text("id")), q(&c.id), get("lesson"), q(&text("direction")), q(&text("template")), q(&text("prompt")), q(&text("answer")),
                qj(&get("accepted_answers")), qj(&get("tiles")), qj(&get("slots")), qj(&get("verification")), qj(&get("sources")), q(licence)
            )?;
        }
    }
    stale_items_sql(&mut s, c, &ids)?;
    reading_sql(&mut s, c, items_dir)?;
    writeln!(s, "commit;")?;
    Ok(s)
}

/// Upsert the items of an items.jsonl, collecting their quoted ids.
fn items_sql(s: &mut String, c: &Curriculum, jsonl: &str, ids: &mut Vec<String>) -> Result<()> {
    for line in jsonl.lines().filter(|l| !l.trim().is_empty()) {
        let v: Value = serde_json::from_str(line)?;
        let get = |k: &str| v.get(k).cloned().unwrap_or(Value::Null);
        let text = |k: &str| get(k).as_str().unwrap_or_default().to_string();
        ids.push(q(&text("id")));
        writeln!(
            s,
            "insert into public.items (id, curriculum_id, lesson, direction, template, prompt, answer, accepted_answers, tiles, slots, verification, sources, licence)\n  values ({}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {})\n  on conflict (id) do update set prompt = excluded.prompt, answer = excluded.answer, accepted_answers = excluded.accepted_answers, tiles = excluded.tiles, slots = excluded.slots, verification = excluded.verification, sources = excluded.sources, licence = excluded.licence,\n    status = case when (items.prompt, items.answer, items.accepted_answers) is distinct from (excluded.prompt, excluded.answer, excluded.accepted_answers) then 'proposed' else items.status end\n    where items.status not in ('corrected', 'rejected');",
            q(&text("id")), q(&c.id), get("lesson"), q(&text("direction")), q(&text("template")), q(&text("prompt")), q(&text("answer")),
            qj(&get("accepted_answers")), qj(&get("tiles")), qj(&get("slots")), qj(&get("verification")), qj(&get("sources")), q(&text("licence"))
        )?;
    }
    Ok(())
}

/// Items the engine no longer proposes go, unless a scholar has already acted on them.
fn stale_items_sql(s: &mut String, c: &Curriculum, ids: &[String]) -> Result<()> {
    writeln!(
        s,
        "delete from public.items where curriculum_id = {} and status = 'proposed' and not exists (select 1 from public.reviews r where r.item_id = items.id) and id not in ({});",
        q(&c.id),
        if ids.is_empty() { "''".to_string() } else { ids.join(", ") }
    )?;
    Ok(())
}

/// One lesson of kind 'reading' per phase-two unit (db/migrations/0009_reading_units.sql),
/// numbered UNIT_LESSON_BASE + unit, to hold the unit's passage exercises. The unit's
/// teaching text and words stay in reading_stages.
fn reading_lessons_sql(s: &mut String, c: &Curriculum, items_dir: &Path) -> Result<()> {
    let Ok(text) = fs::read_to_string(items_dir.join("readings.json")) else { return Ok(()) };
    let r: Value = serde_json::from_str(&text).context("readings.json")?;
    let base = crate::reading::UNIT_LESSON_BASE;
    let stages = r["stages"].as_array().cloned().unwrap_or_default();
    if !stages.is_empty() {
        // Migration 0009, idempotent, so a seed loads into a database that predates it.
        s.push_str(include_str!("../../db/migrations/0009_reading_units.sql").lines().filter(|l| !l.starts_with("--") && !l.trim().is_empty()).collect::<Vec<_>>().join("\n").as_str());
        s.push('\n');
    }
    for st in &stages {
        let n = st["number"].as_u64().unwrap_or(0) as u32;
        writeln!(
            s,
            "insert into public.lessons (curriculum_id, number, topic, kind, sort, intro) values ({}, {}, {}, 'reading', {}, '{{}}')\n  on conflict (curriculum_id, number) do update set topic = excluded.topic, kind = excluded.kind, sort = excluded.sort;",
            q(&c.id), base + n, q(st["title"].as_str().unwrap_or("")), base + n
        )?;
    }
    writeln!(s, "delete from public.lessons where curriculum_id = {} and kind = 'reading' and number > {};", q(&c.id), base + stages.len() as u32)?;
    Ok(())
}

/// Reading phase (db/migrations/0005_readings.sql): stages, extracts and coverage from
/// `readings.json`. Extracts a scholar rejected or corrected are kept as they are.
fn reading_sql(s: &mut String, c: &Curriculum, items_dir: &Path) -> Result<()> {
    let Ok(text) = fs::read_to_string(items_dir.join("readings.json")) else { return Ok(()) };
    let r: Value = serde_json::from_str(&text).context("readings.json")?;
    if let Some(o) = c.reading.as_ref().and_then(|x| x.order_source.as_ref()).filter(|_| c.bridge.is_none()) {
        writeln!(s, "update public.curricula set reading_order_source = {} where id = {};", qj(&serde_json::to_value(o)?), q(&c.id))?;
    }
    for st in r["stages"].as_array().into_iter().flatten() {
        writeln!(
            s,
            "insert into public.reading_stages (curriculum_id, number, title, explain, follows, words) values ({}, {}, {}, {}, {}, {})\n  on conflict (curriculum_id, number) do update set title = excluded.title, follows = excluded.follows, words = excluded.words,\n  explain = case when reading_stages.intro_status = 'corrected' then reading_stages.explain else excluded.explain end,\n  intro_status = case when reading_stages.intro_status = 'corrected' then 'corrected' when reading_stages.explain is distinct from excluded.explain then 'proposed' else reading_stages.intro_status end;",
            q(&c.id), st["number"], q(st["title"].as_str().unwrap_or("")), q(st["explain"].as_str().unwrap_or("")), qo(&st["follows"].as_str().map(str::to_string)), qj(&st["words"])
        )?;
    }
    writeln!(s, "delete from public.reading_stages where curriculum_id = {} and number > {};", q(&c.id), r["stages"].as_array().map(|a| a.len()).unwrap_or(0))?;
    let mut ids = Vec::new();
    for e in r["extracts"].as_array().into_iter().flatten() {
        let id = e["id"].as_str().unwrap_or_default();
        ids.push(q(id));
        writeln!(
            s,
            "insert into public.readings (id, curriculum_id, phase, unit, position, segments, citation, url, pieces, tokens, known, glossed, occurrences)\n  values ({}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {})\n  on conflict (id) do update set phase = excluded.phase, unit = excluded.unit, position = excluded.position, segments = excluded.segments, citation = excluded.citation, url = excluded.url, pieces = excluded.pieces, tokens = excluded.tokens, known = excluded.known, glossed = excluded.glossed, occurrences = excluded.occurrences\n    where readings.status not in ('corrected', 'rejected');",
            q(id), q(&c.id), e["phase"], e["unit"], e["position"], qj(&e["segments"]), q(e["citation"].as_str().unwrap_or("")), q(e["url"].as_str().unwrap_or("")),
            qj(&e["pieces"]), e["tokens"], e["known"], e["glossed"], e["occurrences"]
        )?;
    }
    writeln!(
        s,
        "delete from public.readings where curriculum_id = {} and status = 'proposed' and id not in ({});",
        q(&c.id),
        if ids.is_empty() { "''".to_string() } else { ids.join(", ") }
    )?;
    writeln!(s, "delete from public.coverage where curriculum_id = {};", q(&c.id))?;
    for cv in r["coverage"].as_array().into_iter().flatten() {
        writeln!(
            s,
            "insert into public.coverage values ({}, {}, {}, {}, {}, {}, {});",
            q(&c.id), cv["phase"], cv["unit"], cv["lemmas_known"], cv["token_share"], cv["readable_segments"], cv["segments"]
        )?;
    }
    Ok(())
}
