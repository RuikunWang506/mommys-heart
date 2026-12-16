use serde::{Deserialize, Serialize};

const PHONE_METHODS: &[&str] = &["Call", "Text", "Voicemail"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ClientSafety {
    pub address_confidential: bool,
    pub safe_methods: Vec<String>,
    pub unsafe_methods: Vec<String>,
    pub best_time: String,
}

fn choices(answer: &str) -> impl Iterator<Item = String> + '_ {
    answer
        .split(',')
        .map(str::trim)
        .filter(|choice| !choice.is_empty() && !choice.eq_ignore_ascii_case("none"))
        .map(str::to_string)
}

fn add_unique(list: &mut Vec<String>, items: impl Iterator<Item = String>) {
    for item in items {
        if !list.iter().any(|known| known.eq_ignore_ascii_case(&item)) {
            list.push(item);
        }
    }
}

impl ClientSafety {
    pub fn add_answer(&mut self, key: &str, value: &str) {
        let value = value.trim();
        match key {
            "Address is confidential" => {
                self.address_confidential |= matches!(value, "Yes" | "Unsure")
            }
            "Safe contact methods" => add_unique(&mut self.safe_methods, choices(value)),
            "Unsafe contact methods" => add_unique(&mut self.unsafe_methods, choices(value)),
            // First non-empty answer in query order, not necessarily the newest case's.
            "Best time to contact" if self.best_time.is_empty() => {
                self.best_time = value.to_string()
            }
            _ => {}
        }
    }

    fn is_unsafe(&self, method: &str) -> bool {
        self.unsafe_methods
            .iter()
            .any(|unsafe_method| unsafe_method.eq_ignore_ascii_case(method))
    }

    pub fn warnings(&self) -> Vec<String> {
        let blocked: Vec<String> = PHONE_METHODS
            .iter()
            .filter(|method| self.is_unsafe(method))
            .map(|method| match *method {
                "Voicemail" => "leave voicemail".to_string(),
                other => other.to_lowercase(),
            })
            .collect();
        let mut warnings = Vec::new();
        if !blocked.is_empty() {
            warnings.push(format!("Do not {}", blocked.join(", ")));
        }
        if self.is_unsafe("Email") {
            warnings.push("Do not email".to_string());
        }
        if self.is_unsafe("Mail") {
            warnings.push("Do not send mail".to_string());
        } else if self.address_confidential {
            warnings.push("Home address confidential".to_string());
        }
        warnings
    }

    pub fn safe_line(&self) -> Option<String> {
        let safe: Vec<&str> = self
            .safe_methods
            .iter()
            .filter(|method| !self.is_unsafe(method))
            .map(String::as_str)
            .collect();
        let mut parts = Vec::new();
        if !safe.is_empty() {
            parts.push(format!("Safe to use: {}", safe.join(", ")));
        }
        if !self.best_time.is_empty() {
            parts.push(format!("best time {}", self.best_time.to_lowercase()));
        }
        (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
    }
}
