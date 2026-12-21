//! Readable descriptions of morphology codes.
//!
//! - OSHB codes (Hebrew and Aramaic), e.g. `HR/Ncfsa`, `HVqp3ms`
//!   (openscriptures.github.io/morphhb/parsing/HebrewMorphologyCodes.html).
//! - Robinson-style Greek codes as used by STEPBible TAGNT, e.g. `N-DSF`,
//!   `V-IAI-3S`, `V-2AAP-NSM`.
//!
//! Written from the published code tables. An unknown letter is shown as
//! `?x` rather than guessed, so a gap in these tables is visible.

/// A STEPBible lexicon part-of-speech code (`H:N-M`, `G:V`, `N:N--L`,
/// `A:N-F`) in words. Unknown parts are shown raw, not guessed.
pub fn stepbible_pos(code: &str) -> String {
    let (lang, rest) = code.split_once(':').unwrap_or(("", code));
    let lang = match lang {
        "H" => "Hebrew",
        "A" => "Aramaic",
        "G" => "Greek",
        "N" => "Name",
        _ => "",
    };
    let mut parts = rest.split('-');
    let pos = match parts.next().unwrap_or("") {
        "N" => "noun",
        "V" => "verb",
        "A" => "adjective",
        "ADV" | "Adv" => "adverb",
        "CONJ" | "Conj" => "conjunction",
        "PREP" | "Prep" => "preposition",
        "PRT" | "Prt" => "particle",
        "COND" => "conditional particle",
        "INJ" | "Intj" => "interjection",
        "Intg" => "interrogative",
        "T" => "article",
        "D" | "DemP" => "demonstrative pronoun",
        "P" | "PerP" => "personal pronoun",
        "R" | "RelP" => "relative pronoun",
        "I" | "IntP" => "interrogative pronoun",
        "" => "",
        _ => return code.to_string(),
    };
    let mut words: Vec<String> = Vec::new();
    for p in parts {
        // PRI, LI, NUI and the like: indeclinable forms
        if p.len() > 1 && p.ends_with('I') {
            words.push("indeclinable".into());
            continue;
        }
        for (i, c) in p.chars().enumerate() {
            let w = match (c, p.len()) {
                ('M', _) => "masculine",
                ('F', _) => "feminine",
                ('N', 1) => "neuter",
                ('P', _) => "person",
                ('L', _) => "place",
                ('T', _) => "title",
                ('G', _) if i > 0 => "group",
                _ => {
                    words.push(p.to_string());
                    break;
                }
            };
            words.push(w.into());
        }
    }
    let mut out = [lang, pos].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ");
    if !words.is_empty() {
        out.push_str(&format!(" ({})", words.join(", ")));
    }
    out
}

/// Describe a code from a layer whose id names the scheme
/// (`morph.oshb`, `morph.tagnt`). `None` if the scheme is unknown.
pub fn describe(layer: &str, code: &str) -> Option<String> {
    match layer {
        "morph.oshb" => Some(oshb(code)),
        "morph.tagnt" | "morph.robinson" => Some(greek(code)),
        _ => None,
    }
}

fn unknown(c: char) -> String {
    format!("?{c}")
}

fn person(c: char) -> String {
    match c {
        '1' => "1st person".into(),
        '2' => "2nd person".into(),
        '3' => "3rd person".into(),
        c => unknown(c),
    }
}

fn heb_gender(c: char) -> String {
    match c {
        'm' => "masculine".into(),
        'f' => "feminine".into(),
        'b' => "both genders".into(),
        'c' => "common".into(),
        c => unknown(c),
    }
}

fn heb_number(c: char) -> String {
    match c {
        's' => "singular".into(),
        'p' => "plural".into(),
        'd' => "dual".into(),
        c => unknown(c),
    }
}

fn heb_state(c: char) -> String {
    match c {
        'a' => "absolute".into(),
        'c' => "construct".into(),
        'd' => "determined".into(),
        c => unknown(c),
    }
}

/// Append person/gender/number/state letters, skipping `x` (not applicable).
fn pgns(out: &mut Vec<String>, rest: &[char], kinds: &[fn(char) -> String]) {
    for (c, f) in rest.iter().zip(kinds) {
        if *c != 'x' {
            out.push(f(*c));
        }
    }
    for c in rest.iter().skip(kinds.len()) {
        out.push(unknown(*c));
    }
}

fn heb_stem(c: char, aramaic: bool) -> String {
    let s = if aramaic {
        match c {
            'q' => "Peal",
            'Q' => "Peil",
            'u' => "Hithpeel",
            'p' => "Pael",
            'P' => "Ithpaal",
            'M' => "Hithpaal",
            'a' => "Aphel",
            'h' => "Haphel",
            's' => "Saphel",
            'e' => "Shaphel",
            'H' => "Hophal",
            'i' => "Ithpeel",
            't' => "Hishtaphel",
            'v' => "Ishtaphal",
            'w' => "Hithaphel",
            'o' => "Polel",
            'z' => "Ithpoel",
            'r' => "Hithpolel",
            'f' => "Hithpalpel",
            'b' => "Hephal",
            'c' => "Tiphel",
            'm' => "Poel",
            'l' => "Palpel",
            'L' => "Ithpalpel",
            'O' => "Ithpolel",
            'G' => "Ittaphal",
            _ => return unknown(c),
        }
    } else {
        match c {
            'q' => "Qal",
            'N' => "Niphal",
            'p' => "Piel",
            'P' => "Pual",
            'h' => "Hiphil",
            'H' => "Hophal",
            't' => "Hithpael",
            'o' => "Polel",
            'O' => "Polal",
            'r' => "Hithpolel",
            'm' => "Poel",
            'M' => "Poal",
            'k' => "Palel",
            'K' => "Pulal",
            'Q' => "Qal passive",
            'l' => "Pilpel",
            'L' => "Polpal",
            'f' => "Hithpalpel",
            'D' => "Nithpael",
            'j' => "Pealal",
            'i' => "Pilel",
            'u' => "Hothpaal",
            'c' => "Tiphil",
            'v' => "Hishtaphel",
            'w' => "Nithpalel",
            'y' => "Nithpoel",
            'z' => "Hithpoel",
            _ => return unknown(c),
        }
    };
    s.into()
}

fn heb_conj(c: char) -> &'static str {
    match c {
        'p' => "perfect",
        'q' => "sequential perfect",
        'i' => "imperfect",
        'w' => "sequential imperfect",
        'h' => "cohortative",
        'j' => "jussive",
        'v' => "imperative",
        'r' => "participle active",
        's' => "participle passive",
        'a' => "infinitive absolute",
        'c' => "infinitive construct",
        _ => "",
    }
}

fn oshb_segment(seg: &str, aramaic: bool) -> String {
    let c: Vec<char> = seg.chars().collect();
    let Some(&pos) = c.first() else { return String::new() };
    let rest = &c[1..];
    let mut out: Vec<String> = Vec::new();
    match pos {
        'A' => {
            out.push(
                match rest.first() {
                    Some('a') => "adjective",
                    Some('c') => "cardinal number",
                    Some('g') => "gentilic adjective",
                    Some('o') => "ordinal number",
                    _ => "adjective",
                }
                .into(),
            );
            pgns(&mut out, rest.get(1..).unwrap_or(&[]), &[heb_gender, heb_number, heb_state]);
        }
        'C' => out.push("conjunction".into()),
        'D' => out.push("adverb".into()),
        'N' => {
            match rest.first() {
                Some('p') => {
                    out.push("proper noun".into());
                    // proper nouns: optional m/f gender or l (location)
                    for &x in rest.get(1..).unwrap_or(&[]) {
                        out.push(match x {
                            'm' => "person (male)".into(),
                            'f' => "person (female)".into(),
                            'l' => "place".into(),
                            't' => "title".into(),
                            'x' => continue,
                            x => unknown(x),
                        });
                    }
                }
                Some(t) => {
                    out.push(
                        match t {
                            'c' => "noun",
                            'g' => "gentilic noun",
                            _ => "noun",
                        }
                        .into(),
                    );
                    pgns(&mut out, rest.get(1..).unwrap_or(&[]), &[heb_gender, heb_number, heb_state]);
                }
                None => out.push("noun".into()),
            }
        }
        'P' => {
            out.push(
                match rest.first() {
                    Some('d') => "demonstrative pronoun",
                    Some('f') => "indefinite pronoun",
                    Some('i') => "interrogative pronoun",
                    Some('p') => "personal pronoun",
                    Some('r') => "relative pronoun",
                    _ => "pronoun",
                }
                .into(),
            );
            pgns(&mut out, rest.get(1..).unwrap_or(&[]), &[person, heb_gender, heb_number]);
        }
        'R' => out.push(if rest.first() == Some(&'d') { "preposition with article".into() } else { "preposition".into() }),
        'S' => {
            out.push(
                match rest.first() {
                    Some('d') => "directional he",
                    Some('h') => "paragogic he",
                    Some('n') => "paragogic nun",
                    Some('p') => "pronominal suffix",
                    _ => "suffix",
                }
                .into(),
            );
            pgns(&mut out, rest.get(1..).unwrap_or(&[]), &[person, heb_gender, heb_number]);
        }
        'T' => out.push(
            match rest.first() {
                Some('a') => "particle of affirmation",
                Some('d') => "definite article",
                Some('e') => "particle of exhortation",
                Some('i') => "interrogative particle",
                Some('j') => "interjection",
                Some('m') => "demonstrative particle",
                Some('n') => "negative particle",
                Some('o') => "direct object marker",
                Some('r') => "relative particle",
                _ => "particle",
            }
            .into(),
        ),
        'V' => {
            out.push("verb".into());
            if let Some(&s) = rest.first() {
                out.push(heb_stem(s, aramaic));
            }
            if let Some(&cj) = rest.get(1) {
                let name = heb_conj(cj);
                out.push(if name.is_empty() { unknown(cj) } else { name.into() });
                let tail = rest.get(2..).unwrap_or(&[]);
                match cj {
                    'r' | 's' => pgns(&mut out, tail, &[heb_gender, heb_number, heb_state]),
                    'a' | 'c' => pgns(&mut out, tail, &[]),
                    _ => pgns(&mut out, tail, &[person, heb_gender, heb_number]),
                }
            }
        }
        c => out.push(unknown(c)),
    }
    out.join(" ")
}

/// `HR/Ncfsa` → "Hebrew: preposition + noun feminine singular absolute".
pub fn oshb(code: &str) -> String {
    let mut chars = code.chars();
    let (lang, aramaic) = match chars.next() {
        Some('H') => ("Hebrew", false),
        Some('A') => ("Aramaic", true),
        _ => return format!("unrecognised code {code}"),
    };
    let body = chars.as_str();
    let parts: Vec<String> = body.split('/').map(|s| oshb_segment(s, aramaic)).collect();
    format!("{lang}: {}", parts.join(" + "))
}

fn gk_case(c: char) -> String {
    match c {
        'N' => "nominative".into(),
        'G' => "genitive".into(),
        'D' => "dative".into(),
        'A' => "accusative".into(),
        'V' => "vocative".into(),
        c => unknown(c),
    }
}
fn gk_number(c: char) -> String {
    match c {
        'S' => "singular".into(),
        'P' => "plural".into(),
        c => unknown(c),
    }
}
fn gk_gender(c: char) -> String {
    match c {
        'M' => "masculine".into(),
        'F' => "feminine".into(),
        'N' => "neuter".into(),
        c => unknown(c),
    }
}

/// Case-number-gender, or person-case-number for 1st/2nd person pronouns.
fn gk_cng(s: &str, out: &mut Vec<String>) {
    let c: Vec<char> = s.chars().collect();
    let (person_first, rest) = match c.first() {
        Some(p @ ('1' | '2' | '3')) => (Some(*p), &c[1..]),
        _ => (None, &c[..]),
    };
    if let Some(p) = person_first {
        out.push(person(p));
    }
    let fs: [fn(char) -> String; 3] = [gk_case, gk_number, gk_gender];
    for (x, f) in rest.iter().zip(fs.iter()) {
        out.push(f(*x));
    }
    for x in rest.iter().skip(3) {
        out.push(unknown(*x));
    }
}

fn gk_suffix(s: &str) -> Option<&'static str> {
    Some(match s {
        "N" => "negative",
        "I" => "interrogative",
        "C" => "comparative",
        "S" => "superlative",
        "K" => "with crasis (καί)",
        "ATT" => "Attic form",
        "ABB" => "abbreviated",
        "P" => "with suffix",
        _ => return None,
    })
}

/// `V-IAI-3S` → "verb imperfect active indicative 3rd person singular".
pub fn greek(code: &str) -> String {
    let parts: Vec<&str> = code.split('-').collect();
    let mut out: Vec<String> = Vec::new();
    let head = parts[0];
    let simple = match head {
        "ADV" => Some("adverb"),
        "CONJ" => Some("conjunction"),
        "COND" => Some("conditional particle"),
        "PRT" => Some("particle"),
        "PREP" => Some("preposition"),
        "INJ" => Some("interjection"),
        "ARAM" => Some("Aramaic word"),
        "HEB" => Some("Hebrew word"),
        _ => None,
    };
    if let Some(s) = simple {
        out.push(s.into());
        for p in &parts[1..] {
            out.push(gk_suffix(p).map(str::to_string).unwrap_or_else(|| format!("?{p}")));
        }
        return out.join(" ");
    }
    let pos = match head {
        "N" => "noun",
        "A" => "adjective",
        "T" => "article",
        "V" => "verb",
        "P" => "personal pronoun",
        "R" => "relative pronoun",
        "C" => "reciprocal pronoun",
        "D" => "demonstrative pronoun",
        "K" => "correlative pronoun",
        "I" => "interrogative pronoun",
        "X" => "indefinite pronoun",
        "Q" => "correlative or interrogative pronoun",
        "F" => "reflexive pronoun",
        "S" => "possessive pronoun",
        _ => return format!("unrecognised code {code}"),
    };
    out.push(pos.into());
    if head == "V" {
        let Some(tvm) = parts.get(1) else { return out.join(" ") };
        let mut t = tvm.chars().peekable();
        let mut second = false;
        if t.peek() == Some(&'2') {
            second = true;
            t.next();
        }
        let tvm: Vec<char> = t.collect();
        if let Some(&tense) = tvm.first() {
            let name = match tense {
                'P' => "present",
                'I' => "imperfect",
                'F' => "future",
                'A' => "aorist",
                'R' => "perfect",
                'L' => "pluperfect",
                _ => "",
            };
            let name = if name.is_empty() { unknown(tense) } else { name.to_string() };
            out.push(if second { format!("2nd {name}") } else { name });
        }
        if let Some(&voice) = tvm.get(1) {
            out.push(
                match voice {
                    'A' => "active".into(),
                    'M' => "middle".into(),
                    'P' => "passive".into(),
                    'E' => "middle or passive".into(),
                    'D' => "middle deponent".into(),
                    'O' => "passive deponent".into(),
                    'N' => "middle or passive deponent".into(),
                    'Q' => "impersonal active".into(),
                    'X' => "no voice stated".into(),
                    c => unknown(c),
                },
            );
        }
        let mood = tvm.get(2).copied();
        if let Some(m) = mood {
            out.push(
                match m {
                    'I' => "indicative".into(),
                    'S' => "subjunctive".into(),
                    'O' => "optative".into(),
                    'M' => "imperative".into(),
                    'N' => "infinitive".into(),
                    'P' => "participle".into(),
                    'R' => "imperative participle".into(),
                    c => unknown(c),
                },
            );
        }
        for c in tvm.iter().skip(3) {
            out.push(unknown(*c));
        }
        if let Some(rest) = parts.get(2) {
            match mood {
                Some('P' | 'R') => gk_cng(rest, &mut out),
                _ => {
                    // person-number, e.g. 3S
                    let c: Vec<char> = rest.chars().collect();
                    if let Some(&p) = c.first() {
                        out.push(person(p));
                    }
                    if let Some(&n) = c.get(1) {
                        out.push(gk_number(n));
                    }
                    for x in c.iter().skip(2) {
                        out.push(unknown(*x));
                    }
                }
            }
        }
        for p in parts.iter().skip(3) {
            out.push(gk_suffix(p).map(str::to_string).unwrap_or_else(|| format!("?{p}")));
        }
        return out.join(" ");
    }
    // declinable: N-DSF, A-NSM-C, P-1GS, S-1SNSM (possessive: person, possessor number, then cng)
    let mut idx = 1;
    if let Some(p) = parts.get(1) {
        if matches!(*p, "PRI" | "NUI" | "LI" | "OI") {
            out.push(
                match *p {
                    "PRI" => "proper name, indeclinable",
                    "NUI" => "numeral, indeclinable",
                    "LI" => "letter, indeclinable",
                    _ => "indeclinable",
                }
                .into(),
            );
        } else if head == "S" && p.len() == 5 {
            // S-1SNSM: person, possessor number, then case-number-gender
            let c: Vec<char> = p.chars().collect();
            out.push(person(c[0]));
            out.push(format!("{} possessor", gk_number(c[1])));
            gk_cng(&p[2..], &mut out);
        } else {
            gk_cng(p, &mut out);
        }
        idx = 2;
    }
    for p in parts.iter().skip(idx) {
        out.push(gk_suffix(p).map(str::to_string).unwrap_or_else(|| format!("?{p}")));
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hebrew() {
        assert_eq!(oshb("HR/Ncfsa"), "Hebrew: preposition + noun feminine singular absolute");
        assert_eq!(oshb("HVqp3ms"), "Hebrew: verb Qal perfect 3rd person masculine singular");
        assert_eq!(oshb("HNcmpa"), "Hebrew: noun masculine plural absolute");
        assert_eq!(oshb("HTo"), "Hebrew: direct object marker");
        assert_eq!(oshb("HC/Td/Ncmpa"), "Hebrew: conjunction + definite article + noun masculine plural absolute");
        assert_eq!(oshb("HVqrmsa"), "Hebrew: verb Qal participle active masculine singular absolute");
        assert_eq!(oshb("HNcmsc/Sp3ms"), "Hebrew: noun masculine singular construct + pronominal suffix 3rd person masculine singular");
        assert_eq!(oshb("AVhp3ms"), "Aramaic: verb Haphel perfect 3rd person masculine singular");
        assert_eq!(oshb("HVqc"), "Hebrew: verb Qal infinitive construct");
        assert!(oshb("HZz").contains("?Z"), "unknown letters are visible");
    }

    #[test]
    fn stepbible() {
        assert_eq!(stepbible_pos("H:N-M"), "Hebrew noun (masculine)");
        assert_eq!(stepbible_pos("G:V"), "Greek verb");
        assert_eq!(stepbible_pos("N:N-M-P"), "Name noun (masculine, person)");
        assert_eq!(stepbible_pos("N:N--L"), "Name noun (place)");
        assert_eq!(stepbible_pos("N:N--LG"), "Name noun (place, group)");
        assert_eq!(stepbible_pos("G:N-PRI"), "Greek noun (indeclinable)");
        assert_eq!(stepbible_pos("A:DemP"), "Aramaic demonstrative pronoun");
    }

    #[test]
    fn greek_codes() {
        assert_eq!(greek("N-DSF"), "noun dative singular feminine");
        assert_eq!(greek("V-IAI-3S"), "verb imperfect active indicative 3rd person singular");
        assert_eq!(greek("V-2AAP-NSM"), "verb 2nd aorist active participle nominative singular masculine");
        assert_eq!(greek("V-PAN"), "verb present active infinitive");
        assert_eq!(greek("T-NSM"), "article nominative singular masculine");
        assert_eq!(greek("P-1GS"), "personal pronoun 1st person genitive singular");
        assert_eq!(greek("PREP"), "preposition");
        assert_eq!(greek("PRT-N"), "particle negative");
        assert_eq!(greek("N-PRI"), "noun proper name, indeclinable");
        assert_eq!(greek("A-NSM-C"), "adjective nominative singular masculine comparative");
        assert_eq!(greek("S-1SNSM"), "possessive pronoun 1st person singular possessor nominative singular masculine");
    }
}
