//! Words for TinyASR to lean towards when the sound is close. It takes up to 32.

use tom_core::Language;
use tom_core::vocabulary::Vocabulary;

const MOST_HINTS: usize = 32;

/// In a Tamil sentence, the user's own words gained nothing from being hints. With a synthetic voice, TinyASR wrote 17 of
/// these correctly, against 5 without them.
const COMMON_IN_TANGLISH: [&str; 31] = [
    "server",
    "deploy",
    "merge",
    "branch",
    "pull request",
    "commit",
    "build",
    "bug",
    "error",
    "logs",
    "update",
    "download",
    "upload",
    "website",
    "login",
    "password",
    "project",
    "schedule",
    "database",
    "staging",
    "production",
    "dashboard",
    "demo",
    "deck",
    "slides",
    "laptop",
    "payment",
    "invoice",
    "client",
    "call",
    "review",
];

/// In English these are the user's own words, the newest first.
pub fn hints(language: Language, vocabulary: &Vocabulary) -> String {
    let words: Vec<&str> = match language {
        Language::English => vocabulary.words().iter().take(MOST_HINTS).map(|word| word.text.as_str()).collect(),
        Language::Tanglish => COMMON_IN_TANGLISH.to_vec(),
    };
    words.join(", ")
}

/// How far TinyASR leans towards the hints. More than this, and it writes words that nobody said. In an English test with
/// 25 names and words in the vocabulary, Tom wrote 99 of 125 correctly, against 50 without. Ordinary speech stayed as
/// accurate.
pub fn lean(language: Language) -> f32 {
    match language {
        Language::English => 2.5,
        Language::Tanglish => 1.3,
    }
}
