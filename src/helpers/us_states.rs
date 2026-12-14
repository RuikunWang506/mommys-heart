//! The US states and DC, for the state an AI action plan is written for.

pub const US_STATES: &[(&str, &str)] = &[
    ("AL", "Alabama"),
    ("AK", "Alaska"),
    ("AZ", "Arizona"),
    ("AR", "Arkansas"),
    ("CA", "California"),
    ("CO", "Colorado"),
    ("CT", "Connecticut"),
    ("DE", "Delaware"),
    ("DC", "District of Columbia"),
    ("FL", "Florida"),
    ("GA", "Georgia"),
    ("HI", "Hawaii"),
    ("ID", "Idaho"),
    ("IL", "Illinois"),
    ("IN", "Indiana"),
    ("IA", "Iowa"),
    ("KS", "Kansas"),
    ("KY", "Kentucky"),
    ("LA", "Louisiana"),
    ("ME", "Maine"),
    ("MD", "Maryland"),
    ("MA", "Massachusetts"),
    ("MI", "Michigan"),
    ("MN", "Minnesota"),
    ("MS", "Mississippi"),
    ("MO", "Missouri"),
    ("MT", "Montana"),
    ("NE", "Nebraska"),
    ("NV", "Nevada"),
    ("NH", "New Hampshire"),
    ("NJ", "New Jersey"),
    ("NM", "New Mexico"),
    ("NY", "New York"),
    ("NC", "North Carolina"),
    ("ND", "North Dakota"),
    ("OH", "Ohio"),
    ("OK", "Oklahoma"),
    ("OR", "Oregon"),
    ("PA", "Pennsylvania"),
    ("RI", "Rhode Island"),
    ("SC", "South Carolina"),
    ("SD", "South Dakota"),
    ("TN", "Tennessee"),
    ("TX", "Texas"),
    ("UT", "Utah"),
    ("VT", "Vermont"),
    ("VA", "Virginia"),
    ("WA", "Washington"),
    ("WV", "West Virginia"),
    ("WI", "Wisconsin"),
    ("WY", "Wyoming"),
];

/// The state's name for a two-letter code, ignoring case.
pub fn state_name(code: &str) -> Option<&'static str> {
    US_STATES
        .iter()
        .find(|(c, _)| c.eq_ignore_ascii_case(code.trim()))
        .map(|(_, name)| *name)
}

/// The canonical code for a code or a full state name, ignoring case.
pub fn state_code(text: &str) -> Option<&'static str> {
    let text = text.trim();
    US_STATES
        .iter()
        .find(|(c, name)| c.eq_ignore_ascii_case(text) || name.eq_ignore_ascii_case(text))
        .map(|(c, _)| *c)
}

/// The state named in free text such as an address: a full state name, or a
/// two-letter code written in capitals, preferring the one nearest the end.
pub fn state_in_text(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    let words: Vec<&str> = text
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    let mut best: Option<(usize, &'static str)> = None;
    let mut consider = |at: usize, code: &'static str| {
        if best.is_none_or(|(pos, _)| at >= pos) {
            best = Some((at, code));
        }
    };
    for (code, name) in US_STATES {
        let name = name.to_lowercase();
        // "West Virginia" contains "Virginia", so a match inside a longer name is skipped.
        for (at, _) in lower.match_indices(&name) {
            let before = lower[..at].trim_end();
            if *code == "VA" && before.ends_with("west") {
                continue;
            }
            let end = at + name.len();
            let bounded = lower[..at]
                .chars()
                .last()
                .is_none_or(|c| !c.is_alphabetic())
                && lower[end..]
                    .chars()
                    .next()
                    .is_none_or(|c| !c.is_alphabetic());
            if bounded {
                consider(at, code);
            }
        }
    }
    // Codes count only in capitals, so words like "in" or "me" aren't read as states.
    let mut offset = 0;
    for word in words {
        let at = text[offset..].find(word).map_or(offset, |i| offset + i);
        offset = at + word.len();
        if word.len() == 2 && word.chars().all(|c| c.is_ascii_uppercase()) {
            if let Some(code) = US_STATES.iter().map(|(c, _)| *c).find(|c| *c == word) {
                consider(at, code);
            }
        }
    }
    best.map(|(_, code)| code)
}
