//! Formatting helpers shared by the server and the UI.

use crate::server_fns::capabilities::CaseCapability;

/// The class list for a small rounded status pill, so every badge in the app is
/// shaped the same and only its colours differ.
pub fn badge_pill(colors: &str) -> String {
    format!("inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium {colors}")
}

/// Up to two initials for an avatar, or "?" when there is no name to take them from.
pub fn initials(name: &str) -> String {
    let found: String = name
        .split_whitespace()
        .filter_map(|part| part.chars().next())
        .take(2)
        .flat_map(|c| c.to_uppercase())
        .collect();
    if found.is_empty() {
        "?".to_string()
    } else {
        found
    }
}

/// Percent-encode a document path for a query string. Paths carry user-supplied
/// folder and file names, so everything outside the unreserved set is escaped
/// rather than trusted to be URL-safe — `/` included, since it is a separator
/// within the path and not a path boundary in the URL.
///
/// Lives here because both the Documents panel and the note page's filed-record
/// panel build the same download link.
pub fn encode_query(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Format a byte count as a short human-readable size (e.g. "2.4 MB").
pub fn human_size(bytes: i64) -> String {
    let bytes = bytes.max(0) as f64;
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    if bytes >= MB {
        format!("{:.1} MB", bytes / MB)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes / KB)
    } else {
        format!("{bytes:.0} B")
    }
}

/// A short label summarizing a user's access to a case from their capabilities.
pub fn access_label(caps: &[CaseCapability]) -> Option<(&'static str, &'static str)> {
    if caps.is_empty() {
        return None;
    }
    if caps.len() == CaseCapability::ALL.len() {
        Some((
            "Full access",
            "bg-primary-500/15 text-primary-300 ring-1 ring-primary-500/30",
        ))
    } else if caps.contains(&CaseCapability::EditCase) {
        Some((
            "Manager",
            "bg-primary-500/15 text-primary-300 ring-1 ring-primary-500/30",
        ))
    } else if caps.contains(&CaseCapability::UploadEvidence)
        || caps.contains(&CaseCapability::AddNotes)
        || caps.contains(&CaseCapability::SendMessages)
    {
        Some((
            "Contributor",
            "bg-sky-500/15 text-sky-300 ring-1 ring-sky-500/30",
        ))
    } else {
        Some((
            "Viewer",
            "bg-slate-500/15 text-slate-300 ring-1 ring-slate-500/30",
        ))
    }
}

pub const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub fn date_parts(stamp: &str) -> Option<(&'static str, u32, &str)> {
    let month = stamp
        .get(5..7)?
        .parse::<usize>()
        .ok()
        .filter(|m| (1..=12).contains(m))?;
    let day = stamp.get(8..10)?.parse::<u32>().ok()?;
    Some((MONTHS[month - 1], day, stamp.get(..4)?))
}

pub fn date_long(stamp: &str) -> String {
    date_parts(stamp)
        .map(|(m, d, y)| format!("{m} {d}, {y}"))
        .unwrap_or_else(|| stamp.to_string())
}

pub fn matter_label(case_name: &str, docket: &str) -> String {
    if docket.trim().is_empty() {
        case_name.to_string()
    } else {
        format!("{case_name} \u{b7} {}", docket.trim())
    }
}

pub fn clock_label(stamp: &str) -> String {
    let Some(time) = stamp.get(11..16) else {
        return String::new();
    };
    let hour = time.get(..2).and_then(|h| h.parse::<u32>().ok()).unwrap_or(0);
    let minute = time.get(3..5).unwrap_or("00");
    let suffix = if hour >= 12 { "PM" } else { "AM" };
    let hour12 = match hour % 12 {
        0 => 12,
        h => h,
    };
    format!("{hour12}:{minute} {suffix}")
}

pub fn readable_stamp(stamp: &str) -> String {
    let clock = clock_label(stamp);
    if clock.is_empty() {
        date_long(stamp)
    } else {
        format!("{}, {clock}", date_long(stamp))
    }
}

/// Whether a case answer is long enough to show under its name rather than
/// beside it: several lines, or more than fits on one.
pub fn is_long_answer(value: &str) -> bool {
    let value = value.trim();
    value.contains('\n') || value.chars().count() > 80
}

/// Rejoins the lines of a pasted answer that were only broken to fit the page
/// it was copied from, such as an intake summary copied out of a PDF. A break
/// is kept after a short line, before a blank line, and before a line that
/// starts a new item ("Intake Date: …", "- …", "2. …"), so the answer's own
/// structure stays.
pub fn reflow_pasted_text(value: &str) -> String {
    let lines: Vec<&str> = value.lines().map(str::trim_end).collect();
    if lines.len() < 2 {
        return value.to_string();
    }
    let longest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let mut out = String::with_capacity(value.len());
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            let prev = lines[i - 1];
            let next = line.trim_start();
            // A line that runs close to the longest one was wrapped to fit.
            let wrapped = longest >= 40 && prev.chars().count() * 10 >= longest * 7;
            if wrapped && !next.is_empty() && !starts_new_item(next) {
                out.push(' ');
                out.push_str(next);
                continue;
            }
            out.push('\n');
        }
        out.push_str(line);
    }
    out
}

/// A list item, or a line that opens with a short "Label:".
fn starts_new_item(line: &str) -> bool {
    if line.starts_with(['-', '*', '\u{2022}', '\u{2013}']) {
        return true;
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && matches!(line.chars().nth(digits), Some('.' | ')')) {
        return true;
    }
    let Some((label, _)) = line.split_once(':') else {
        return false;
    };
    label.chars().next().is_some_and(char::is_uppercase)
        && label.chars().count() <= 40
        && label
            .chars()
            .all(|c| c.is_alphabetic() || matches!(c, ' ' | '/' | '-' | '&' | '\'' | '\u{2019}'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejoins_lines_wrapped_to_fit_the_page() {
        let pasted = "Client Intake Summary\n\
Client ID: MH-1\n\
Children: Sample Person (DOB: 01/02/2010 Age: 15) & Another Sample\n\
Person (DOB: 03/04/2012 Age: 13)\n\
History Summary: Client reports a long history since proceedings were initiated\n\
in 2021; the details continue here and run on to the end of the line again\n\
and finish here.\n\
Intake Date: May 9, 2026";
        assert_eq!(
            reflow_pasted_text(pasted),
            "Client Intake Summary\n\
Client ID: MH-1\n\
Children: Sample Person (DOB: 01/02/2010 Age: 15) & Another Sample Person (DOB: 03/04/2012 Age: 13)\n\
History Summary: Client reports a long history since proceedings were initiated in 2021; the details continue here and run on to the end of the line again and finish here.\n\
Intake Date: May 9, 2026"
        );
    }

    #[test]
    fn keeps_headings_lists_and_blank_lines() {
        let typed = "Housing\nThe client is staying with a relative and is looking for stable housing soon.\n\n- Refer to an advocate\n- Follow up next week";
        assert_eq!(reflow_pasted_text(typed), typed);
        assert_eq!(reflow_pasted_text("One line"), "One line");
    }

    #[test]
    fn long_answers() {
        assert!(is_long_answer("a\nb"));
        assert!(is_long_answer(&"x".repeat(81)));
        assert!(!is_long_answer("Family Court"));
    }
}
