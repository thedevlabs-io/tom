use serde::{Deserialize, Serialize};

use crate::tanglish;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "ta")]
    Tanglish,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::Tanglish];

    pub fn with_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|language| language.code() == code)
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Tanglish => "ta",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Tanglish => "Tanglish",
        }
    }

    /// Text as the user should see it. The Tamil model writes Tamil letters.
    pub fn readable(self, text: &str) -> String {
        match self {
            Self::English => text.to_owned(),
            Self::Tanglish => tanglish::in_english_letters(text),
        }
    }
}
