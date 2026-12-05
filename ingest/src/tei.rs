//! TEI-encoded texts with CTS citation divisions (Perseus, First1KGreek, Open Greek and
//! Latin, …): every `<div type="textpart">` with the leaf subtype becomes one segment, id
//! from its CTS reference. Notes, apparatus and headings are dropped.

use crate::model::{Segment, SourceInfo};
use crate::text::{Corpus, Orthography};
use anyhow::{bail, Context, Result};
use regex::Regex;
use std::fs;
use std::path::Path;

pub struct TeiCorpus {
    segments: Vec<Segment>,
    info: SourceInfo,
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=\"");
    let i = tag.find(&key)? + key.len();
    tag[i..].split('"').next()
}

impl TeiCorpus {
    /// `leaf` is the subtype of the smallest citation unit, e.g. "section" or "line".
    pub fn load(path: &Path, text_id: &str, leaf: &str, info: SourceInfo, orth: &dyn Orthography) -> Result<Self> {
        let xml = fs::read_to_string(path).with_context(|| format!("reading {} (must be UTF-8 TEI XML)", path.display()))?;
        let body = xml.split_once("<body").map(|(_, b)| b).context("no <body> in TEI file")?;
        let open = Regex::new(r#"<div\b[^>]*>"#)?;
        let drop = Regex::new(r#"(?s)<(note|head|bibl|del|app|rdg|foreign_note)\b.*?</(note|head|bibl|del|app|rdg|foreign_note)>"#)?;
        let tags = Regex::new(r"<[^>]+>")?;
        let entity = |s: &str| s.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'");
        let mut segments = Vec::new();
        let mut path_ns: Vec<(String, String)> = Vec::new(); // (subtype, n) of enclosing divs
        let mut pos = 0;
        // Walk div open/close tags in order, tracking the citation path.
        let close = Regex::new(r"</div>")?;
        loop {
            let o = open.find_at(body, pos);
            let c = close.find_at(body, pos);
            match (o, c) {
                (Some(o), c) if c.map(|c| o.start() < c.start()).unwrap_or(true) => {
                    let tag = o.as_str();
                    let subtype = attr(tag, "subtype").unwrap_or("").to_string();
                    let n = attr(tag, "n").unwrap_or("").to_string();
                    pos = o.end();
                    if subtype == leaf {
                        let end = body[pos..].find("</div>").context("unclosed leaf div")? + pos;
                        let inner = drop.replace_all(&body[pos..end], " ");
                        let text = entity(&tags.replace_all(&inner, " "));
                        let mut cite: Vec<&str> = path_ns.iter().map(|(_, n)| n.as_str()).filter(|n| !n.is_empty()).collect();
                        cite.push(&n);
                        let text = orth.normalise(&text);
                        if !text.trim().is_empty() {
                            segments.push(Segment { text_id: text_id.to_string(), segment_id: format!("{text_id}:{}", cite.join(".")), text, display: None });
                        }
                        pos = end + "</div>".len();
                    } else {
                        path_ns.push((subtype, n));
                    }
                }
                (_, Some(c)) => {
                    path_ns.pop();
                    pos = c.end();
                }
                (_, None) => break,
            }
        }
        if segments.is_empty() {
            bail!("no <div subtype=\"{leaf}\"> segments in {}", path.display());
        }
        Ok(Self { segments, info })
    }
}

impl Corpus for TeiCorpus {
    fn info(&self) -> SourceInfo {
        self.info.clone()
    }
    fn segments(&self) -> &[Segment] {
        &self.segments
    }
}
