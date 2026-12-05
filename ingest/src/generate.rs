//! Fill each lesson's sentence templates from its vocabulary, verify every form, and
//! build exercise items in both directions.

use crate::curriculum::{bind, Curriculum, Lesson, Template, PERSON_VALUES, VARIABLE_VALUES};
use crate::english::{capitalise, plural_noun, render_verb, subject_pronouns};
use crate::freq::{CorpusStats, ROLE_FEATURE};
use crate::model::{Features, Pos};
use crate::morph::{features_match, Morphology};
use crate::vocab::{meta_matches, LessonVocab};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Serialize)]
pub struct FilledSlot {
    pub slot: String,
    pub lemma_id: String,
    pub headword: String,
    pub features: Features,
    /// Canonical form (the variant most frequent in the target text).
    pub form: String,
    /// Every form the grader accepts for this slot.
    pub accepted_forms: Vec<String>,
    pub english: String,
    pub new_in_lesson: bool,
    /// A fixed word (literal or article), not vocabulary: doesn't count as an earlier word.
    #[serde(default)]
    pub fixed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EnKind {
    /// Noun with an article ("the man").
    Noun,
    /// Noun without one (vocative: "monks, …").
    Bare,
    /// Adjective placed before its noun.
    Attach,
    /// Demonstrative placed before its noun, in place of the article.
    Det,
    Plain,
}

struct EnSlot {
    text: String,
    alts: Vec<String>,
    plural: bool,
    kind: EnKind,
    agree: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Verification {
    pub status: String, // pass | flag | reject
    pub checks: Vec<Check>,
    /// Where a real sentence comes from ("MN 91", "mn10:3.1"). Set on exercises built on
    /// quotations of the text; absent on practice sentences made from templates. The app
    /// labels each exercise by it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub citation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub id: String,
    pub curriculum: String,
    pub lesson: u32,
    pub direction: String, // en->pli | pli->en
    pub template: String,
    pub prompt: String,
    pub answer: String,
    /// en->pli: grading is by the set of slot forms (any order); pli->en: these strings.
    pub accepted_answers: Vec<String>,
    /// Word tiles for tap-to-build answers: the answer's words plus distractors, sorted.
    pub tiles: Vec<String>,
    pub slots: Vec<FilledSlot>,
    pub verification: Verification,
    pub sources: Vec<String>,
    pub licence: String,
}

struct Sentence {
    template: Template,
    from_current_lesson: bool,
    slots: Vec<FilledSlot>,
    target: String,
    /// The target sentence's words in order (tiles are built from these, not by splitting
    /// `target` on spaces, so scripts without word spacing work).
    words: Vec<String>,
    english: String,
    english_variants: Vec<String>,
    checks: Vec<Check>,
    attested_pairs: bool,
    /// Every form in the sentence occurs in the target text.
    attested_forms: bool,
    score: f64,
    lemmas: Vec<usize>,
}

pub(crate) fn fnv_pub(s: &str) -> u64 {
    fnv(s)
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Template variables with the values each ranges over: a variable bound to `person`
/// takes 1st/2nd/3rd, any other takes sg/pl.
pub(crate) fn variables(t: &Template) -> Vec<(String, &'static [&'static str])> {
    let mut v: Vec<(String, &'static [&'static str])> = t
        .slots
        .iter()
        .flat_map(|s| s.features.iter())
        .filter_map(|(k, v)| v.strip_prefix('$').map(|n| (n.to_string(), if k == "person" { PERSON_VALUES } else { VARIABLE_VALUES })))
        .collect();
    v.sort();
    v.dedup_by(|a, b| a.0 == b.0);
    v
}

pub(crate) fn bindings(vars: &[(String, &'static [&'static str])]) -> Vec<BTreeMap<String, String>> {
    let mut out = vec![BTreeMap::new()];
    for (v, values) in vars {
        out = out
            .into_iter()
            .flat_map(|b| {
                values.iter().map(move |val| {
                    let mut b = b.clone();
                    b.insert(v.clone(), val.to_string());
                    b
                })
            })
            .collect();
    }
    out
}

pub struct Generator<'a> {
    pub curriculum: &'a Curriculum,
    pub morph: &'a dyn Morphology,
    pub stats: &'a CorpusStats,
    pub sources: Vec<String>,
    pub licence: String,
    pub target_lang: String,
    /// How generated sentences are written (word spacing, final punctuation).
    pub orth: &'a dyn crate::text::Orthography,
    pub ending_cache: std::cell::RefCell<HashMap<(String, String), Vec<u64>>>,
    /// How often each lemma has been used in exercises so far, across lessons: earlier
    /// words that have been practised least come back first.
    pub review: std::cell::RefCell<HashMap<usize, u32>>,
    pub form_cache: std::cell::RefCell<HashMap<(usize, String), (Vec<String>, String)>>,
}

impl<'a> Generator<'a> {
    fn find_literal(&self, headword: &str) -> Option<usize> {
        let lemmas = self.morph.lemmas();
        let mut c: Vec<usize> = (0..lemmas.len())
            .filter(|&i| lemmas[i].citation == headword || lemmas[i].headword == headword)
            .collect();
        // Particles first (the usual fixed words), then any part of speech: uninflected
        // languages build their constructions from fixed verbs and pronouns too (無, 是).
        c.sort_by(|&a, &b| (lemmas[b].pos == Pos::Particle).cmp(&(lemmas[a].pos == Pos::Particle)).then(self.stats.lemma_count[b].total_cmp(&self.stats.lemma_count[a])));
        c.first().copied()
    }

    /// The language's article: the most frequent lemma with `Pos::Article`.
    fn find_article(&self) -> Option<usize> {
        let lemmas = self.morph.lemmas();
        (0..lemmas.len()).filter(|&i| lemmas[i].pos == Pos::Article).max_by(|&a, &b| self.stats.lemma_count[a].total_cmp(&self.stats.lemma_count[b]))
    }

    /// Forms of a lemma for a feature bundle and the canonical one, memoised (paradigms of
    /// verbs with their participles are large, and templates ask the same bundles often).
    fn forms_cached(&self, lemma: usize, want: &Features) -> (Vec<String>, String) {
        let key = (lemma, crate::model::features_label(want));
        if let Some(v) = self.form_cache.borrow().get(&key) {
            return v.clone();
        }
        let forms = self.morph.generate(lemma, want);
        let form = if forms.is_empty() { String::new() } else { self.canonical(lemma, want, &forms) };
        self.form_cache.borrow_mut().insert(key, (forms.clone(), form.clone()));
        (forms, form)
    }

    /// Pick the canonical form among alternative endings: the ending most used across the
    /// whole class in the target text, discounted by the form's number of readings in its
    /// own paradigm (sāvakena over sāvakā for instr sg; sāvakā over archaic sāvakāse for nom pl).
    fn canonical(&self, lemma: usize, want: &Features, forms: &[String]) -> String {
        let paradigm = self.morph.paradigm(lemma);
        let readings = |f: &String| paradigm.iter().filter(|(x, _)| x == f).count();
        let class_score = self.class_ending_scores(lemma, want, forms.len());
        // Ending usage across the class, discounted by how many readings the form has
        // (an ending that is also the nom pl gets little credit as the instr sg).
        let key = |k: usize| {
            let usage = class_score[k] as f64 / readings(&forms[k]).max(1) as f64;
            (usage, self.stats.form_count.get(&forms[k]).copied().unwrap_or(0))
        };
        let mut best = 0;
        for i in 1..forms.len() {
            if key(i).0 > key(best).0 || (key(i).0 == key(best).0 && key(i).1 > key(best).1) {
                best = i;
            }
        }
        forms.get(best).cloned().unwrap_or_default()
    }

    /// For each alternative ending (by position), how often it occurs across every lemma of
    /// the same class in the target text. Cached per (class, features).
    fn class_ending_scores(&self, lemma: usize, want: &Features, n: usize) -> Vec<u64> {
        let lemmas = self.morph.lemmas();
        let key = (lemmas[lemma].class.clone(), format!("{}#{n}", crate::model::features_label(want)));
        if let Some(v) = self.ending_cache.borrow().get(&key) {
            return v.clone();
        }
        let mut score = vec![0u64; n];
        for (i, l) in lemmas.iter().enumerate() {
            if l.class != lemmas[lemma].class || self.stats.lemma_count[i] < 1.0 {
                continue;
            }
            let forms = self.morph.generate(i, want);
            if forms.len() != n {
                continue;
            }
            for (k, f) in forms.iter().enumerate() {
                score[k] += self.stats.form_count.get(f).copied().unwrap_or(0) as u64;
            }
        }
        self.ending_cache.borrow_mut().insert(key, score.clone());
        score
    }

    /// Independent re-analysis of each generated form: the form must parse back to the
    /// intended lemma and features. Also reports other readings and corpus attestation.
    fn verify_slot(&self, lemma: usize, want: &Features, form: &str, checks: &mut Vec<Check>) -> bool {
        let lemmas = self.morph.lemmas();
        let analyses = self.morph.analyse(form);
        let intended = analyses.iter().any(|a| {
            a.lemma == lemma && a.features.as_ref().map(|f| features_match(f, want, &lemmas[lemma].inherent)).unwrap_or(false)
        });
        checks.push(Check {
            name: "parses".into(),
            ok: intended,
            detail: format!("{form} -> {} {}", lemmas[lemma].headword, crate::model::features_label(want)),
        });
        let others: Vec<String> = analyses
            .iter()
            .filter(|a| !(a.lemma == lemma && a.features.as_ref().map(|f| features_match(f, want, &lemmas[lemma].inherent)).unwrap_or(false)))
            .map(|a| {
                let f = a.features.as_ref().map(|f| {
                    f.iter().filter(|(k, _)| !lemmas[a.lemma].inherent.contains_key(*k)).map(|(_, v)| v.as_str()).collect::<Vec<_>>().join(" ")
                });
                format!("{} {}", lemmas[a.lemma].headword, f.unwrap_or_default()).trim().to_string()
            })
            .collect();
        if !others.is_empty() {
            checks.push(Check { name: "other readings".into(), ok: true, detail: format!("{form}: also {}", others.join("; ")) });
        }
        // Readings from other lemmas with a different first gloss change the translation.
        let gloss = lemmas[lemma].glosses.first();
        let mut lexical: Vec<String> = analyses
            .iter()
            .filter(|a| a.lemma != lemma && lemmas[a.lemma].glosses.first() != gloss && !lemmas[a.lemma].meta.contains_key("not_a_word"))
            .map(|a| format!("{} ({})", lemmas[a.lemma].headword, lemmas[a.lemma].glosses.first().cloned().unwrap_or_default()))
            .collect();
        lexical.sort();
        lexical.dedup();
        if !lexical.is_empty() {
            checks.push(Check { name: "lexical ambiguity".into(), ok: true, detail: format!("{form} can also be {}", lexical.join(", ")) });
        }
        let n = self.stats.form_count.get(form).copied().unwrap_or(0);
        checks.push(Check { name: "form attested".into(), ok: n > 0, detail: format!("{form}: {n}× in target text") });
        // An inflected form spelt like an unrelated indeclinable (Pāli optative "ve" and the
        // particle ve "indeed"), or like a form of an unrelated word of the other part of
        // speech (noun vs verb), may be attested only as that other word, as far as the
        // counts can tell: a learner would read it as that word. Reject it.
        let root = lemmas[lemma].meta.get("root");
        let clash: Vec<String> = analyses
            .iter()
            .filter(|a| {
                let (mine, theirs) = (lemmas[lemma].pos, lemmas[a.lemma].pos);
                a.lemma != lemma
                    && ((mine != Pos::Particle && theirs == Pos::Particle)
                        // A verb form spelt like a noun form of another word, or the
                        // reverse (pamāde: locative of pamāda, not an optative).
                        || (mine == Pos::Verb && theirs == Pos::Noun)
                        || (mine == Pos::Noun && theirs == Pos::Verb))
            })
            .filter(|a| lemmas[a.lemma].citation != lemmas[lemma].citation && !lemmas[a.lemma].meta.contains_key("not_a_word"))
            // A particle built on the same root is the same word frozen (atthi "there is").
            .filter(|a| lemmas[a.lemma].pos != Pos::Particle || root.is_none() || lemmas[a.lemma].meta.get("root") != root)
            .map(|a| lemmas[a.lemma].headword.clone())
            .collect();
        if !clash.is_empty() {
            checks.push(Check { name: "homograph".into(), ok: false, detail: format!("{form} is also a form of {}", clash.join(", ")) });
            return false;
        }
        intended
    }

    fn build_sentence(
        &self,
        t: &Template,
        from_current_lesson: bool,
        vars: &BTreeMap<String, String>,
        choice: &[Option<usize>],
        new: &HashSet<usize>,
    ) -> Option<Sentence> {
        let lemmas = self.morph.lemmas();
        let mut slots = Vec::new();
        let mut checks = Vec::new();
        let mut ok = true;
        let mut english: HashMap<String, EnSlot> = HashMap::new();
        let mut accusatives: Vec<(String, Option<String>)> = Vec::new();
        let mut verb_bases: HashMap<String, String> = HashMap::new();
        // `{subj:V}` in the English pattern: the pronoun implied by verb slot V's person
        // and number (Sanskrit and Latin drop subject pronouns).
        let mut subjects: HashMap<String, Vec<&'static str>> = HashMap::new();
        for (slot, &lemma) in t.slots.iter().zip(choice) {
            let lemma = match (&slot.literal, lemma) {
                (Some(lit), _) => {
                    let Some(i) = self.find_literal(&lit.headword) else {
                        checks.push(Check { name: "literal in lexicon".into(), ok: false, detail: lit.headword.clone() });
                        return None;
                    };
                    let mut accepted = vec![lit.headword.clone()];
                    accepted.extend(lit.accept.iter().cloned());
                    let n = self.stats.form_count.get(&lit.headword).copied().unwrap_or(0);
                    checks.push(Check { name: "form attested".into(), ok: n > 0, detail: format!("{}: {n}× in target text", lit.headword) });
                    english.insert(slot.name.clone(), EnSlot { text: lit.english.clone(), alts: vec![lit.english.clone()], plural: false, kind: EnKind::Plain, agree: None });
                    slots.push(FilledSlot {
                        slot: slot.name.clone(),
                        lemma_id: lemmas[i].id.clone(),
                        headword: lemmas[i].headword.clone(),
                        features: Features::new(),
                        form: lit.headword.clone(),
                        accepted_forms: accepted,
                        english: lit.english.clone(),
                        new_in_lesson: false,
                        fixed: true,
                    });
                    continue;
                }
                (None, Some(l)) => l,
                (None, None) if slot.pos == Some(Pos::Article) && slot.agree.is_some() => {
                    // Agreement: case and number from the noun slot, gender from the noun.
                    let head = slot.agree.as_deref().and_then(|a| slots.iter().find(|f: &&FilledSlot| f.slot == a))?;
                    let noun = lemmas.iter().position(|l| l.id == head.lemma_id)?;
                    let art = self.find_article()?;
                    let mut want = head.features.clone();
                    want.retain(|k, _| k == "case" || k == "number");
                    want.insert("gender".into(), lemmas[noun].inherent.get("gender")?.clone());
                    let forms = self.morph.generate(art, &want);
                    if forms.is_empty() {
                        return None;
                    }
                    let form = self.canonical(art, &want, &forms);
                    ok &= self.verify_slot(art, &want, &form, &mut checks);
                    slots.push(FilledSlot {
                        slot: slot.name.clone(),
                        lemma_id: lemmas[art].id.clone(),
                        headword: lemmas[art].headword.clone(),
                        features: want,
                        form,
                        accepted_forms: forms,
                        english: String::new(),
                        new_in_lesson: false,
                        fixed: true,
                    });
                    continue;
                }
                (None, None) => return None,
            };
            let mut want = bind(&slot.features, vars);
            if let Some(a) = slot.agree.as_deref() {
                // Agreement (participles, adjectives): case and number from the noun slot,
                // gender from the noun itself.
                let head = slots.iter().find(|f: &&FilledSlot| f.slot == a)?;
                let noun = lemmas.iter().position(|l| l.id == head.lemma_id)?;
                for k in ["case", "number"] {
                    if let Some(v) = head.features.get(k) {
                        want.insert(k.into(), v.clone());
                    }
                }
                if let Some(g) = lemmas[noun].inherent.get("gender") {
                    want.insert("gender".into(), g.clone());
                }
            }
            let (forms, form) = self.forms_cached(lemma, &want);
            if forms.is_empty() {
                return None;
            }
            ok &= self.verify_slot(lemma, &want, &form, &mut checks);
            let gloss = lemmas[lemma].glosses[0].clone();
            let plural = want.get("number").map(|n| n == "pl").unwrap_or(false);
            let pos = lemmas[lemma].pos;
            let person = want.get("person").map(String::as_str).unwrap_or("3rd");
            let kind = match pos {
                Pos::Noun if slot.bare || want.get(ROLE_FEATURE).map(|c| c == "voc").unwrap_or(false) => EnKind::Bare,
                Pos::Noun => EnKind::Noun,
                Pos::Adjective if slot.agree.is_some() => EnKind::Attach,
                Pos::Pronoun if slot.agree.is_some() => EnKind::Det,
                _ => EnKind::Plain,
            };
            let renderings: Vec<String> = match (pos, plural) {
                (Pos::Noun, false) => vec![gloss.clone()],
                (Pos::Noun, true) => vec![plural_noun(&gloss)],
                (Pos::Pronoun, _) if want.contains_key("person") => {
                    vec![crate::english::personal_pronoun(person, want.get("case").map(String::as_str).unwrap_or("nom"), plural)]
                }
                (Pos::Pronoun, true) if slot.agree.is_some() => vec![match gloss.as_str() {
                    "this" => "these".to_string(),
                    "that" => "those".to_string(),
                    g => g.to_string(),
                }],
                (Pos::Verb, _) => {
                    verb_bases.insert(slot.name.clone(), gloss.clone());
                    match slot.english_form.as_deref() {
                        Some("base") => vec![gloss.clone()],
                        Some("ing") => vec![crate::english::present_participle(&gloss)],
                        _ => render_verb(&gloss, &want),
                    }
                }
                _ => vec![gloss.clone()],
            };
            let rendered = renderings[0].clone();
            let finite_present = pos == Pos::Verb && want.contains_key("person") && !matches!(want.get("tense").map(String::as_str), Some("imp")) && !matches!(want.get("mood").map(String::as_str), Some("imp"));
            if finite_present {
                subjects.insert(slot.name.clone(), subject_pronouns(person, plural));
            }
            english.insert(slot.name.clone(), EnSlot { text: rendered.clone(), alts: renderings, plural, kind, agree: slot.agree.clone() });
            if want.get(ROLE_FEATURE).map(|c| c == "acc").unwrap_or(false) && pos == Pos::Noun {
                accusatives.push((slot.name.clone(), slot.object_of.clone()));
            }
            slots.push(FilledSlot {
                slot: slot.name.clone(),
                lemma_id: lemmas[lemma].id.clone(),
                headword: lemmas[lemma].headword.clone(),
                features: want,
                form,
                accepted_forms: forms,
                english: rendered,
                new_in_lesson: new.contains(&lemma),
                fixed: false,
            });
        }
        // English needs a preposition before some verbs' objects (gacchati + acc: "goes to"),
        // decided by the verb each object belongs to.
        let first_verb = t.slots.iter().find(|s| s.pos == Some(Pos::Verb)).map(|s| s.name.clone());
        let mut prepositions: HashMap<String, &'static str> = HashMap::new();
        for (name, of) in &accusatives {
            let verb = of.clone().or_else(|| first_verb.clone());
            if let Some(p) = verb.and_then(|v| verb_bases.get(&v).cloned()).as_deref().and_then(crate::english::object_preposition) {
                prepositions.insert(name.clone(), p);
                checks.push(Check { name: "english preposition".into(), ok: true, detail: format!("object rendered with \"{p}\"") });
            }
        }
        // Agreeing adjectives go before their noun in English ("the wise man").
        // Demonstratives replace the noun's article ("that man").
        let attach: Vec<(String, String, bool)> = english
            .iter()
            .filter(|(_, e)| matches!(e.kind, EnKind::Attach | EnKind::Det))
            .filter_map(|(_, e)| Some((e.agree.clone()?, e.text.clone(), e.kind == EnKind::Det)))
            .collect();
        for (head, adj, det) in attach {
            if let Some(h) = english.get_mut(&head) {
                h.text = format!("{adj} {}", h.text);
                h.alts = h.alts.iter().map(|a| format!("{adj} {a}")).collect();
                if det && h.kind == EnKind::Noun {
                    h.kind = EnKind::Bare;
                }
            }
        }
        // Target-language sentence in canonical order.
        let words: Vec<String> = t.target_order.iter().map(|n| slots.iter().find(|s| &s.slot == n).unwrap().form.clone()).collect();
        let target = self.orth.sentence(&words);
        // English: nouns take "the"; variants allow "a" (sg) or no article (pl).
        let mut variants: Vec<String> = vec![t.english.clone()];
        let mut canonical = t.english.clone();
        for (name, e) in &english {
            // {be:X} / {was:X}: the copula agreeing with slot X.
            for (ph, sg, pl) in [(format!("{{be:{name}}}"), "is", "are"), (format!("{{was:{name}}}"), "was", "were")] {
                let w = if e.plural { pl } else { sg };
                canonical = canonical.replace(&ph, w);
                variants = variants.into_iter().map(|v| v.replace(&ph, w)).collect();
            }
            let ph = format!("{{{name}}}");
            match e.kind {
                EnKind::Noun => {
                    let prep = prepositions.get(name).map(|p| format!("{p} ")).unwrap_or_default();
                    let text = &e.text;
                    canonical = canonical.replace(&ph, &format!("{prep}the {text}"));
                    let alts: Vec<String> = if !e.plural {
                        vec![format!("{prep}the {text}"), format!("{prep}a {text}")]
                    } else {
                        vec![format!("{prep}the {text}"), format!("{prep}{text}")]
                    };
                    variants = variants.iter().flat_map(|v| alts.iter().map(|a| v.replace(&ph, a))).collect();
                }
                EnKind::Attach | EnKind::Det => {}
                _ => {
                    canonical = canonical.replace(&ph, &e.text);
                    variants = variants.iter().flat_map(|v| e.alts.iter().map(|a| v.replace(&ph, a))).collect();
                }
            }
        }
        for (name, prons) in &subjects {
            let ph = format!("{{subj:{name}}}");
            canonical = canonical.replace(&ph, prons[0]);
            variants = variants.iter().flat_map(|v| prons.iter().map(|p| v.replace(&ph, p))).collect();
        }
        variants.truncate(64);
        let canonical = capitalise(&canonical);
        let mut english_variants: Vec<String> = variants.iter().map(|v| capitalise(v)).collect();
        english_variants.sort();
        english_variants.dedup();
        // Corpus-attested pairings: each noun slot with the verb slot, by role.
        let verb = t.slots.iter().zip(choice).find(|(s, _)| s.pos == Some(Pos::Verb)).and_then(|(_, l)| *l);
        let mut attested = true;
        let mut score = 0.0;
        if let Some(v) = verb {
            for (slot, l) in t.slots.iter().zip(choice) {
                let (Some(Pos::Noun), Some(l)) = (slot.pos, l) else { continue };
                let role = slot.features.get(ROLE_FEATURE).cloned().unwrap_or_default();
                let c = self.stats.cooc.get(&(*l, role.clone(), v)).copied().unwrap_or(0);
                attested &= c > 0;
                score += (1.0 + c as f64).ln();
                checks.push(Check {
                    name: "pairing attested".into(),
                    ok: c > 0,
                    detail: format!("{} ({role}) with {}: {c} segments", lemmas[*l].headword, lemmas[v].headword),
                });
            }
        }
        if !ok {
            return None; // a form that doesn't parse back is rejected outright
        }
        let attested_forms = checks.iter().filter(|c| c.name == "form attested").all(|c| c.ok);
        Some(Sentence {
            template: t.clone(),
            from_current_lesson,
            slots,
            target,
            words,
            english: canonical,
            english_variants,
            checks,
            attested_pairs: attested,
            attested_forms,
            score,
            lemmas: choice.iter().flatten().copied().collect(),
        })
    }

    /// Selectional restrictions: a verb lemma may say what its subject or object must be,
    /// as `select_subject` / `select_object` = "key=value" in its metadata (Pāli: a
    /// transitive verb wants `animacy=animate` subject, from DPD). The roles come from the
    /// template: the nominative (or vocative) noun is the subject of every active verb
    /// slot; with a passive participle (`form` pp or ptp) the instrumental noun is the
    /// doer and the noun it agrees with is the thing done. An accusative noun is the
    /// object of its `object_of` verb (default: the first verb slot).
    fn selection_ok(&self, t: &Template, combo: &[Option<usize>]) -> bool {
        let lemmas = self.morph.lemmas();
        let first_verb = t.slots.iter().position(|s| s.pos == Some(Pos::Verb));
        let noun = |k: usize| -> Option<usize> { (t.slots[k].pos == Some(Pos::Noun)).then(|| combo[k]).flatten() };
        let wants = |v: usize, role: &str, n: usize| -> bool {
            match lemmas[v].meta.get(&format!("select_{role}")).and_then(|r| r.split_once('=')) {
                Some((k, want)) => lemmas[n].meta.get(k).map(String::as_str) == Some(want),
                None => true,
            }
        };
        for (vi, vs) in t.slots.iter().enumerate() {
            let Some(v) = combo[vi].filter(|_| vs.pos == Some(Pos::Verb)) else { continue };
            let passive = matches!(vs.features.get("form").map(String::as_str), Some("pp" | "ptp"));
            for (k, s) in t.slots.iter().enumerate() {
                let Some(n) = noun(k) else { continue };
                let case = s.features.get("case").map(String::as_str);
                let role = if passive {
                    if case == Some("instr") { "subject" } else if vs.agree.as_deref() == Some(s.name.as_str()) { "object" } else { continue }
                } else if matches!(case, Some("nom" | "voc")) {
                    "subject"
                } else if case == Some("acc") && s.object_of.as_deref().map(|o| o == vs.name).unwrap_or(Some(vi) == first_verb) {
                    "object"
                } else {
                    continue;
                };
                if !wants(v, role, n) {
                    return false;
                }
            }
        }
        true
    }

    fn candidates(&self, lesson: &Lesson, earlier: &[&Lesson], v: &LessonVocab) -> Vec<Sentence> {
        let lemmas = self.morph.lemmas();
        let new: HashSet<usize> = v.new.iter().copied().collect();
        let uses = self.review.borrow();
        let mut out = Vec::new();
        // Earlier templates keep earlier grammar in practice: the last three lessons', plus
        // every fourth lesson further back, so long courses stay fast.
        let n_earlier = earlier.len();
        let earlier_templates = earlier
            .iter()
            .enumerate()
            .filter(|(k, _)| n_earlier - k <= 3 || (n_earlier - k) % 4 == 0)
            .flat_map(|(_, l)| l.template.iter().map(|t| (t, false)));
        let templates = lesson.template.iter().map(|t| (t, true)).chain(earlier_templates);
        for (t, current) in templates {
            // Per slot: this lesson's new words plus earlier words, the least practised first
            // (then the most frequent), so every word learnt keeps coming back for review.
            let full: Vec<(Vec<usize>, Vec<usize>)> = t
                .slots
                .iter()
                .map(|s| {
                    if s.literal.is_some() || (s.pos == Some(Pos::Article) && s.agree.is_some()) {
                        return (Vec::new(), Vec::new());
                    }
                    let fits = |i: &usize| Some(lemmas[*i].pos) == s.pos && meta_matches(&lemmas[*i], &s.require_meta);
                    let fresh: Vec<usize> = v.new.iter().copied().filter(fits).collect();
                    let mut old: Vec<usize> = v.cumulative.iter().copied().filter(|i| !new.contains(i)).filter(fits).collect();
                    old.sort_by(|&a, &b| {
                        uses.get(&a).unwrap_or(&0).cmp(uses.get(&b).unwrap_or(&0)).then(self.stats.lemma_count[b].total_cmp(&self.stats.lemma_count[a]))
                    });
                    // Subjects: living beings first, so the capped pool still has subjects
                    // that verbs with a `select_subject` restriction accept.
                    let case = s.features.get("case").map(String::as_str);
                    let passive = t.slots.iter().any(|v| v.pos == Some(Pos::Verb) && matches!(v.features.get("form").map(String::as_str), Some("pp" | "ptp")));
                    if s.pos == Some(Pos::Noun) && (matches!(case, Some("nom" | "voc")) && !passive || case == Some("instr") && passive) {
                        old.sort_by_key(|&l| lemmas[l].meta.get("animacy").map(String::as_str) == Some("inanimate"));
                    }
                    (fresh, old)
                })
                .collect();
            let fixed = |k: usize| t.slots[k].literal.is_some() || (t.slots[k].pos == Some(Pos::Article) && t.slots[k].agree.is_some());
            let n_bind = bindings(&variables(t)).len().max(1);
            let mut cap = 14usize;
            let size = |cap: usize| -> usize {
                (0..full.len()).filter(|&k| !fixed(k)).map(|k| full[k].0.len() + full[k].1.len().min(cap)).product::<usize>() * n_bind
            };
            while cap > 2 && size(cap) > 20_000 {
                cap -= 1;
            }
            let pools: Vec<Vec<Option<usize>>> = (0..full.len())
                .map(|k| if fixed(k) { vec![None] } else { full[k].0.iter().chain(full[k].1.iter().take(cap)).copied().map(Some).collect() })
                .collect();
            if pools.iter().any(|p| p.is_empty()) {
                continue;
            }
            let mut combos: Vec<Vec<Option<usize>>> = vec![vec![]];
            for p in &pools {
                combos = combos.into_iter().flat_map(|c| p.iter().map(move |x| { let mut c = c.clone(); c.push(*x); c })).collect();
            }
            for combo in combos {
                let ls: Vec<usize> = combo.iter().flatten().copied().collect();
                let distinct: HashSet<usize> = ls.iter().copied().collect();
                if distinct.len() != ls.len() || !ls.iter().any(|l| new.contains(l)) || !self.selection_ok(t, &combo) {
                    continue;
                }
                for b in bindings(&variables(t)) {
                    if let Some(s) = self.build_sentence(t, current, &b, &combo, &new) {
                        out.push(s);
                    }
                }
            }
        }
        out
    }

    pub fn lesson_items(&self, lesson: &Lesson, earlier: &[&Lesson], v: &LessonVocab, per_direction: usize) -> (Vec<Item>, usize) {
        let mut pool = self.candidates(lesson, earlier, v);
        let available = pool.len();
        // Only forms the text uses (course-spec: every form shown to a learner is attested;
        // seed-sql rejects the rest). A small text may then give a lesson fewer sentences.
        const MIN_SENTENCES: usize = 8;
        pool.retain(|s| s.attested_forms);
        // Every exercise mixes this lesson's new words with words from earlier lessons, so
        // the whole vocabulary keeps being practised (lesson 1 has no earlier words). If the
        // text supports too few such sentences, new-word-only ones fill the gap.
        let new: HashSet<usize> = v.new.iter().copied().collect();
        if v.cumulative.len() > v.new.len() {
            let mixed = |s: &Sentence| s.lemmas.iter().any(|l| new.contains(l)) && s.lemmas.iter().any(|l| !new.contains(l));
            let n_mixed = pool.iter().filter(|s| mixed(s)).count();
            if n_mixed >= MIN_SENTENCES {
                pool.retain(|s| mixed(s));
            }
            eprintln!("lesson {}: {n_mixed} of {} sentences mix new and earlier words", lesson.number, pool.len().max(n_mixed));
        }
        let need = per_direction * 2;
        let review = self.review.borrow().clone();
        let mut uses: HashMap<usize, u32> = HashMap::new();
        let mut picked: Vec<Sentence> = Vec::new();
        while picked.len() < need && !pool.is_empty() {
            let best = (0..pool.len())
                .max_by(|&a, &b| {
                    let key = |s: &Sentence| {
                        let penalty: f64 = s.lemmas.iter().map(|l| *uses.get(l).unwrap_or(&0) as f64).sum::<f64>()
                            + 0.2 * s.lemmas.iter().filter(|l| !new.contains(l)).map(|l| *review.get(l).unwrap_or(&0) as f64).sum::<f64>();
                        // Forms the text actually uses come first, then attested pairings, then
                        // current-lesson templates, then variety. Unattested forms only fill
                        // a lesson that has too few attested sentences (and are flagged).
                        let bonus = if s.from_current_lesson { 2.0 } else { 0.0 }
                            + if s.attested_pairs { 1000.0 } else { 0.0 }
                            + if s.attested_forms { 100_000.0 } else { 0.0 };
                        s.score + bonus - 1.5 * penalty
                    };
                    key(&pool[a]).total_cmp(&key(&pool[b])).then_with(|| fnv(&pool[b].target).cmp(&fnv(&pool[a].target)))
                })
                .unwrap();
            let s = pool.swap_remove(best);
            for l in &s.lemmas {
                *uses.entry(*l).or_default() += 1;
            }
            picked.push(s);
        }
        {
            let mut r = self.review.borrow_mut();
            for s in &picked {
                for l in &s.lemmas {
                    *r.entry(*l).or_default() += 1;
                }
            }
        }
        let drills = self.grammar_drills(lesson.number, &picked, v, per_direction / 3);
        // Alternate directions; if there are too few distinct sentences, reuse them in the other direction.
        let n = picked.len();
        let mut en = Vec::new();
        let mut pi = Vec::new();
        for (k, s) in picked.iter().enumerate() {
            if n >= need {
                if k % 2 == 0 { en.push(self.item(lesson.number, s, true, v)) } else { pi.push(self.item(lesson.number, s, false, v)) }
            } else {
                en.push(self.item(lesson.number, s, true, v));
                pi.push(self.item(lesson.number, s, false, v));
            }
        }
        en.truncate(per_direction);
        pi.truncate(per_direction);
        en.extend(pi);
        en.extend(drills);
        (en, available)
    }

    /// Pure grammar drills from the forms this lesson's sentences use (all attested):
    /// "produce the form" (headword + description -> form) and "parse the form" (form ->
    /// description). New words first, then earlier ones, one drill pair per distinct form.
    fn grammar_drills(&self, lesson: u32, picked: &[Sentence], v: &LessonVocab, n: usize) -> Vec<Item> {
        let lemmas = self.morph.lemmas();
        let new: HashSet<&str> = v.new.iter().map(|&i| lemmas[i].id.as_str()).collect();
        let mut slots: Vec<&FilledSlot> = Vec::new();
        for s in picked {
            for sl in &s.slots {
                if !slots.iter().any(|x| x.form == sl.form && x.lemma_id == sl.lemma_id) {
                    slots.push(sl);
                }
            }
        }
        slots.sort_by_key(|sl| (!new.contains(sl.lemma_id.as_str()), fnv(&sl.form)));
        let mut produce = Vec::new();
        let mut parse = Vec::new();
        for sl in slots {
            if produce.len() >= n { break; }
            let Some(i) = lemmas.iter().position(|l| l.id == sl.lemma_id) else { continue };
            let inherent = &lemmas[i].inherent;
            let desc = |f: &Features| describe(f, inherent);
            let answer = desc(&sl.features);
            if answer.is_empty() { continue; }
            let paradigm = self.morph.paradigm(i);
            // Every reading of this form (syncretism: neuter nom = acc) is a right answer.
            let mut readings: Vec<String> = paradigm.iter().filter(|(f, _)| sl.accepted_forms.contains(f)).map(|(_, x)| desc(x)).filter(|d| !d.is_empty()).collect();
            readings.push(answer.clone());
            readings.sort();
            readings.dedup();
            let mut options: Vec<(usize, u64, String)> = paradigm
                .iter()
                .filter(|(f, _)| !sl.accepted_forms.contains(f))
                .map(|(_, x)| {
                    let d = desc(x);
                    let diff = sl.features.keys().chain(x.keys()).filter(|k| !inherent.contains_key(*k) && sl.features.get(*k) != x.get(*k)).count();
                    (diff, fnv(&format!("{}{d}", sl.form)), d)
                })
                .filter(|(_, _, d)| !d.is_empty() && !readings.contains(d))
                .collect();
            options.sort();
            let mut choices = vec![answer.clone()];
            for (_, _, d) in options {
                if !choices.contains(&d) { choices.push(d); }
                if choices.len() == 4 { break; }
            }
            if choices.len() < 3 { continue; }
            choices.sort_by_key(|c| fnv(&format!("{}{c}", sl.form)));
            let mut tiles = vec![sl.form.clone()];
            tiles.extend(self.near_misses(i, sl, 3, &sl.form));
            tiles.sort();
            tiles.dedup();
            let used = self.stats.form_count.get(&sl.form).copied().unwrap_or(0);
            // Drills show only forms the text uses.
            if used == 0 { continue; }
            let checks = vec![
                Check { name: "form attested".into(), ok: used > 0, detail: format!("{}: {used}× in target text", sl.form) },
                Check { name: "flags".into(), ok: true, detail: String::new() },
            ];
            let gloss = lemmas[i].glosses.first().cloned().unwrap_or_default();
            let mk = |kind: &str, dir: String, prompt: String, ans: String, acc: Vec<String>, tiles: Vec<String>| Item {
                id: format!("{}-l{}-{}-{:012x}", self.curriculum.id, lesson, kind, fnv(&format!("{kind}|{}|{}", sl.lemma_id, sl.form)) & 0xffff_ffff_ffff),
                curriculum: self.curriculum.id.clone(),
                lesson,
                direction: dir,
                template: format!("grammar:{kind}"),
                prompt,
                answer: ans,
                accepted_answers: acc,
                tiles,
                slots: vec![sl.clone()],
                verification: Verification { status: "pass".into(), checks: checks.clone(), citation: None, url: None },
                sources: self.sources.clone(),
                licence: self.licence.clone(),
            };
            let head = if gloss.is_empty() { format!("{{{}}}", sl.headword) } else { format!("{{{}}} ({gloss})", sl.headword) };
            produce.push(mk("produce", format!("en->{}", self.target_lang), format!("{head}: {answer}"), sl.form.clone(), vec![sl.form.clone()], tiles));
            parse.push(mk("parse", format!("{}->en", self.target_lang), sl.form.clone(), answer.clone(), readings, choices));
        }
        produce.extend(parse);
        produce
    }

    /// Other forms of a slot's word, closest first: fewest differing features, then most
    /// used in the target text.
    fn near_misses(&self, lemma: usize, slot: &FilledSlot, n: usize, salt: &str) -> Vec<String> {
        let inherent = &self.morph.lemmas()[lemma].inherent;
        let mut cands: Vec<(usize, u32, u64, String)> = self
            .morph
            .paradigm(lemma)
            .into_iter()
            .filter(|(f, _)| !slot.accepted_forms.contains(f))
            .map(|(f, feats)| {
                let keys: HashSet<&String> = slot.features.keys().chain(feats.keys()).filter(|k| !inherent.contains_key(*k)).collect();
                let diff = keys.iter().filter(|k| slot.features.get(**k) != feats.get(**k)).count();
                let used = self.stats.form_count.get(&f).copied().unwrap_or(0);
                (diff, used, fnv(&format!("{salt}{f}")), f)
            })
            .collect();
        cands.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
        let mut out: Vec<String> = Vec::new();
        for (_, _, _, f) in cands {
            if !out.contains(&f) {
                out.push(f);
            }
            if out.len() == n {
                break;
            }
        }
        out
    }

    fn item(&self, lesson: u32, s: &Sentence, en_to_target: bool, v: &LessonVocab) -> Item {
        let lemmas = self.morph.lemmas();
        let direction = if en_to_target { format!("en->{}", self.target_lang) } else { format!("{}->en", self.target_lang) };
        let mut checks = s.checks.clone();
        let mut flags = Vec::new();
        if !s.attested_pairs {
            flags.push("pairing not attested in target text");
        }
        if checks.iter().any(|c| c.name == "form attested" && !c.ok) {
            flags.push("form not attested in target text");
        }
        if !en_to_target && checks.iter().any(|c| c.name == "lexical ambiguity") {
            flags.push("a form also belongs to a word with a different meaning: check the English answer");
        }
        checks.push(Check { name: "flags".into(), ok: flags.is_empty(), detail: flags.join("; ") });
        let status = if flags.is_empty() { "pass" } else { "flag" };
        let (prompt, answer, accepted, tiles) = if en_to_target {
            // Tiles: the answer's words plus near misses: other forms of the same word that
            // differ in as few features as possible (pres 3rd pl for pres 2nd pl, not an
            // aorist), preferring forms the text uses, so tile mode tests the grammar.
            let mut tiles: Vec<String> = s.words.iter().map(|w| w.to_lowercase()).collect();
            let per_slot = if s.slots.len() <= 2 { 2 } else { 1 };
            let in_sentence: HashSet<&str> = s.slots.iter().map(|x| x.lemma_id.as_str()).collect();
            for slot in &s.slots {
                let Some(i) = lemmas.iter().position(|l| l.id == slot.lemma_id) else { continue };
                let mut near = self.near_misses(i, slot, per_slot, &s.target);
                if near.len() < per_slot && !slot.fixed {
                    // Uninflected words have no other forms: the nearest miss is another
                    // taught word of the same part of speech (色 for 空), not a random word.
                    let mut same: Vec<usize> = v.cumulative.iter().copied().filter(|&j| j != i && lemmas[j].pos == lemmas[i].pos && !in_sentence.contains(lemmas[j].id.as_str())).collect();
                    same.sort_by_key(|&j| fnv(&format!("{}{}", s.target, lemmas[j].id)));
                    near.extend(same.into_iter().take(per_slot - near.len()).map(|j| lemmas[j].citation.clone()));
                }
                tiles.extend(near);
            }
            tiles.sort();
            tiles.dedup();
            (s.english.clone(), s.target.clone(), vec![s.target.clone()], tiles)
        } else {
            let answer_words: Vec<String> = s.english.trim_end_matches('.').split_whitespace().map(|w| w.to_lowercase()).collect();
            let mut tiles: Vec<String> = answer_words.clone();
            tiles.push("a".into());
            // Distractors: glosses of other words from this lesson's vocabulary.
            let used: HashSet<String> = s.slots.iter().map(|x| x.lemma_id.clone()).collect();
            let mut extra: Vec<&usize> = v.cumulative.iter().filter(|&&i| !used.contains(&lemmas[i].id)).collect();
            extra.sort_by_key(|&&i| fnv(&format!("{}{}", s.target, lemmas[i].id)));
            for &&i in extra.iter().take(3) {
                if let Some(w) = lemmas[i].glosses.first().and_then(|g| g.split_whitespace().next()) {
                    tiles.push(w.to_lowercase());
                }
            }
            tiles.sort();
            tiles.dedup();
            (s.target.clone(), s.english.clone(), s.english_variants.clone(), tiles)
        };
        let id = format!(
            "{}-l{}-{}-{:012x}",
            self.curriculum.id,
            lesson,
            if en_to_target { "en2t" } else { "t2en" },
            fnv(&format!("{}|{}", s.template.id, s.target)) & 0xffff_ffff_ffff
        );
        Item {
            id,
            curriculum: self.curriculum.id.clone(),
            lesson,
            direction,
            template: s.template.id.clone(),
            prompt,
            answer,
            accepted_answers: accepted,
            tiles,
            slots: s.slots.clone(),
            verification: Verification { status: status.into(), checks, citation: None, url: None },
            sources: self.sources.clone(),
            licence: self.licence.clone(),
        }
    }
}

/// An English description of a form's grammar, e.g. "3rd person plural present" or
/// "accusative singular" (same order as the studio: person, case, number, gender, tense,
/// mood, voice). Inherent features (a noun's gender) are left out.
pub fn describe(f: &Features, inherent: &Features) -> String {
    const ORDER: [&str; 9] = ["person", "case", "number", "gender", "tense", "mood", "voice", "degree", "form"];
    let label = |k: &str, v: &str| -> String {
        match (k, v) {
            ("person", "1") | ("person", "1st") => "1st person".into(),
            ("person", "2") | ("person", "2nd") => "2nd person".into(),
            ("person", "3") | ("person", "3rd") => "3rd person".into(),
            (_, "sg") => "singular".into(),
            (_, "pl") => "plural".into(),
            (_, "du") => "dual".into(),
            (_, "nom") => "nominative".into(),
            (_, "acc") => "accusative".into(),
            (_, "gen") => "genitive".into(),
            (_, "dat") => "dative".into(),
            (_, "abl") => "ablative".into(),
            (_, "ins") | (_, "instr") => "instrumental".into(),
            (_, "loc") => "locative".into(),
            // Classical Tibetan case particles (see lang/tibetan.rs).
            ("case", "abs") => "absolutive".into(),
            ("case", "agn") => "agentive".into(),
            ("case", "ter") => "terminative".into(),
            ("case", "all") => "la-case".into(),
            ("case", "ela") => "elative".into(),
            ("case", "com") => "comitative".into(),
            ("form", "vnoun") => "verbal noun".into(),
            (_, "voc") => "vocative".into(),
            (_, "pres") | ("tense", "pr") => "present".into(),
            (_, "impf") => "imperfect".into(),
            (_, "fut") => "future".into(),
            (_, "aor") => "aorist".into(),
            (_, "perf") | (_, "pf") => "perfect".into(),
            (_, "plup") => "pluperfect".into(),
            (_, "ind") => "indicative".into(),
            (_, "subj") => "subjunctive".into(),
            (_, "opt") => "optative".into(),
            (_, "imp") | (_, "impv") => "imperative".into(),
            (_, "act") => "active".into(),
            (_, "mid") => "middle".into(),
            (_, "pass") => "passive".into(),
            (_, "masc") => "masculine".into(),
            (_, "fem") => "feminine".into(),
            (_, "neut") | ("gender", "nt") => "neuter".into(),
            ("form", "abs") => "absolutive".into(),
            ("voice", "reflx") => "middle (reflexive)".into(),
            ("form", "inf") => "infinitive".into(),
            ("form", "ger") => "gerund".into(),
            ("form", "prp") => "present participle".into(),
            ("form", "pp") => "past participle".into(),
            ("form", "ptp") => "future passive participle".into(),
            ("form", "fpp") => "future participle".into(),
            (_, other) => other.to_string(),
        }
    };
    let mut parts: Vec<String> = Vec::new();
    for k in ORDER {
        if inherent.contains_key(k) { continue; }
        if let Some(v) = f.get(k) { parts.push(label(k, v)); }
    }
    parts.join(" ")
}
