use anyhow::{bail, Result};
use clap::{Parser, Subcommand};
use colophon_ingest::curriculum::Curriculum;
use colophon_ingest::freq::{analyse_corpus, vocabulary};
use colophon_ingest::generate::Generator;
use colophon_ingest::lang::pali::{BilaraCorpus, DpdLexicon, PaliOrthography};
use colophon_ingest::model::SourceInfo;
use colophon_ingest::morph::{Morphology, ParadigmMorphology};
use colophon_ingest::text::Orthography;
use colophon_ingest::output::{self, LessonSummary};
use colophon_ingest::text::Corpus;
use colophon_ingest::vocab;
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Parser)]
#[command(about = "Colophon ingestion engine")]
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
        /// dpd-db checkout
        #[arg(long)]
        dpd: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// Only rebuild readings.json (vocabulary is still selected; no exercises written).
        #[arg(long)]
        reading_only: bool,
    },
    /// Build lesson items for a Latin curriculum from a TEI-CTS text and Whitaker's WORDS.
    Latin {
        #[arg(long)]
        curriculum: PathBuf,
        /// TEI XML of the target text (Perseus / OGL, CTS divisions)
        #[arg(long)]
        tei: PathBuf,
        /// Text id used in segment ids, e.g. phi0448.phi001
        #[arg(long)]
        text_id: String,
        /// Citation leaf subtype, e.g. section
        #[arg(long, default_value = "section")]
        leaf: String,
        /// whitakers-words checkout
        #[arg(long)]
        words: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Build lesson items for an Ancient Greek curriculum from an annotated treebank text
    /// (GLAUx / AGDT XML) and Dodson's lexicon for glosses.
    Greek {
        #[arg(long)]
        curriculum: PathBuf,
        /// Treebank XML of the target text, e.g. GLAUx xml/0032-006.xml
        #[arg(long)]
        treebank: PathBuf,
        /// Text id used in segment ids, e.g. tlg0032.tlg006
        #[arg(long)]
        text_id: String,
        /// Word attribute holding the citation leaf
        #[arg(long, default_value = "div_section")]
        cite_attr: String,
        /// dodson.xml from biblicalhumanities/Dodson-Greek-Lexicon
        #[arg(long)]
        dodson: PathBuf,
        #[arg(long)]
        out: PathBuf,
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
    /// committed ingestion outputs into Colophon's database.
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
        Cmd::Pali { curriculum, suttacentral, collection, dpd, out, reading_only } => {
            READING_ONLY.store(reading_only, std::sync::atomic::Ordering::Relaxed);
            pali(curriculum, suttacentral, collection, dpd, out)
        }
        Cmd::Latin { curriculum, tei, text_id, leaf, words, out } => {
            let c = Curriculum::load(&curriculum)?;
            if c.language != "lat" {
                bail!("curriculum language is {}, this command builds Latin", c.language);
            }
            let orth = colophon_ingest::lang::latin::LatinOrthography;
            let info = SourceInfo {
                id: format!("perseus:{text_id}"),
                name: format!("Perseus Digital Library TEI, {text_id}"),
                licence: "CC-BY-SA-4.0".into(),
                version: colophon_ingest::lang::pali::git_head(tei.parent().unwrap_or(std::path::Path::new("."))).unwrap_or_else(|| "unknown".into()),
                conditions: "Attribution and share-alike: derived items carry CC BY-SA 4.0.".into(),
            };
            eprintln!("loading corpus…");
            let corpus = colophon_ingest::tei::TeiCorpus::load(&tei, &text_id, &leaf, info, &orth)?;
            eprintln!("loading Whitaker's WORDS…");
            let mut ww = colophon_ingest::lang::latin::WhitakerLexicon::load(&words, &orth)?;
            let sources = vec![corpus.info(), ww.info.clone()];
            build(&c, &corpus, &orth, &mut ww.morphology, Vec::new(), sources, "CC-BY-SA-4.0", &out)
        }
        Cmd::Greek { curriculum, treebank, text_id, cite_attr, dodson, out } => {
            let c = Curriculum::load(&curriculum)?;
            if c.language != "grc" {
                bail!("curriculum language is {}, this command builds Ancient Greek", c.language);
            }
            let orth = colophon_ingest::lang::greek::GreekOrthography;
            let repo = treebank.parent().and_then(|p| p.parent()).unwrap_or(std::path::Path::new("."));
            let info = SourceInfo {
                id: format!("glaux:{text_id}"),
                name: format!("GLAUx annotated corpus (Perseus text), {text_id}"),
                licence: "CC-BY-SA-4.0".into(),
                version: colophon_ingest::lang::pali::git_head(repo).unwrap_or_else(|| "unknown".into()),
                conditions: "Attribution and share-alike: derived items carry CC BY-SA 4.0. Lemmas and morphology are automatic annotations.".into(),
            };
            eprintln!("loading treebank…");
            let corpus = colophon_ingest::treebank::TreebankCorpus::load(&treebank, &text_id, &cite_attr, info, &orth)?;
            eprintln!("building lexicon from {} tokens…", corpus.tokens.len());
            let mut lex = colophon_ingest::lang::greek::GreekLexicon::from_treebank(&corpus.tokens, &dodson, &orth)?;
            let untagged = std::mem::take(&mut lex.token_forms);
            let sources = vec![corpus.info(), lex.info.clone()];
            build(&c, &corpus, &orth, &mut lex.morphology, untagged, sources, "CC-BY-SA-4.0", &out)
        }
        Cmd::Sanskrit { curriculum, target, target_filter, text_id, lexicon_dir, md, out } => {
            use colophon_ingest::conllu::ConlluCorpus;
            let c = Curriculum::load(&curriculum)?;
            if c.language != "san" {
                bail!("curriculum language is {}, this command builds Sanskrit", c.language);
            }
            let orth = colophon_ingest::lang::sanskrit::SanskritOrthography;
            let repo = target.ancestors().find(|p| p.join(".git").exists()).unwrap_or(std::path::Path::new("."));
            let version = colophon_ingest::lang::pali::git_head(repo).unwrap_or_else(|| "unknown".into());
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
            let mut lex = colophon_ingest::lang::sanskrit::SanskritLexicon::from_words(&words, &md)?;
            let untagged = std::mem::take(&mut lex.token_forms);
            let sources = vec![corpus.info(), lex.info.clone()];
            build(&c, &corpus, &orth, &mut lex.morphology, untagged, sources, "CC-BY-NC-SA-4.0", &out)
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
            print!("{}", colophon_ingest::reading::profile(&raw, &orth, &lex.morphology, min));
            Ok(())
        }
        Cmd::Check { language, curriculum, items } => {
            let lang = colophon_ingest::seed::LanguageFile::load(&language)?;
            let c = Curriculum::load(&curriculum)?;
            let (errors, warnings) = colophon_ingest::seed::check_course(&lang, &c, &items);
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
            let lang = colophon_ingest::seed::LanguageFile::load(&language)?;
            let c = Curriculum::load(&curriculum)?;
            if c.language != lang.id {
                bail!("curriculum is for {}, language file is {}", c.language, lang.id);
            }
            std::fs::write(&out, colophon_ingest::seed::seed_sql(&lang, &c, &items)?)?;
            eprintln!("wrote {}", out.display());
            Ok(())
        }
    }
}

static READING_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn pali(curriculum: PathBuf, suttacentral: PathBuf, collection: String, dpd: PathBuf, out: PathBuf) -> Result<()> {
    let c = Curriculum::load(&curriculum)?;
    if c.language != "pli" {
        bail!("curriculum language is {}, this command builds Pāli", c.language);
    }
    let orth = PaliOrthography;
    eprintln!("loading corpus…");
    let corpus = BilaraCorpus::load(&suttacentral, &collection, &orth)?;
    eprintln!("loading DPD…");
    let mut dpd = DpdLexicon::load(&dpd, &orth)?;

    let untagged = std::mem::take(&mut dpd.enclitic_forms);
    let sources = vec![corpus.info(), dpd.info.clone()];
    build(&c, &corpus, &orth, &mut dpd.morphology, untagged, sources, "CC-BY-NC-SA-4.0", &out)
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
) -> Result<()> {
    // Index the corpus vocabulary plus every form of every lemma a curriculum slot could use,
    // so generated forms can be re-analysed against the whole lexicon.
    // Reviewed gloss overrides from the curriculum file, by citation form.
    for l in morphology.lemmas.iter_mut() {
        if let Some(g) = c.glosses.get(&l.citation) {
            l.glosses = vec![g.clone()];
        }
    }
    let mut vocab_set = vocabulary(corpus, orth);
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
    let vocab = vocab::select(c, morph, &stats);
    if READING_ONLY.load(std::sync::atomic::Ordering::Relaxed) {
        std::fs::create_dir_all(out)?;
        if let Some(r) = colophon_ingest::reading::build(c, corpus, orth, morph, &stats, &vocab) {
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
    output::write_items(out, &all)?;
    output::write_vocab(out, &vocab, morph, &stats)?;
    let readings = colophon_ingest::reading::build(c, corpus, orth, morph, &stats, &vocab);
    let mut intros = colophon_ingest::intro::lesson_intros(c, morph, &stats, &vocab);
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
