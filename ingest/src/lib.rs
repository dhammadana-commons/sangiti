//! Colophon ingestion engine.
//!
//! Pipeline: a language adapter loads a corpus and a lexicon into the neutral model
//! (`model`, `text`, `morph`); `freq` lemmatises the corpus; `vocab` picks each lesson's
//! words; `generate` fills curriculum templates and verifies every form; `output` writes
//! items, a review spreadsheet and a report; `reading` picks real passages the learner
//! can read at each stage and measures coverage of the target text. Only `lang/` knows about a specific language.

pub mod conllu;
pub mod curriculum;
pub mod english;
pub mod freq;
pub mod generate;
pub mod intro;
pub mod lang;
pub mod model;
pub mod morph;
pub mod output;
pub mod reading;
pub mod seed;
pub mod tei;
pub mod text;
pub mod treebank;
pub mod vocab;
