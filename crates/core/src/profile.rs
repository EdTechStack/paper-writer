use serde::{Deserialize, Serialize};

/// `profile.toml`, filled during onboarding 11B (all fields optional: "I'll do this later").
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct Profile {
    pub name: Option<String>,
    pub university: Option<String>,
    pub field: Option<String>,
    pub degree: Option<Degree>,
    pub writing_language: Option<WritingLanguage>,
    pub email: Option<String>,
}

impl Profile {
    pub fn first_name(&self) -> Option<&str> {
        self.name.as_deref().and_then(|n| n.split_whitespace().next())
    }
    /// "LH" for the avatar.
    pub fn initials(&self) -> String {
        self.name
            .as_deref()
            .unwrap_or("")
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Degree {
    Bachelor,
    Master,
    Phd,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum WritingLanguage {
    English,
    German,
    Both,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn initials() {
        let p = Profile { name: Some("Lena Hoffmann".into()), ..Default::default() };
        assert_eq!(p.initials(), "LH");
        assert_eq!(p.first_name(), Some("Lena"));
    }
}
