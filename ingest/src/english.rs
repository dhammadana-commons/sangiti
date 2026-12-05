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

/// English personal pronoun for a person, case and number ("1st", "acc", plural -> "us").
pub fn personal_pronoun(person: &str, case: &str, plural: bool) -> String {
    let object = case != "nom" && case != "voc";
    match (person, plural, object) {
        ("1st", false, false) => "I",
        ("1st", false, true) => "me",
        ("1st", true, false) => "we",
        ("1st", true, true) => "us",
        ("2nd", false, _) => "you",
        ("2nd", true, _) => "you all",
        (_, false, false) => "he",
        (_, false, true) => "him",
        (_, true, false) => "they",
        (_, true, true) => "them",
    }
    .to_string()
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

/// Irregular English verbs: (base, past, past participle).
const IRREGULAR_VERBS: &[(&str, &str, &str)] = &[
    ("be", "was", "been"), ("have", "had", "had"), ("do", "did", "done"), ("go", "went", "gone"),
    ("come", "came", "come"), ("become", "became", "become"), ("see", "saw", "seen"), ("say", "said", "said"),
    ("speak", "spoke", "spoken"), ("tell", "told", "told"), ("give", "gave", "given"), ("take", "took", "taken"),
    ("make", "made", "made"), ("know", "knew", "known"), ("think", "thought", "thought"), ("hear", "heard", "heard"),
    ("sit", "sat", "sat"), ("stand", "stood", "stood"), ("lie", "lay", "lain"), ("eat", "ate", "eaten"),
    ("drink", "drank", "drunk"), ("get", "got", "got"), ("find", "found", "found"), ("leave", "left", "left"),
    ("bring", "brought", "brought"), ("buy", "bought", "bought"), ("teach", "taught", "taught"), ("seek", "sought", "sought"),
    ("fight", "fought", "fought"), ("catch", "caught", "caught"), ("feel", "felt", "felt"), ("keep", "kept", "kept"),
    ("sleep", "slept", "slept"), ("weep", "wept", "wept"), ("dwell", "dwelt", "dwelt"), ("mean", "meant", "meant"),
    ("send", "sent", "sent"), ("spend", "spent", "spent"), ("build", "built", "built"), ("lose", "lost", "lost"),
    ("hold", "held", "held"), ("rise", "rose", "risen"), ("arise", "arose", "arisen"), ("fall", "fell", "fallen"),
    ("run", "ran", "run"), ("win", "won", "won"), ("begin", "began", "begun"), ("swim", "swam", "swum"),
    ("sing", "sang", "sung"), ("ring", "rang", "rung"), ("drive", "drove", "driven"), ("ride", "rode", "ridden"),
    ("write", "wrote", "written"), ("bite", "bit", "bitten"), ("hide", "hid", "hidden"), ("forget", "forgot", "forgotten"),
    ("forgive", "forgave", "forgiven"), ("give up", "gave up", "given up"), ("put", "put", "put"), ("cut", "cut", "cut"),
    ("hit", "hit", "hit"), ("shut", "shut", "shut"), ("let", "let", "let"), ("set", "set", "set"), ("cast", "cast", "cast"),
    ("burst", "burst", "burst"), ("spread", "spread", "spread"), ("read", "read", "read"), ("lead", "led", "led"),
    ("feed", "fed", "fed"), ("meet", "met", "met"), ("bear", "bore", "borne"), ("wear", "wore", "worn"),
    ("tear", "tore", "torn"), ("swear", "swore", "sworn"), ("break", "broke", "broken"), ("choose", "chose", "chosen"),
    ("freeze", "froze", "frozen"), ("steal", "stole", "stolen"), ("wake", "woke", "woken"), ("shake", "shook", "shaken"),
    ("grow", "grew", "grown"), ("throw", "threw", "thrown"), ("blow", "blew", "blown"), ("draw", "drew", "drawn"),
    ("fly", "flew", "flown"), ("show", "showed", "shown"), ("sow", "sowed", "sown"), ("slay", "slew", "slain"),
    ("strike", "struck", "struck"), ("stick", "stuck", "stuck"), ("hang", "hung", "hung"), ("dig", "dug", "dug"),
    ("shine", "shone", "shone"), ("shoot", "shot", "shot"), ("sell", "sold", "sold"), ("understand", "understood", "understood"),
    ("undertake", "undertook", "undertaken"), ("overcome", "overcame", "overcome"), ("withstand", "withstood", "withstood"),
    ("mistake", "mistook", "mistaken"), ("forsake", "forsook", "forsaken"), ("light", "lit", "lit"), ("lend", "lent", "lent"),
    ("bend", "bent", "bent"), ("bind", "bound", "bound"), ("grind", "ground", "ground"), ("wind", "wound", "wound"),
    ("bleed", "bled", "bled"), ("breed", "bred", "bred"), ("flee", "fled", "fled"), ("slide", "slid", "slid"),
    ("spit", "spat", "spat"), ("split", "split", "split"), ("quit", "quit", "quit"), ("bet", "bet", "bet"),
    ("strive", "strove", "striven"), ("thrive", "thrived", "thrived"), ("tread", "trod", "trodden"), ("sink", "sank", "sunk"),
    ("shrink", "shrank", "shrunk"), ("stink", "stank", "stunk"), ("spring", "sprang", "sprung"), ("cling", "clung", "clung"),
    ("fling", "flung", "flung"), ("sting", "stung", "stung"), ("swing", "swung", "swung"), ("wring", "wrung", "wrung"),
    ("pay", "paid", "paid"), ("lay", "laid", "laid"), ("can", "could", "been able"), ("abide", "abode", "abided"),
    ("behold", "beheld", "beheld"), ("uphold", "upheld", "upheld"), ("foresee", "foresaw", "foreseen"),
];

/// Short verbs whose final consonant doubles before -ed / -ing (stop, stopped, stopping).
const DOUBLING: &[&str] = &[
    "stop", "beg", "rob", "plan", "drop", "step", "admit", "commit", "permit", "omit", "regret", "prefer", "refer",
    "occur", "travel", "control", "pat", "rub", "nod", "hug", "shop", "trap", "wrap", "slip", "grip", "ship", "tap",
    "sit", "run", "get", "put", "cut", "hit", "shut", "let", "set", "begin", "swim", "win", "dig", "forget", "spit",
    "split", "quit", "bet", "fan", "skip", "chop", "stir", "blur", "star", "scar",
];

fn split_first(gloss: &str) -> (&str, &str) {
    match gloss.split_once(' ') {
        Some((a, b)) => (a, b),
        None => (gloss, ""),
    }
}

fn join(first: String, rest: &str) -> String {
    if rest.is_empty() { first } else { format!("{first} {rest}") }
}

fn irregular(base: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    IRREGULAR_VERBS.iter().find(|(b, _, _)| *b == base)
}

fn regular_past(w: &str) -> String {
    let vowel = |c: char| "aeiou".contains(c);
    if DOUBLING.contains(&w) {
        format!("{w}{}ed", w.chars().last().unwrap())
    } else if w.ends_with('e') {
        format!("{w}d")
    } else if w.len() > 1 && w.ends_with('y') && !vowel(w.chars().rev().nth(1).unwrap()) {
        format!("{}ied", &w[..w.len() - 1])
    } else {
        format!("{w}ed")
    }
}

/// Past tense of a base-form gloss ("go forth" -> "went forth"); `plural` matters only for "be".
pub fn past(base: &str, plural: bool) -> String {
    if base == "be" || base.starts_with("be ") {
        let (_, rest) = split_first(base);
        return join(if plural { "were".into() } else { "was".into() }, rest);
    }
    if let Some((_, p, _)) = IRREGULAR_VERBS.iter().find(|(b, _, _)| *b == base) {
        return p.to_string();
    }
    let (w, rest) = split_first(base);
    join(irregular(w).map(|v| v.1.to_string()).unwrap_or_else(|| regular_past(w)), rest)
}

/// Past participle of a base-form gloss ("see" -> "seen", "give up" -> "given up").
pub fn past_participle(base: &str) -> String {
    if let Some((_, _, pp)) = IRREGULAR_VERBS.iter().find(|(b, _, _)| *b == base) {
        return pp.to_string();
    }
    let (w, rest) = split_first(base);
    join(irregular(w).map(|v| v.2.to_string()).unwrap_or_else(|| regular_past(w)), rest)
}

/// -ing form of a base-form gloss ("sit down" -> "sitting down").
pub fn present_participle(base: &str) -> String {
    let (w, rest) = split_first(base);
    let ing = if w == "be" || w == "see" || w == "flee" || w == "agree" {
        format!("{w}ing")
    } else if let Some(s) = w.strip_suffix("ie") {
        format!("{s}ying")
    } else if DOUBLING.contains(&w) {
        format!("{w}{}ing", w.chars().last().unwrap())
    } else if w.len() > 2 && w.ends_with('e') && !w.ends_with("ee") && !w.ends_with("ye") && !w.ends_with("oe") {
        format!("{}ing", &w[..w.len() - 1])
    } else {
        format!("{w}ing")
    };
    join(ing, rest)
}

/// English for a verb gloss (base form) in the given Pāli/Sanskrit-style features. Returns
/// the canonical rendering first, then accepted alternatives. Finite present forms keep the
/// old person/number agreement; other tenses, moods and non-finite forms (`form` = abs, inf,
/// ger, prp, pp, ptp) get their usual English equivalents.
pub fn render_verb(base: &str, f: &crate::model::Features) -> Vec<String> {
    let plural = f.get("number").map(|n| n == "pl").unwrap_or(false);
    let person = f.get("person").map(String::as_str).unwrap_or("3rd");
    if let Some(form) = f.get("form") {
        return match form.as_str() {
            "abs" => vec![format!("having {}", past_participle(base)), format!("after {}", present_participle(base))],
            "inf" | "ger" => vec![format!("to {base}")],
            "prp" => vec![present_participle(base), format!("while {}", present_participle(base))],
            "pp" => vec![past_participle(base)],
            "ptp" => vec![format!("to be {}", past_participle(base)), format!("should be {}", past_participle(base))],
            _ => vec![base.to_string()],
        };
    }
    let present = || match (person, plural) {
        ("1st", false) => first_singular(base),
        (_, true) | ("2nd", _) => plural_present(base),
        _ => third_singular(base),
    };
    // Mood wins over tense where a language tags both (Sanskrit: tense=pres, mood=opt).
    let modal = match f.get("mood").map(String::as_str) {
        Some(m @ ("opt" | "imp")) => Some(m),
        _ => f.get("tense").map(String::as_str),
    };
    match modal {
        Some("fut") => vec![format!("will {base}"), format!("shall {base}")],
        Some("opt") => vec![format!("should {base}"), format!("would {base}"), format!("may {base}"), format!("might {base}")],
        // A command with no person marked (Tibetan): addressed to "you".
        Some("imp") if !f.contains_key("person") => vec![base.to_string()],
        Some("imp") => match (person, plural) {
            ("2nd", _) => vec![base.to_string()],
            ("1st", false) => vec![format!("let me {base}")],
            ("1st", true) => vec![format!("let us {base}")],
            (_, false) => vec![format!("let him {base}"), format!("let her {base}")],
            (_, true) => vec![format!("let them {base}")],
        },
        Some("aor") | Some("imperf") | Some("perf") | Some("past") => vec![past(base, plural || person == "2nd")],
        _ => vec![present()],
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
        assert_eq!(past("go", false), "went");
        assert_eq!(past("give up", false), "gave up");
        assert_eq!(past("live", false), "lived");
        assert_eq!(past("be", true), "were");
        assert_eq!(past_participle("see"), "seen");
        assert_eq!(past_participle("sit down"), "sat down");
        assert_eq!(present_participle("sit down"), "sitting down");
        assert_eq!(present_participle("live"), "living");
        assert_eq!(present_participle("lie down"), "lying down");
        assert_eq!(present_participle("see"), "seeing");
    }
}
