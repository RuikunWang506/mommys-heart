//! Picks the parts of the organization's guides that bear on a case, since whole
//! guides would crowd out the case records.

use std::collections::{HashMap, HashSet};

use crate::server::db::ai_guide::GuideText;

/// Parts given to the plan at most.
pub const MAX_PARTS: usize = 8;
/// Text given to the plan from the guides at most.
pub const MAX_TOTAL_CHARS: usize = 12_000;
const MAX_PART_CHARS: usize = 1_500;
/// A part shorter than this keeps growing past a heading.
const MIN_PART_CHARS: usize = 400;
const MIN_WORD_CHARS: usize = 4;
const COMMON_WORDS: &[&str] = &[
    "that", "this", "with", "from", "have", "will", "your", "they", "their", "there", "what",
    "when", "which", "would", "should", "could", "about", "into", "also", "been", "were", "more",
    "other", "some", "such", "than", "then", "them", "these", "those", "only", "must", "make",
    "client", "case", "court",
];

pub struct GuidePart<'a> {
    pub guide: &'a GuideText,
    /// 1-based position within the guide.
    pub number: usize,
    pub of: usize,
    pub text: String,
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= MIN_WORD_CHARS)
        .map(str::to_lowercase)
        .filter(|w| !COMMON_WORDS.contains(&w.as_str()))
}

/// A short line without closing punctuation reads as a heading.
fn is_heading(line: &str) -> bool {
    let line = line.trim();
    !line.is_empty() && line.chars().count() <= 80 && !line.ends_with(['.', ',', ';', ':'])
}

/// Split a guide into parts of at most [`MAX_PART_CHARS`], breaking at headings
/// where it can and otherwise between lines.
pub fn split(body: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    for line in body.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let breaks_here = is_heading(line) && current.len() >= MIN_PART_CHARS;
        if !current.is_empty() && (breaks_here || current.len() + line.len() + 1 > MAX_PART_CHARS) {
            parts.push(std::mem::take(&mut current));
        }
        if line.len() > MAX_PART_CHARS {
            // A long paragraph is cut at a word near the limit.
            let mut rest = line;
            while rest.len() > MAX_PART_CHARS {
                let mut cut = MAX_PART_CHARS;
                while !rest.is_char_boundary(cut) {
                    cut -= 1;
                }
                let cut = rest[..cut]
                    .rfind(' ')
                    .filter(|&i| i > MAX_PART_CHARS / 2)
                    .unwrap_or(cut);
                parts.push(rest[..cut].trim().to_string());
                rest = rest[cut..].trim_start();
            }
            current = rest.to_string();
            continue;
        }
        if !current.is_empty() {
            current.push('\n');
        }
        current.push_str(line);
    }
    if !current.trim().is_empty() {
        parts.push(current);
    }
    parts
}

/// The parts of `guides` that share the most uncommon words with `case_text`,
/// in guide order. When all the guides fit, all of them are given.
pub fn select<'a>(guides: &'a [GuideText], case_text: &str) -> Vec<GuidePart<'a>> {
    let mut all: Vec<GuidePart<'a>> = Vec::new();
    for guide in guides {
        let parts = split(&guide.body);
        let of = parts.len();
        all.extend(parts.into_iter().enumerate().map(|(i, text)| GuidePart {
            guide,
            number: i + 1,
            of,
            text,
        }));
    }
    let total: usize = all.iter().map(|p| p.text.len()).sum();
    if all.len() <= MAX_PARTS && total <= MAX_TOTAL_CHARS {
        return all;
    }

    let case_words: HashSet<String> = words(case_text).collect();
    let part_words: Vec<HashSet<String>> = all.iter().map(|p| words(&p.text).collect()).collect();
    let mut seen_in: HashMap<&str, usize> = HashMap::new();
    for set in &part_words {
        for word in set {
            *seen_in.entry(word.as_str()).or_default() += 1;
        }
    }
    let count = all.len() as f64;
    let mut scored: Vec<(usize, f64)> = part_words
        .iter()
        .enumerate()
        .map(|(i, set)| {
            let score: f64 = set
                .iter()
                .filter(|w| case_words.contains(*w))
                .map(|w| (1.0 + count / seen_in[w.as_str()] as f64).ln())
                .sum();
            (i, score / (set.len().max(1) as f64).sqrt())
        })
        .filter(|(_, score)| *score > 0.0)
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));

    let mut chosen = Vec::new();
    let mut used = 0;
    for (i, _) in scored {
        if chosen.len() == MAX_PARTS {
            break;
        }
        let len = all[i].text.len();
        if used + len <= MAX_TOTAL_CHARS {
            used += len;
            chosen.push(i);
        }
    }
    chosen.sort_unstable();
    let mut keep: HashSet<usize> = chosen.into_iter().collect();
    all.into_iter()
        .enumerate()
        .filter_map(|(i, part)| keep.remove(&i).then_some(part))
        .collect()
}
