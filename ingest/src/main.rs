use anyhow::{bail, Result};
use clap::{Parser, Subcommand};
use colophon_ingest::curriculum::Curriculum;
use colophon_ingest::freq::{analyse_corpus, vocabulary};
use colophon_ingest::generate::Generator;
use colophon_ingest::lang::pali::{BilaraCorpus, DpdLexicon, PaliOrthography};
use colophon_ingest::morph::Morphology;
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
    },
}

fn main() -> Result<()> {
    let Cmd::Pali { curriculum, suttacentral, collection, dpd, out } = Cli::parse().cmd;
    let c = Curriculum::load(&curriculum)?;
    if c.language != "pli" {
        bail!("curriculum language is {}, this command builds Pāli", c.language);
    }
    let orth = PaliOrthography;
    eprintln!("loading corpus…");
    let corpus = BilaraCorpus::load(&suttacentral, &collection, &orth)?;
    eprintln!("loading DPD…");
    let mut dpd = DpdLexicon::load(&dpd, &orth)?;

    // Index the corpus vocabulary plus every form of every lemma a curriculum slot could use,
    // so generated forms can be re-analysed against the whole lexicon.
    let mut vocab_set = vocabulary(&corpus, &orth);
    let classes: HashSet<&String> = c.lesson.iter().flat_map(|l| l.vocab.iter().flat_map(|v| v.classes.iter())).collect();
    let extra: Vec<String> = {
        let m = &dpd.morphology;
        (0..m.lemmas().len()).filter(|&i| classes.contains(&m.lemmas()[i].class)).flat_map(|i| m.paradigm(i).into_iter().map(|(f, _)| f)).collect()
    };
    vocab_set.extend(extra);
    dpd.morphology.build_index(&vocab_set);
    for (form, lemma) in std::mem::take(&mut dpd.enclitic_forms) {
        if vocab_set.contains(&form) {
            dpd.morphology.add_untagged(form, lemma);
        }
    }
    let morph = &dpd.morphology;

    eprintln!("analysing {} segments…", corpus.segments().len());
    let stats = analyse_corpus(&corpus, &orth, morph);
    let vocab = vocab::select(&c, morph, &stats);

    let sources = vec![corpus.info(), dpd.info.clone()];
    let gen = Generator {
        curriculum: &c,
        morph,
        stats: &stats,
        sources: sources.iter().map(|s| format!("{}@{}", s.id, &s.version[..s.version.len().min(12)])).collect(),
        licence: "CC-BY-NC-SA-4.0".into(),
        target_lang: "pli".into(),
        ending_cache: Default::default(),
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

    std::fs::create_dir_all(&out)?;
    output::write_items(&out, &all)?;
    output::write_vocab(&out, &vocab, morph, &stats)?;
    output::write_frequency(&out, morph, &stats, 2000)?;
    output::write_report(&out, &c.title, &c.sequence_credit, &sources, &stats, corpus.segments().len(), &summaries, &vocab, morph)?;
    eprintln!("wrote {}", out.display());
    Ok(())
}
