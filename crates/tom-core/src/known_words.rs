//! Words with one usual spelling, whatever the sound rules say. Most are English words that TinyASR writes in Tamil letters.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::tamil_spelling::VOWEL_REMOVER;

/// The usual spelling, then every way it appears in Tamil letters.
const TABLE: &str = include_str!("known_words.txt");

struct WordEnding {
    tamil: &'static str,
    typed: &'static str,
    replaces_vowel_remover: bool,
}

/// Tamil endings that people add to English words: "ஆபீஸுக்கு" is "officeku".
const ENDINGS: [WordEnding; 15] = [
    ending("லேருந்து", "lerundhu", false),
    ending("னு", "nu", false),
    ending("யிலிருந்து", "yilirundhu", false),
    ending("யில்", "yil", false),
    ending("யில", "yila", false),
    ending("குக்கு", "ku", false),
    ending("ுக்கு", "ku", true),
    ending("க்கு", "ku", false),
    ending("தான்", "dhaan", false),
    ending("ுல", "la", true),
    ending("ல", "la", false),
    ending("ஸ்", "s", false),
    ending("யா", "a", false),
    ending("ா", "a", true),
    ending("ு", "", true),
];

const fn ending(tamil: &'static str, typed: &'static str, replaces_vowel_remover: bool) -> WordEnding {
    WordEnding { tamil, typed, replaces_vowel_remover }
}

pub(crate) fn spelling(word: &str) -> Option<String> {
    let spellings = spellings();
    if let Some(spelling) = spellings.get(word) {
        return Some((*spelling).to_owned());
    }
    ENDINGS.iter().find_map(|ending| {
        let mut loan_word = word.strip_suffix(ending.tamil).filter(|stem| !stem.is_empty())?.to_owned();
        if ending.replaces_vowel_remover {
            loan_word.push(VOWEL_REMOVER);
        }
        let spelling = spellings.get(loan_word.as_str()).or_else(|| spellings.get(without_doubled_end(&loan_word)))?;
        Some(format!("{spelling}{}", ending.typed))
    })
}

/// Tamil doubles the last letter of many English words before an ending: "லேட்" becomes "லேட்டா".
fn without_doubled_end(word: &str) -> &str {
    let Some((start, last)) = word.char_indices().rev().nth(1).map(|(index, _)| word.split_at(index)) else {
        return word;
    };
    let is_doubled = word.chars().count() > 4 && last.ends_with(VOWEL_REMOVER) && start.ends_with(last);
    if is_doubled { start } else { word }
}

fn spellings() -> &'static HashMap<&'static str, &'static str> {
    static SPELLINGS: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    SPELLINGS.get_or_init(|| {
        let mut spellings = HashMap::new();
        for line in TABLE.lines() {
            let mut words = line.split(' ');
            let Some(spelling) = words.next() else { continue };
            for tamil in words {
                spellings.entry(tamil).or_insert(spelling);
            }
        }
        spellings
    })
}
