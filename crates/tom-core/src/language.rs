use serde::{Deserialize, Serialize};

use crate::tanglish;
use crate::transcript::{RecognisedWord, text_of};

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

    /// The words of a sentence as the user should see them. Other letters don't make more or fewer words of it, so each one
    /// keeps its time.
    pub fn readable_words(self, sentence: &[RecognisedWord]) -> Vec<RecognisedWord> {
        let text = self.readable(&text_of(sentence));
        let words = sentence.iter().zip(text.split(' '));
        words.map(|(word, text)| RecognisedWord { text: text.to_owned(), ..word.clone() }).collect()
    }
}
