//! Minimal English morphology for rendering glosses in sentences.
//!
//! Dictionary glosses give nouns in the singular and verbs in the third person singular
//! ("goes"). Sentences need plurals ("men") and plural verbs ("go"). These rules are
//! deliberately small; anything they get wrong is visible in review.

const IRREGULAR_PLURALS: &[(&str, &str)] = &[
    ("man", "men"), ("woman", "women"), ("person", "people"), ("child", "children"),
    ("foot", "feet"), ("tooth", "teeth"), ("mouse", "mice"), ("goose", "geese"),
    ("ox", "oxen"), ("deer", "deer"), ("sheep", "sheep"), ("fish", "fish"),
    ("life", "lives"), ("wife", "wives"), ("knife", "knives"), ("leaf", "leaves"),
    ("thief", "thieves"), ("self", "selves"), ("wolf", "wolves"), ("calf", "calves"),
];

fn pluralise_word(w: &str) -> String {
    if let Some((_, p)) = IRREGULAR_PLURALS.iter().find(|(s, _)| *s == w) {
        return p.to_string();
    }
    let vowel = |c: char| "aeiou".contains(c);
    if w.ends_with('s') || w.ends_with('x') || w.ends_with('z') || w.ends_with("ch") || w.ends_with("sh") {
        format!("{w}es")
    } else if w.ends_with('y') && w.len() > 1 && !vowel(w.chars().rev().nth(1).unwrap()) {
        format!("{}ies", &w[..w.len() - 1])
    } else {
        format!("{w}s")
    }
}

/// Plural of a noun phrase gloss: pluralise the head (the word before " of ", else the last word).
pub fn plural_noun(gloss: &str) -> String {
    let words: Vec<&str> = gloss.split_whitespace().collect();
    if words.is_empty() {
        return String::new();
    }
    let head = words.iter().position(|w| *w == "of").map(|i| i.saturating_sub(1)).unwrap_or(words.len() - 1);
    words
        .iter()
        .enumerate()
        .map(|(i, w)| if i == head { pluralise_word(w) } else { w.to_string() })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Third-person-singular verb gloss ("goes forth") to plural ("go forth"): inflect the first word.
pub fn plural_verb(gloss: &str) -> String {
    let mut words: Vec<String> = gloss.split_whitespace().map(str::to_string).collect();
    if let Some(w) = words.first_mut() {
        *w = match w.as_str() {
            "is" => "are".into(),
            "has" => "have".into(),
            "does" => "do".into(),
            "goes" => "go".into(),
            s if s.len() <= 4 && s.ends_with("ies") => s[..s.len() - 1].to_string(), // dies, lies, ties
            s if s.ends_with("ies") => format!("{}y", &s[..s.len() - 3]),
            s if ["sses", "shes", "ches", "xes", "zes", "oes"].iter().any(|e| s.ends_with(e)) => s[..s.len() - 2].to_string(),
            s if s.ends_with('s') && !s.ends_with("ss") => s[..s.len() - 1].to_string(),
            s => s.to_string(),
        };
    }
    words.join(" ")
}

/// Dictionary 3sg verb gloss ("goes forth", "is") to its base form ("go forth", "be"),
/// or None when the gloss isn't shaped like a 3sg finite verb.
pub fn base_form(gloss: &str) -> Option<String> {
    let first = gloss.split_whitespace().next()?;
    if first == "is" {
        return Some(std::iter::once("be").chain(gloss.split_whitespace().skip(1)).collect::<Vec<_>>().join(" "));
    }
    (first == "has" || is_finite_3sg(gloss)).then(|| plural_verb(gloss))
}

/// Present-tense plural of a base-form verb gloss: only "be" changes ("be said" -> "are said").
pub fn plural_present(base: &str) -> String {
    match base.split_once(' ') {
        Some(("be", rest)) => format!("are {rest}"),
        None if base == "be" => "are".into(),
        _ => base.to_string(),
    }
}

/// First person singular present of a base-form gloss: only "be" changes ("am").
pub fn first_singular(base: &str) -> String {
    match base.split_once(' ') {
        Some(("be", rest)) => format!("am {rest}"),
        None if base == "be" => "am".into(),
        _ => base.to_string(),
    }
}

/// English subject pronouns for a person and number, preferred first.
pub fn subject_pronouns(person: &str, plural: bool) -> Vec<&'static str> {
    match (person, plural) {
        ("1st", false) => vec!["I"],
        ("1st", true) => vec!["we"],
        // "you all" keeps the plural apart in English→target prompts; plain "you" is
        // still accepted when translating into English.
        ("2nd", false) => vec!["you"],
        ("2nd", true) => vec!["you all", "you"],
        (_, false) => vec!["he", "she", "it"],
        (_, true) => vec!["they"],
    }
}

/// Base-form verb gloss ("go forth") to third person singular ("goes forth"): inflect the first word.
pub fn third_singular(gloss: &str) -> String {
    let mut words: Vec<String> = gloss.split_whitespace().map(str::to_string).collect();
    if let Some(w) = words.first_mut() {
        let vowel = |c: char| "aeiou".contains(c);
        *w = match w.as_str() {
            "be" => "is".into(),
            "have" => "has".into(),
            "do" => "does".into(),
            "go" => "goes".into(),
            s if ["s", "x", "z", "ch", "sh"].iter().any(|e| s.ends_with(e)) => format!("{s}es"),
            s if s.len() > 1 && s.ends_with('y') && !vowel(s.chars().rev().nth(1).unwrap()) => format!("{}ies", &s[..s.len() - 1]),
            s => format!("{s}s"),
        };
    }
    words.join(" ")
}

/// True when a verb gloss looks like a third-person-singular finite verb we can inflect.
pub fn is_finite_3sg(gloss: &str) -> bool {
    let first = gloss.split_whitespace().next().unwrap_or("");
    first.ends_with('s') && !first.ends_with("ss") && first.len() > 2
}

/// Verbs whose Pāli accusative is not an English direct object: the preposition English
/// needs before it (gacchati + acc = "goes to"). Matched on the gloss's first word.
const OBJECT_PREPOSITIONS: &[(&str, &str)] = &[
    ("goes", "to"), ("go", "to"), ("comes", "to"), ("come", "to"), ("returns", "to"), ("return", "to"),
    ("walks", "to"), ("walk", "to"), ("runs", "to"), ("run", "to"), ("travels", "to"), ("travel", "to"),
    ("appears", "in"), ("appear", "in"), ("arises", "in"), ("arise", "in"), ("lives", "in"), ("live", "in"),
    ("dwells", "in"), ("dwell", "in"), ("thinks", "of"), ("think", "of"), ("wishes", "for"), ("wish", "for"),
    ("longs", "for"), ("long", "for"), ("hopes", "for"), ("hope", "for"), ("listens", "to"), ("listen", "to"),
];

/// Preposition to put between a verb gloss and its object, if English needs one.
pub fn object_preposition(verb_gloss: &str) -> Option<&'static str> {
    let first = verb_gloss.split_whitespace().next()?;
    OBJECT_PREPOSITIONS.iter().find(|(v, _)| *v == first).map(|(_, p)| *p)
}

pub fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals() {
        assert_eq!(plural_noun("man"), "men");
        assert_eq!(plural_noun("monk"), "monks");
        assert_eq!(plural_noun("son of a good family"), "sons of a good family");
        assert_eq!(plural_noun("body"), "bodies");
        assert_eq!(plural_noun("way"), "ways");
        assert_eq!(plural_verb("goes"), "go");
        assert_eq!(plural_verb("teaches"), "teach");
        assert_eq!(plural_verb("carries"), "carry");
        assert_eq!(plural_verb("dies"), "die");
        assert_eq!(plural_verb("lives"), "live");
        assert_eq!(plural_verb("goes forth"), "go forth");
        assert_eq!(plural_verb("is"), "are");
        for b in ["go", "teach", "carry", "die", "live", "go forth", "say", "abandon"] {
            assert_eq!(plural_verb(&third_singular(b)), b);
            assert_eq!(third_singular("be"), "is");
        }
    }
}
