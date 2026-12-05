use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use sangiti_ingest::curriculum::Curriculum;
use sangiti_ingest::freq::{analyse_corpus, vocabulary};
use sangiti_ingest::generate::Generator;
use sangiti_ingest::lang::pali::{BilaraCorpus, DpdLexicon, PaliOrthography};
use sangiti_ingest::model::SourceInfo;
use sangiti_ingest::morph::{Morphology, ParadigmMorphology};
use sangiti_ingest::text::Orthography;
use sangiti_ingest::output::{self, LessonSummary};
use sangiti_ingest::text::Corpus;
use sangiti_ingest::vocab;
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Parser)]
#[command(about = "Saṅgīti ingestion engine")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Build lesson items for a Pāli curriculum from SuttaCentral text and DPD.
    Pali {
        #[arg(long)]
        curriculum: PathBuf,
        /// bilara-data checkout
        #[arg(long)]
        suttacentral: PathBuf,
        /// Collection under root/pli/ms/sutta, e.g. mn
        #[arg(long, default_value = "mn")]
        collection: String,
        /// Join each verse's half-lines into one segment (verse texts such as kn/dhp).
        #[arg(long)]
        verses: bool,
        /// dpd-db checkout
        #[arg(long)]
        dpd: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// Only rebuild readings.json (vocabulary is still selected; no exercises written).
        #[arg(long)]
        reading_only: bool,
    },
    /// Build lesson items for a Sanskrit curriculum from Digital Corpus of Sanskrit
    /// CoNLL-U files and Macdonell's dictionary (Cologne `md.txt`) for glosses.
    Sanskrit {
        #[arg(long)]
        curriculum: PathBuf,
        /// Directory of the target text's CoNLL-U files (a DCS `files/<Text>` folder)
        #[arg(long)]
        target: PathBuf,
        /// Only files whose name contains this, e.g. `BhaGī` inside Mahābhārata
        #[arg(long, default_value = "")]
        target_filter: String,
        /// Text id used in segment ids, e.g. `bhg`
        #[arg(long)]
        text_id: String,
        /// Further DCS folders whose attested forms enrich the lexicon (not counted)
        #[arg(long)]
        lexicon_dir: Vec<PathBuf>,
        /// md.txt from sanskrit-lexicon/csl-orig v02/md
        #[arg(long)]
        md: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Build lesson items for a Literary Chinese curriculum from CoNLL-U made by
    /// `scripts/lzh-annotate.py` (CBETA text, UD-Kanbun tags, pypinyin readings) and the
    /// language's reviewed terms file.
    Chinese {
        #[arg(long)]
        curriculum: PathBuf,
        #[arg(long)]
        conllu: PathBuf,
        /// languages/lzh-terms.toml
        #[arg(long)]
        terms: PathBuf,
        /// Text id used in segment ids, e.g. `t251`
        #[arg(long)]
        text_id: String,
        /// CBETA edition, e.g. `T08n0251`
        #[arg(long)]
        cbeta_id: String,
        /// Pinned commit of cbeta-org/xml-p5 the text came from
        #[arg(long)]
        source_version: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Build lesson items for a Classical Tibetan curriculum from a CoNLL-U file of the
    /// Classical Tibetan Corpus (SOAS; lemmatised and tagged by hand). Glosses come from the
    /// curriculum's reviewed `[glosses]` table.
    Tibetan {
        #[arg(long)]
        curriculum: PathBuf,
        /// e.g. data/tibetan/ctc/conllu/mdzangs_blun.conllu
        #[arg(long)]
        conllu: PathBuf,
        /// Text id used in segment ids (the corpus's own: `mdzangs_blun`)
        #[arg(long)]
        text_id: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Profile a graded reader's grammar chapter by chapter (order only), to set the
    /// phase-two reading stages. `--text` has the reader's lines with `## <chapter>` markers.
    PaliProfile {
        #[arg(long)]
        text: PathBuf,
        #[arg(long)]
        dpd: PathBuf,
        #[arg(long, default_value_t = 3)]
        min: u32,
    },
    /// Check a course against docs/course-spec.md (the checks seed-sql also runs).
    Check {
        #[arg(long)]
        language: PathBuf,
        #[arg(long)]
        curriculum: PathBuf,
        #[arg(long)]
        items: PathBuf,
    },
    /// Write an idempotent SQL script loading a language, its texts, a curriculum and its
    /// committed ingestion outputs into Saṅgīti's database.
    SeedSql {
        #[arg(long)]
        language: PathBuf,
        #[arg(long)]
        curriculum: PathBuf,
        /// Directory with items.jsonl and vocabulary.csv
        #[arg(long)]
        items: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
}

fn main() -> Result<()> {
    match Cli::parse().cmd {
        Cmd::Pali { curriculum, suttacentral, collection, verses, dpd, out, reading_only } => {
            READING_ONLY.store(reading_only, std::sync::atomic::Ordering::Relaxed);
            pali(curriculum, suttacentral, collection, verses, dpd, out)
        }
        Cmd::Sanskrit { curriculum, target, target_filter, text_id, lexicon_dir, md, out } => {
            use sangiti_ingest::conllu::ConlluCorpus;
            let c = Curriculum::load(&curriculum)?;
            if c.language != "san" {
                bail!("curriculum language is {}, this command builds Sanskrit", c.language);
            }
            let orth = sangiti_ingest::lang::sanskrit::SanskritOrthography;
            let repo = target.ancestors().find(|p| p.join(".git").exists()).unwrap_or(std::path::Path::new("."));
            let version = sangiti_ingest::lang::pali::git_head(repo).unwrap_or_else(|| "unknown".into());
            let info = |id: &str| SourceInfo {
                id: format!("dcs:{id}"),
                name: format!("Digital Corpus of Sanskrit (Hellwig), {id}"),
                licence: "CC-BY-4.0".into(),
                version: version.clone(),
                conditions: "Attribution: credit Oliver Hellwig, DCS. Lemmas and morphology are DCS annotations.".into(),
            };
            let files = ConlluCorpus::files_in(&target, |n| n.contains(target_filter.as_str()))?;
            eprintln!("loading {} target files…", files.len());
            let corpus = ConlluCorpus::load(&files, &text_id, info(&text_id), &orth)?;
            let mut words = corpus.words.clone();
            for d in &lexicon_dir {
                let fs = ConlluCorpus::files_in(d, |_| true)?;
                let extra = ConlluCorpus::load(&fs, "lex", info("lex"), &orth)?;
                // Offset segment numbers so transitivity counts stay per sentence.
                let base = words.iter().map(|w| w.segment).max().unwrap_or(0) + 1;
                words.extend(extra.words.into_iter().map(|mut w| {
                    w.segment += base;
                    w
                }));
            }
            eprintln!("building lexicon from {} words…", words.len());
            let mut lex = sangiti_ingest::lang::sanskrit::SanskritLexicon::from_words(&words, &md)?;
            let untagged = std::mem::take(&mut lex.token_forms);
            let sources = vec![corpus.info(), lex.info.clone()];
            build(&c, &corpus, &orth, &mut lex.morphology, untagged, sources, "CC-BY-NC-SA-4.0", &out, Vec::new(), Vec::new())
        }
        Cmd::Chinese { curriculum, conllu, terms, text_id, cbeta_id, source_version, out } => {
            use sangiti_ingest::lang::chinese::{ChineseCorpus, ChineseLexicon, ChineseOrthography, TermsFile};
            let c = Curriculum::load(&curriculum)?;
            if c.language != "lzh" {
                bail!("curriculum language is {}, this command builds Literary Chinese", c.language);
            }
            let terms = TermsFile::load(&terms)?;
            let info = SourceInfo {
                id: format!("cbeta:{cbeta_id}"),
                name: format!("CBETA Chinese Electronic Tripiṭaka, {cbeta_id} (TEI P5, cbeta-org/xml-p5)"),
                licence: "CC-BY-NC-SA-4.0".into(),
                version: source_version,
                conditions: "Credit CBETA and include its notice and version information; non-profit use only. Segmentation and tags: UD-Kanbun (Koichi Yasuoka, MIT); readings: pypinyin (MIT); corrections: Saṅgīti terms file.".into(),
            };
            let corpus = ChineseCorpus::load(&conllu, &text_id, info, &terms)?;
            let lex_info = SourceInfo {
                id: "sangiti:lzh-terms".into(),
                name: "Saṅgīti Literary Chinese terms (merges, parts of speech, readings, glosses)".into(),
                licence: "CC-BY-NC-SA-4.0".into(),
                version: "1".into(),
                conditions: "Our own work; proposals until scholar-reviewed.".into(),
            };
            let mut lex = ChineseLexicon::build(&corpus, &terms, lex_info);
            if !lex.unglossed.is_empty() {
                eprintln!("no gloss (not taught): {}", lex.unglossed.join(" "));
            }
            let sources = vec![corpus.info(), lex.info.clone()];
            build(&c, &corpus, &ChineseOrthography, &mut lex.morphology, Vec::new(), sources, "CC-BY-NC-SA-4.0", &out, Vec::new(), Vec::new())
        }
        Cmd::Tibetan { curriculum, conllu, text_id, out } => {
            use sangiti_ingest::lang::tibetan::{ctc_info, TibetanCorpus, TibetanLexicon, TibetanOrthography};
            let c = Curriculum::load(&curriculum)?;
            if c.language != "xct" {
                bail!("curriculum language is {}, this command builds Classical Tibetan", c.language);
            }
            let repo = conllu.ancestors().find(|p| p.join(".git").exists()).unwrap_or(std::path::Path::new("."));
            let corpus = TibetanCorpus::load(&conllu, &text_id, ctc_info(repo, &text_id))?;
            eprintln!(
                "{} segments, {} words; particle spellings predicted by the rules: {} of {} ({:.1}%)",
                corpus.segments().len(),
                corpus.words.len(),
                corpus.predicted,
                corpus.folded,
                100.0 * corpus.predicted as f64 / corpus.folded.max(1) as f64
            );
            let mut miss: Vec<_> = corpus.mispredicted.iter().collect();
            miss.sort_by(|a, b| b.1.cmp(a.1));
            for (k, n) in miss.iter().take(15) {
                eprintln!("  not predicted: {k} ({n}×)");
            }
            let mut lex = TibetanLexicon::from_words(&corpus.words)?;
            let untagged = std::mem::take(&mut lex.token_forms);
            let sources = vec![corpus.info(), lex.info.clone()];
            build(&c, &corpus, &TibetanOrthography, &mut lex.morphology, untagged, sources, "CC-BY-4.0", &out, Vec::new(), Vec::new())?;
            // The Wylie reading aid for every syllable the course shows (seed-sql merges it
            // into the language's `input.romanise`).
            let mut all = String::new();
            for f in ["items.jsonl", "lessons.json", "readings.json"] {
                all.push_str(&std::fs::read_to_string(out.join(f)).unwrap_or_default());
            }
            let table = sangiti_ingest::lang::tibetan::romanise_table(&all);
            std::fs::write(out.join("romanise.json"), serde_json::to_string_pretty(&table)? + "\n")?;
            eprintln!("romanise.json: {} syllables", table.len());
            Ok(())
        }
        Cmd::PaliProfile { text, dpd, min } => {
            let orth = PaliOrthography;
            let raw = std::fs::read_to_string(&text)?;
            let mut lex = DpdLexicon::load(&dpd, &orth)?;
            let mut words: HashSet<String> = HashSet::new();
            for line in raw.lines() {
                for w in orth.tokenise(&orth.normalise(line)) {
                    words.extend(orth.unsandhi(&w));
                    words.insert(w);
                }
            }
            lex.morphology.build_index(&words);
            print!("{}", sangiti_ingest::reading::profile(&raw, &orth, &lex.morphology, min));
            Ok(())
        }
        Cmd::Check { language, curriculum, items } => {
            let lang = sangiti_ingest::seed::LanguageFile::load(&language)?;
            let c = Curriculum::load(&curriculum)?;
            let (errors, warnings) = sangiti_ingest::seed::check_course(&lang, &c, &items);
            for w in &warnings {
                println!("warning: {w}");
            }
            for e in &errors {
                println!("error: {e}");
            }
            if !errors.is_empty() {
                bail!("{} error(s)", errors.len());
            }
            println!("{}: meets the course spec", c.id);
            Ok(())
        }
        Cmd::SeedSql { language, curriculum, items, out } => {
            let lang = sangiti_ingest::seed::LanguageFile::load(&language)?;
            let c = Curriculum::load(&curriculum)?;
            if c.language != lang.id {
                bail!("curriculum is for {}, language file is {}", c.language, lang.id);
            }
            std::fs::write(&out, sangiti_ingest::seed::seed_sql(&lang, &c, &items)?)?;
            eprintln!("wrote {}", out.display());
            Ok(())
        }
    }
}

static READING_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn pali(curriculum: PathBuf, suttacentral: PathBuf, collection: String, verses: bool, dpd: PathBuf, out: PathBuf) -> Result<()> {
    let c = Curriculum::load(&curriculum)?;
    if c.language != "pli" {
        bail!("curriculum language is {}, this command builds Pāli", c.language);
    }
    let orth = PaliOrthography;
    eprintln!("loading corpus…");
    let corpus = BilaraCorpus::load_with(&suttacentral, &collection, &orth, verses)?;
    eprintln!("loading DPD…");
    let mut dpd = DpdLexicon::load(&dpd, &orth)?;

    let untagged = std::mem::take(&mut dpd.enclitic_forms);
    let sources = vec![corpus.info(), dpd.info.clone()];
    let examples = dpd.examples_from(&collection, &orth);
    let usage = dpd.example_texts(&orth);
    build(&c, &corpus, &orth, &mut dpd.morphology, untagged, sources, "CC-BY-NC-SA-4.0", &out, examples, usage)
}

/// Language-neutral pipeline: index, count, pick vocabulary, generate, verify, write.
#[allow(clippy::too_many_arguments)]
fn build(
    c: &Curriculum,
    corpus: &dyn Corpus,
    orth: &dyn Orthography,
    morphology: &mut ParadigmMorphology,
    untagged: Vec<(String, usize)>,
    sources: Vec<SourceInfo>,
    licence: &str,
    out: &std::path::Path,
    examples: Vec<sangiti_ingest::reading::Example>,
    usage: Vec<String>,
) -> Result<()> {
    // Index the corpus vocabulary plus every form of every lemma a curriculum slot could use,
    // so generated forms can be re-analysed against the whole lexicon.
    // Reviewed gloss overrides from the curriculum file, by citation form.
    for l in morphology.lemmas.iter_mut() {
        // A key may be a headword, for homographs a citation can't tell apart (Tibetan
        // `མི་√neg` "not" and `མི་` "man").
        if let Some(g) = c.glosses.get(&l.headword).or_else(|| c.glosses.get(&l.citation)) {
            l.glosses = vec![g.clone()];
        }
        if let Some(m) = c.meta.get(&l.headword).or_else(|| c.meta.get(&l.citation)) {
            l.meta.extend(m.clone());
        }
    }
    let mut vocab_set = vocabulary(corpus, orth);
    // Canon-wide usage sentences (DPD's examples) are analysed too, for verb subjects.
    let usage_toks: Vec<Vec<String>> = usage.iter().map(|u| orth.tokenise(u)).collect();
    vocab_set.extend(usage_toks.iter().flatten().cloned());
    let classes: HashSet<&String> = c.lesson.iter().flat_map(|l| l.vocab.iter().flat_map(|v| v.classes.iter())).collect();
    let extra: Vec<String> = {
        let m = &*morphology;
        (0..m.lemmas().len()).filter(|&i| classes.contains(&m.lemmas()[i].class)).flat_map(|i| m.paradigm(i).into_iter().map(|(f, _)| f)).collect()
    };
    vocab_set.extend(extra);
    morphology.build_index(&vocab_set);
    for (form, lemma) in untagged {
        if vocab_set.contains(&form) {
            morphology.add_untagged(form, lemma);
        }
    }
    let morph = &*morphology;

    eprintln!("analysing {} segments…", corpus.segments().len());
    let stats = analyse_corpus(corpus, orth, morph);
    if let Some(b) = &c.bridge {
        return write_bridge(c, b, corpus, orth, morph, &stats, &sources, licence, out);
    }
    // Verbs the text uses with living subjects: an intransitive verb whose subjects in the
    // text are mostly animate (go, sit, stand, hate…) wants an animate subject in practice
    // sentences too. Counted from the text's own sentences, so no tagging by hand.
    let picks = animate_subject_verbs(morph, &stats, &usage_toks);
    if !picks.is_empty() {
        eprintln!("{} verbs take animate subjects by usage in the text", picks.len());
        for (i, why) in picks {
            morphology.lemmas[i].meta.insert("select_subject".into(), "animacy=animate".into());
            morphology.lemmas[i].meta.insert("subject_evidence".into(), why);
        }
    }
    let morph = &*morphology;
    let vocab = vocab::select(c, morph, &stats);
    if READING_ONLY.load(std::sync::atomic::Ordering::Relaxed) {
        eprintln!(
            "lemmatised {} of {} tokens ({:.1}%), {} distinct unknown forms",
            stats.known,
            stats.tokens,
            100.0 * stats.known as f64 / stats.tokens.max(1) as f64,
            stats.unknown.len()
        );
        std::fs::create_dir_all(out)?;
        // Unknown forms, commonest first: what to fix before a course for this text.
        let mut unk: Vec<(&String, &u32)> = stats.unknown.iter().collect();
        unk.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        let csv: String = std::iter::once("form,count\n".to_string()).chain(unk.iter().map(|(f, n)| format!("{f},{n}\n"))).collect();
        std::fs::write(out.join("unknown_tokens.csv"), csv)?;
        if let Some(r) = sangiti_ingest::reading::build(c, corpus, orth, morph, &stats, &vocab, &examples) {
            std::fs::write(out.join("readings.json"), serde_json::to_string_pretty(&r)? + "\n")?;
            for cv in &r.coverage {
                let n = r.extracts.iter().filter(|e| e.phase == cv.phase && e.unit == cv.unit).count();
                eprintln!("{} {:>2}: {:>3} lemmas {:5.1}% words {:>5} sentences, {n} extracts", cv.phase, cv.unit, cv.lemmas_known, 100.0 * cv.token_share, cv.readable_segments);
            }
        }
        return Ok(());
    }

    let gen = Generator {
        curriculum: c,
        morph,
        stats: &stats,
        sources: sources.iter().map(|s| format!("{}@{}", s.id, &s.version[..s.version.len().min(12)])).collect(),
        licence: licence.into(),
        target_lang: c.language.clone(),
        orth,
        ending_cache: Default::default(),
        review: Default::default(),
        form_cache: Default::default(),
    };
    let per_dir = if c.items_per_direction == 0 { 30 } else { c.items_per_direction };
    let mut summaries = Vec::new();
    let mut all = Vec::new();
    for (k, lesson) in c.lesson.iter().enumerate() {
        let earlier: Vec<_> = c.lesson[..k].iter().collect();
        let (items, candidates) = gen.lesson_items(lesson, &earlier, &vocab[k], per_dir);
        eprintln!("lesson {}: {} candidates, {} items", lesson.number, candidates, items.len());
        all.extend(items.clone());
        summaries.push(LessonSummary { lesson: lesson.number, topic: lesson.topic.clone(), candidates, items });
    }

    std::fs::create_dir_all(out)?;
    let readings = sangiti_ingest::reading::build(c, corpus, orth, morph, &stats, &vocab, &examples);
    if let Some(r) = &readings {
        all.extend(unit_items(r, &gen.sources, &gen.licence));
    }
    output::write_items(out, &all)?;
    output::write_vocab(out, &vocab, morph, &stats)?;
    let mut intros = sangiti_ingest::intro::lesson_intros(c, corpus, orth, morph, &stats, &vocab);
    if let (Some(r), Some(list)) = (&readings, intros.as_array_mut()) {
        // Reading words join the lesson's new words (flashcards and matching), marked as
        // for reading so the app and reviewers can tell them from drilled vocabulary.
        for l in list.iter_mut() {
            let n = l["number"].as_u64().unwrap_or(0) as u32;
            if let (Some(extra), Some(words)) = (r.lesson_words.get(&n), l["words"].as_array_mut()) {
                words.extend(extra.iter().cloned());
            }
        }
    }
    std::fs::write(out.join("lessons.json"), serde_json::to_string_pretty(&intros)? + "\n")?;
    output::write_frequency(out, morph, &stats, 2000)?;
    if let Some(r) = &readings {
        std::fs::write(out.join("readings.json"), serde_json::to_string_pretty(r)? + "\n")?;
        eprintln!("readings: {} extracts", r.extracts.len());
    }
    output::write_report(out, &c.title, &c.sequence_credit, &sources, &stats, corpus.segments().len(), &summaries, &vocab, morph)?;
    if let Some(r) = &readings {
        output::append_reading_report(out, r)?;
    }
    eprintln!("wrote {}", out.display());
    Ok(())
}

/// Exercises on phase-two passages, with the build's sources and licence.
/// Verbs without a subject restriction whose nominative companions in the text are at
/// least 70% animate, over at least 4 segments (nouns with an `animacy` tag only).
fn animate_subject_verbs(morph: &dyn sangiti_ingest::morph::Morphology, stats: &sangiti_ingest::freq::CorpusStats, usage: &[Vec<String>]) -> Vec<(usize, String)> {
    use sangiti_ingest::model::Pos;
    let lemmas = morph.lemmas();
    let mut tally: std::collections::HashMap<usize, (u32, u32)> = std::collections::HashMap::new();
    // Usage sentences from across the canon: each sentence pairs its nominative nouns with
    // its third-person verbs, as the corpus counts do.
    let mut cooc: std::collections::HashMap<(usize, String, usize), u32> = stats.cooc.clone();
    for toks in usage {
        let mut nouns = std::collections::HashSet::new();
        let mut verbs = std::collections::HashSet::new();
        for t in toks {
            for a in morph.analyse(t) {
                let Some(f) = &a.features else { continue };
                match lemmas[a.lemma].pos {
                    Pos::Noun if f.get("case").map(|c| c == "nom").unwrap_or(false) => { nouns.insert(a.lemma); }
                    Pos::Verb if f.get("person").map(|p| p == "3rd").unwrap_or(false) => { verbs.insert(a.lemma); }
                    _ => {}
                }
            }
        }
        for &n in &nouns {
            for &v in &verbs {
                *cooc.entry((n, "nom".into(), v)).or_default() += 1;
            }
        }
    }
    for ((noun, role, verb), n) in &cooc {
        if role != "nom" || lemmas[*verb].meta.contains_key("select_subject") || lemmas[*noun].is_name {
            continue;
        }
        let Some(a) = lemmas[*noun].meta.get("animacy") else { continue };
        let e = tally.entry(*verb).or_default();
        if a == "animate" { e.0 += n } else { e.1 += n }
    }
    let mut out: Vec<(usize, String)> = tally
        .into_iter()
        .filter(|(_, (a, i))| a + i >= 4 && *a as f64 >= 0.7 * (a + i) as f64)
        .map(|(v, (a, i))| (v, format!("{a} of {} nominative companions animate (text + DPD examples)", a + i)))
        .collect();
    out.sort();
    out
}

fn unit_items(r: &sangiti_ingest::reading::Readings, sources: &[String], licence: &str) -> Vec<sangiti_ingest::generate::Item> {
    let mut v = r.exercises.clone();
    for i in &mut v {
        i.sources = sources.to_vec();
        i.licence = licence.to_string();
    }
    eprintln!("passage exercises: {}", v.len());
    v
}

/// A bridge course: readings only (its units are reading stages), plus a short report.
#[allow(clippy::too_many_arguments)]
fn write_bridge(
    c: &Curriculum,
    b: &sangiti_ingest::reading::BridgeSpec,
    corpus: &dyn Corpus,
    orth: &dyn Orthography,
    morph: &dyn sangiti_ingest::morph::Morphology,
    stats: &sangiti_ingest::freq::CorpusStats,
    sources: &[SourceInfo],
    licence: &str,
    out: &std::path::Path,
) -> Result<()> {
    use std::fmt::Write as _;
    let r = sangiti_ingest::reading::build(c, corpus, orth, morph, stats, &[], &[]).context("bridge needs [reading]")?;
    std::fs::create_dir_all(out)?;
    std::fs::write(out.join("readings.json"), serde_json::to_string_pretty(&r)? + "\n")?;
    let srcs: Vec<String> = sources.iter().map(|s| format!("{}@{}", s.id, &s.version[..s.version.len().min(12)])).collect();
    output::write_items(out, &unit_items(&r, &srcs, licence))?;
    let mut rep = String::new();
    writeln!(rep, "# Ingestion report: {}\n", c.title)?;
    writeln!(rep, "Bridge for graduates of `{}` ({}): no grammar lessons; {} units of {} words new to them, each with readings.\n", b.prior, b.prior_title, b.units, b.new_words)?;
    writeln!(rep, "## Sources\n\n| Source | Version | Licence |\n| --- | --- | --- |")?;
    for s in sources {
        writeln!(rep, "| {} | `{}` | {} |", s.name, s.version, s.licence)?;
    }
    writeln!(rep, "\n## Target text\n\n- Tokens: {}\n- Lemmatised: {} ({:.1}%)\n- Words known from the prior course: {} lemma ids\n", stats.tokens, stats.known, 100.0 * stats.known as f64 / stats.tokens.max(1) as f64, b.known.len())?;
    writeln!(rep, "## Coverage\n\n| Unit | Words known | Running words readable | Readable sentences | Passages |\n| ---: | ---: | ---: | ---: | ---: |")?;
    for cv in &r.coverage {
        let n = r.extracts.iter().filter(|e| e.phase == cv.phase && e.unit == cv.unit).count();
        writeln!(rep, "| {} | {} | {:.1}% | {} of {} | {} |", cv.unit, cv.lemmas_known, 100.0 * cv.token_share, cv.readable_segments, cv.segments, n)?;
    }
    writeln!(rep, "\nUnit 0 is the starting point: what a graduate of the prior course can already read.")?;
    for st in &r.stages {
        let words: Vec<String> = st.words.iter().map(|w| format!("{} ({})", w["headword"].as_str().unwrap_or(""), w["gloss"].as_str().unwrap_or(""))).collect();
        writeln!(rep, "\n### Unit {}: {}\n\n{}", st.number, st.title, words.join(", "))?;
    }
    std::fs::write(out.join("report.md"), rep)?;
    for cv in &r.coverage {
        eprintln!("bridge {:>2}: {:>4} lemmas {:5.1}% words {:>5} sentences", cv.unit, cv.lemmas_known, 100.0 * cv.token_share, cv.readable_segments);
    }
    eprintln!("wrote {}", out.display());
    Ok(())
}
