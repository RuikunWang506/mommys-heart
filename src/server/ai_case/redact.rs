use crate::server_fns::case_contacts::CaseContactRole;

pub const CLIENT: &str = "the client";
pub const CHILD: &str = "[child]";
pub const OTHER_PARTY: &str = "[other party]";
pub const AUTHORIZED_PERSON: &str = "[authorized person]";
const EMAIL: &str = "[email removed]";
const PHONE: &str = "[phone removed]";
const DOCKET: &str = "[docket removed]";
const NUMBER: &str = "[number removed]";
const BIRTH_DATE: &str = "[birth date removed]";
const ADDRESS: &str = "[address removed]";
/// A token with this many digits is an ID, account or record number in a document.
const MIN_ID_DIGITS: usize = 5;
/// Labels a birth date follows; longest first so "date of birth" wins over "birth".
const BIRTH_LABELS: &[&str] = &[
    "date of birth",
    "birth date",
    "birthdate",
    "d.o.b.",
    "d.o.b",
    "dob",
    "born",
];
const MONTHS: &[&str] = &[
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
    "jan",
    "feb",
    "mar",
    "apr",
    "jun",
    "jul",
    "aug",
    "sep",
    "sept",
    "oct",
    "nov",
    "dec",
];
/// "Court" is left out: "Article 6 Family Court" is a proceeding, not an address.
const STREET_WORDS: &[&str] = &[
    "st",
    "street",
    "ave",
    "avenue",
    "rd",
    "road",
    "blvd",
    "boulevard",
    "ln",
    "lane",
    "dr",
    "drive",
    "pl",
    "place",
    "way",
    "ter",
    "terrace",
    "pkwy",
    "parkway",
    "hwy",
    "highway",
    "sq",
    "square",
    "plaza",
    "concourse",
    "broadway",
    "turnpike",
    "tpke",
    "circle",
    "cir",
];
/// A number after one of these is a section, room or date, not a house number.
const NOT_HOUSE_BEFORE: &[&str] = &[
    "article", "art", "part", "section", "sec", "rule", "chapter", "title", "no", "number", "room",
    "floor", "suite", "unit", "on", "in", "since", "by", "until", "of",
];
const UNIT_WORDS: &[&str] = &["apt", "apartment", "unit", "suite", "ste", "fl", "floor"];
const MIN_NAME_CHARS: usize = 2;
const DOCKET_WORDS: &[&str] = &["docket", "index"];
const CASE_WORDS: &[&str] = &["docket", "index", "case", "file", "petition"];
const NUMBER_WORDS: &[&str] = &["no", "no.", "number", "num", "num.", "#", "nos", "nos."];
const PHONE_SEPARATORS: &[char] = &[' ', '-', '.', '(', ')'];
const LEADING_PUNCTUATION: &[char] = &['(', '[', '"', '\'', '<', '#'];
const TRAILING_PUNCTUATION: &[char] = &['.', ',', ';', ':', '!', '?', ')', ']', '"', '\'', '>'];

pub fn role_mask(role: CaseContactRole) -> Option<&'static str> {
    match role {
        CaseContactRole::Client => Some(CLIENT),
        CaseContactRole::HouseholdMember => Some("[household member]"),
        CaseContactRole::EmergencyContact => Some("[emergency contact]"),
        CaseContactRole::OpposingParty => Some(OTHER_PARTY),
        CaseContactRole::Other => Some("[other contact]"),
        CaseContactRole::Attorney
        | CaseContactRole::Caseworker
        | CaseContactRole::ProviderContact
        | CaseContactRole::CourtProfessional => None,
    }
}

#[derive(Default)]
pub struct Redactor {
    names: Vec<(Vec<char>, Option<&'static str>)>,
}

impl Redactor {
    pub fn new(masked: Vec<(String, &'static str)>, kept: Vec<String>) -> Self {
        let mut names: Vec<(Vec<char>, Option<&'static str>)> = Vec::new();
        let mut add = |name: &str, mask: Option<&'static str>, parts: bool| {
            let full = name.split_whitespace().collect::<Vec<_>>().join(" ");
            let mut variants = vec![full.clone()];
            if parts {
                variants.extend(full.split(' ').map(str::to_string));
                variants.extend(full.split([' ', '-']).map(str::to_string));
            }
            for variant in variants {
                let variant = variant.trim_matches(|c: char| !c.is_alphanumeric());
                let chars: Vec<char> = variant.chars().map(lower).collect();
                if chars.len() >= MIN_NAME_CHARS && !names.iter().any(|(n, _)| *n == chars) {
                    names.push((chars, mask));
                }
            }
        };
        for name in &kept {
            add(name, None, false);
        }
        for (name, mask) in &masked {
            add(name, Some(mask), true);
        }
        names.sort_by_key(|n| std::cmp::Reverse(n.0.len()));
        Self { names }
    }

    pub fn apply(&self, text: &str) -> String {
        let text = map_tokens(text, |core, _| is_email(core).then_some(EMAIL));
        let text = map_tokens(&text, |core, before| {
            is_docket(core, before).then_some(DOCKET)
        });
        self.mask_names(&mask_phones(&text))
    }

    /// [`Self::apply`] plus what uploaded documents carry and typed records rarely
    /// do: ID and account numbers, birth dates and street addresses.
    pub fn apply_document(&self, text: &str) -> String {
        // Phones first, so "(212) 555-1234" goes whole rather than leaving the area code.
        let text = mask_birth_dates(&mask_phones(text));
        let text = mask_spaced_numbers(&text);
        let text = map_tokens(&text, |core, _| is_id_number(core).then_some(NUMBER));
        // A first and last name masked one after the other read as one person.
        let mut text = self.apply(&mask_street_addresses(&text));
        for mask in [CLIENT, CHILD, OTHER_PARTY, AUTHORIZED_PERSON] {
            for first in [mask.to_string(), sentence_case(mask, "")] {
                let doubled = format!("{first} {mask}");
                while text.contains(&doubled) {
                    text = text.replace(&doubled, &first);
                }
            }
        }
        text
    }

    fn mask_names(&self, text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let lowered: Vec<char> = chars.iter().copied().map(lower).collect();
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        while i < chars.len() {
            let starts_word = i == 0 || !chars[i - 1].is_alphanumeric();
            let hit = self.names.iter().find(|(name, _)| {
                starts_word
                    && lowered[i..].starts_with(name)
                    && chars.get(i + name.len()).is_none_or(|c| !c.is_alphanumeric())
            });
            match hit {
                Some((name, Some(mask))) => {
                    out.push_str(&sentence_case(mask, &out));
                    i += name.len();
                }
                Some((name, None)) => {
                    out.extend(&chars[i..i + name.len()]);
                    i += name.len();
                }
                None => {
                    out.push(chars[i]);
                    i += 1;
                }
            }
        }
        out
    }
}

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn sentence_case(mask: &str, before: &str) -> String {
    let starts_sentence = before
        .trim_end_matches([' ', '\t'])
        .chars()
        .last()
        .is_none_or(|c| matches!(c, '.' | '!' | '?' | ':' | '\n'));
    let mut chars = mask.chars();
    match chars.next() {
        Some(first) if starts_sentence => first.to_uppercase().chain(chars).collect(),
        _ => mask.to_string(),
    }
}

fn map_tokens(text: &str, mask: impl Fn(&str, &[String]) -> Option<&'static str>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut before: Vec<String> = Vec::new();
    for piece in text.split_inclusive(char::is_whitespace) {
        let token = piece.trim_end();
        let core = token
            .trim_start_matches(LEADING_PUNCTUATION)
            .trim_end_matches(TRAILING_PUNCTUATION);
        let masked = (!core.is_empty()).then(|| mask(core, &before)).flatten();
        match masked {
            Some(replacement) => {
                let start = token.len() - token.trim_start_matches(LEADING_PUNCTUATION).len();
                out.push_str(&token[..start]);
                out.push_str(replacement);
                out.push_str(&piece[start + core.len()..]);
            }
            None => out.push_str(piece),
        }
        if !token.is_empty() {
            before.push(token.to_lowercase());
            if before.len() > 2 {
                before.remove(0);
            }
        }
    }
    out
}

fn is_email(core: &str) -> bool {
    let Some((local, domain)) = core.rsplit_once('@') else {
        return false;
    };
    !local.is_empty()
        && domain
            .rsplit_once('.')
            .is_some_and(|(host, tld)| !host.is_empty() && tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()))
}

fn is_docket(core: &str, before: &[String]) -> bool {
    if !core.chars().any(|c| c.is_ascii_digit()) {
        return false;
    }
    let word = |w: &String| w.trim_end_matches(':').to_string();
    let after_keyword = match before {
        [.., last] if DOCKET_WORDS.contains(&word(last).as_str()) => true,
        [.., keyword, number] => {
            CASE_WORDS.contains(&word(keyword).as_str()) && NUMBER_WORDS.contains(&word(number).as_str())
        }
        _ => false,
    };
    after_keyword || docket_shape(core)
}

fn docket_shape(core: &str) -> bool {
    let parts: Vec<&str> = core.split(['-', '/']).collect();
    let digits = |p: &&str, min: usize, max: usize| {
        (min..=max).contains(&p.len()) && p.chars().all(|c| c.is_ascii_digit())
    };
    match parts.as_slice() {
        [letters, number, rest @ ..] if !rest.is_empty() => {
            (1..=3).contains(&letters.len())
                && letters.chars().all(|c| c.is_ascii_alphabetic())
                && digits(number, 2, 7)
                && rest.iter().all(|p| digits(p, 2, 4))
        }
        [number, year] => core.contains('/') && digits(number, 3, 7) && digits(year, 2, 4),
        _ => false,
    }
}

fn mask_phones(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        match phone_end(&chars, i) {
            Some(end) => {
                out.push_str(PHONE);
                i = end;
            }
            None => {
                out.push(chars[i]);
                i += 1;
            }
        }
    }
    out
}

fn phone_end(chars: &[char], start: usize) -> Option<usize> {
    if !(chars[start].is_ascii_digit() || matches!(chars[start], '(' | '+')) {
        return None;
    }
    if start > 0 && (chars[start - 1].is_alphanumeric() || matches!(chars[start - 1], '-' | '/' | '.' | '+' | '(' | '$')) {
        return None;
    }
    let mut groups: Vec<usize> = Vec::new();
    let mut run = 0;
    let mut end = start;
    let mut i = if chars[start].is_ascii_digit() { start } else { start + 1 };
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            run += 1;
            i += 1;
            end = i;
            continue;
        }
        if run > 0 {
            groups.push(run);
            run = 0;
        }
        let mut next = i;
        while next < chars.len() && next - i < 2 && PHONE_SEPARATORS.contains(&chars[next]) {
            next += 1;
        }
        if next > i && next < chars.len() && chars[next].is_ascii_digit() {
            i = next;
        } else {
            break;
        }
    }
    if run > 0 {
        groups.push(run);
    }
    if chars.get(end).is_some_and(|c| c.is_alphanumeric()) {
        return None;
    }
    let digits: usize = groups.iter().sum();
    let last = *groups.last()?;
    let grouped = groups.len() > 1 && groups[0] <= 3 && last == 4 && groups.iter().all(|g| *g <= 4);
    let phone = (digits == 7 && groups == [3, 4])
        || ((10..=12).contains(&digits) && (groups.len() == 1 || grouped));
    phone.then_some(end)
}

/// 2026-01-15, 1/15/2026 or 01.15.26, but not an SSN shaped 123-45-6789.
fn looks_like_date(core: &str) -> bool {
    let parts: Vec<&str> = core.split(['-', '/', '.']).collect();
    if parts.len() != 3
        || !parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    {
        return false;
    }
    let lens: Vec<usize> = parts.iter().map(|p| p.len()).collect();
    matches!(
        lens.as_slice(),
        [4, 1..=2, 1..=2] | [1..=2, 1..=2, 2] | [1..=2, 1..=2, 4]
    )
}

/// Many digits in one token, other than a plain date: an SSN, account, client or case number.
/// Many digits in one token, other than a date, a year range or a decimal number:
/// an SSN, account, client or case number.
fn is_id_number(core: &str) -> bool {
    let digits = core.chars().filter(char::is_ascii_digit).count();
    let year_range = core
        .split(['-', '/'])
        .all(|p| p.len() == 4 && p.parse::<u32>().is_ok_and(|y| (1900..=2100).contains(&y)));
    digits >= MIN_ID_DIGITS
        && !looks_like_date(core)
        && !year_range
        && core
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '/'))
}

/// "123 45 6789" or "4111 1111 1111 1111": an SSN or card number written with spaces.
fn mask_spaced_numbers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let starts = chars[i].is_ascii_digit() && (i == 0 || !chars[i - 1].is_alphanumeric());
        let mut groups = Vec::new();
        let mut end = i;
        if starts {
            let mut j = i;
            loop {
                let from = j;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    j += 1;
                }
                groups.push(j - from);
                end = j;
                if j + 1 < chars.len() && chars[j] == ' ' && chars[j + 1].is_ascii_digit() {
                    j += 1;
                } else {
                    break;
                }
            }
        }
        let shaped = matches!(
            groups.as_slice(),
            [3, 2, 4] | [4, 4, 4, 4] | [4, 4, 4, 4, _] | [4, 6, 5]
        );
        if starts && shaped && chars.get(end).is_none_or(|c| !c.is_alphanumeric()) {
            out.push_str(NUMBER);
            i = end;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// A date right after a birth label: "DOB: 01/15/1990", "(born 3/4/2019)",
/// "Date of birth: January 5, 2015" or "born 5 January 2015".
fn mask_birth_dates(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let lowered: Vec<char> = chars.iter().copied().map(lower).collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let starts_word = i == 0 || !chars[i - 1].is_alphanumeric();
        let label = starts_word
            .then(|| {
                BIRTH_LABELS.iter().find(|l| {
                    let l: Vec<char> = l.chars().collect();
                    lowered[i..].starts_with(&l)
                        && chars.get(i + l.len()).is_none_or(|c| !c.is_alphanumeric())
                })
            })
            .flatten();
        let Some(label) = label else {
            out.push(chars[i]);
            i += 1;
            continue;
        };
        let mut j = i + label.chars().count();
        while j < chars.len()
            && j - i < label.chars().count() + 4
            && matches!(chars[j], ' ' | ':' | '-' | '\t' | '(' | '|')
        {
            j += 1;
        }
        match date_end(&chars, j) {
            Some(end) => {
                out.extend(&chars[i..j]);
                out.push_str(BIRTH_DATE);
                i = end;
            }
            None => {
                out.extend(&chars[i..j]);
                i = j.max(i + 1);
            }
        }
    }
    out
}

/// Where a date starting at `start` ends: digits with "/", "-" or "." between,
/// or a month name with a day and year in either order.
fn date_end(chars: &[char], start: usize) -> Option<usize> {
    let token_end = |from: usize| {
        let mut k = from;
        while k < chars.len() && !chars[k].is_whitespace() {
            k += 1;
        }
        k
    };
    let clean = |from: usize, to: usize| {
        chars[from..to]
            .iter()
            .collect::<String>()
            .trim_end_matches([',', '.', ';', ')', '|'])
            .to_lowercase()
    };
    let first_end = token_end(start);
    if first_end == start {
        return None;
    }
    let first = clean(start, first_end);
    if looks_like_date(&first) {
        return Some(start + first.chars().count());
    }
    // Up to three words: "January 5, 2015" or "5 January 2015".
    let mut words = vec![(first, first_end)];
    let mut k = first_end;
    while words.len() < 3 && k < chars.len() {
        while k < chars.len() && chars[k] == ' ' {
            k += 1;
        }
        let e = token_end(k);
        if e == k {
            break;
        }
        words.push((clean(k, e), e));
        k = e;
    }
    let is_month = |w: &str| MONTHS.contains(&w);
    let is_num = |w: &str, max: usize| {
        !w.is_empty() && w.len() <= max && w.chars().all(|c| c.is_ascii_digit())
    };
    match words.as_slice() {
        [(m, _), (d, _), (y, e), ..]
            if is_month(m.as_str()) && is_num(d.as_str(), 2) && is_num(y.as_str(), 4) =>
        {
            Some(*e - trailing(chars, *e))
        }
        [(d, _), (m, _), (y, e), ..]
            if is_num(d.as_str(), 2) && is_month(m.as_str()) && is_num(y.as_str(), 4) =>
        {
            Some(*e - trailing(chars, *e))
        }
        _ => None,
    }
}

/// How many punctuation characters end the token that ends at `end`.
fn trailing(chars: &[char], end: usize) -> usize {
    chars[..end]
        .iter()
        .rev()
        .take_while(|c| matches!(c, ',' | '.' | ';' | ')' | '|'))
        .count()
}

/// "12 Example Street" or "450 W 33rd St, Apt 4B": a house number, a few words, then
/// a street word. The house number through the street word is masked.
fn mask_street_addresses(text: &str) -> String {
    let pieces: Vec<&str> = text.split_inclusive(char::is_whitespace).collect();
    let word = |piece: &str| {
        piece
            .trim()
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < pieces.len() {
        let number = word(pieces[i]);
        let is_house_number = !number.is_empty()
            && number.len() <= 6
            && number.chars().next().is_some_and(|c| c.is_ascii_digit())
            && number.chars().filter(char::is_ascii_digit).count() * 2 >= number.len();
        // Every word after the number is capitalized or numbered ("W", "33rd", "Oak").
        let proper = |piece: &str| {
            piece
                .trim()
                .chars()
                .next()
                .is_some_and(|c| c.is_uppercase() || c.is_ascii_digit())
        };
        let previous = i
            .checked_sub(1)
            .map(|p| word(pieces[p]))
            .unwrap_or_default();
        let is_house_number = is_house_number
            && !NOT_HOUSE_BEFORE.contains(&previous.as_str())
            && !MONTHS.contains(&previous.as_str());
        let street_end = is_house_number
            .then(|| {
                (i + 1..(i + 6).min(pieces.len()))
                    .take_while(|&j| proper(pieces[j]))
                    .find(|&j| STREET_WORDS.contains(&word(pieces[j]).as_str()))
            })
            .flatten();
        match street_end {
            Some(mut end) => {
                // "Apt 4B" or "Suite 210" right after the street goes too.
                if end + 2 < pieces.len() && UNIT_WORDS.contains(&word(pieces[end + 1]).as_str()) {
                    end += 2;
                }
                out.push_str(ADDRESS);
                // Keep the punctuation and spacing that followed the address.
                let last = pieces[end];
                let word_end = last
                    .trim_end()
                    .trim_end_matches(|c: char| !c.is_alphanumeric())
                    .len();
                out.push_str(&last[word_end..]);
                i = end + 1;
            }
            None => {
                out.push_str(pieces[i]);
                i += 1;
            }
        }
    }
    out
}
