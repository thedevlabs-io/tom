//! Small helpers for words, whatever their script.

/// Letters, digits and the marks that belong to a letter, such as a Tamil vowel sign.
pub(crate) fn is_word_part(letter: char) -> bool {
    letter.is_alphanumeric() || is_mark(letter)
}

/// The marks of the scripts that Tom writes, and the accents that can follow a Latin letter.
fn is_mark(letter: char) -> bool {
    matches!(letter, '\u{0300}'..='\u{036F}' | '\u{0B82}' | '\u{0BBE}'..='\u{0BCD}' | '\u{0BD7}')
}

pub(crate) fn with_capital(word: &str) -> String {
    changing_first_letter(word, |letter| letter.to_uppercase().collect())
}

pub(crate) fn with_small_letter(word: &str) -> String {
    changing_first_letter(word, |letter| letter.to_lowercase().collect())
}

fn changing_first_letter(word: &str, change: impl Fn(char) -> String) -> String {
    let mut letters = word.chars();
    letters.next().map(|first| change(first) + letters.as_str()).unwrap_or_default()
}

/// Single spaces between the words, and none around them.
pub(crate) fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
