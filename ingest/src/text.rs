//! Corpus and orthography interfaces.

use crate::model::{Segment, SourceInfo};

/// A source text, already split into segments with stable ids.
pub trait Corpus {
    fn info(&self) -> SourceInfo;
    /// Segments in canonical order, text normalised by the language's orthography.
    fn segments(&self) -> &[Segment];
}

/// Language-specific spelling rules. All text (corpus, lexicon, generated output and,
/// later, learner answers) passes through the same `normalise`, so comparisons are exact.
pub trait Orthography {
    /// Unicode NFC, case folding and spelling-variant unification.
    fn normalise(&self, s: &str) -> String;
    /// Split normalised text into word tokens, dropping punctuation.
    fn tokenise(&self, s: &str) -> Vec<String>;
    /// Candidate underlying forms for a token the lexicon doesn't know, e.g. undoing
    /// quotation sandhi. Tried in order; the first that the lexicon knows wins.
    fn unsandhi(&self, token: &str) -> Vec<String>;
    /// A generated sentence from its words in order, as learners see it. Default: words
    /// joined by spaces, capitalised, with a full stop. Scripts written without spaces
    /// between words (Chinese, Tibetan) override this.
    fn sentence(&self, words: &[String]) -> String {
        format!("{}.", crate::english::capitalise(&self.join_words(words)))
    }
    /// Words written as a phrase (no capital or punctuation). Default: joined by spaces.
    fn join_words(&self, words: &[String]) -> String {
        words.join(" ")
    }
}
