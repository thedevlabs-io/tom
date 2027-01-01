//! Writes Tamil the way people type it in English letters, so "ஆயிடுச்சு" becomes "aayiduchu".

use unicode_normalization::UnicodeNormalization;

use crate::known_words;
use crate::tamil_spelling::{self, F_MAKER, VOWEL_REMOVER};

pub fn in_english_letters(text: &str) -> String {
    let text: String = text.nfc().collect();
    let runs = runs(&text);
    let converted: String = runs
        .iter()
        .enumerate()
        .map(|(index, run)| {
            if !is_tamil(run) {
                return (*run).to_owned();
            }
            if let Some(spelling) = known_words::spelling(run) {
                return spelling;
            }
            let next_word = if runs.get(index + 1) == Some(&" ") { runs.get(index + 2).copied() } else { None };
            tamil_spelling::english(without_link(run, next_word))
        })
        .collect();
    starting_sentences_with_capitals(&converted)
}

/// Splits the text into stretches that are entirely Tamil or entirely something else.
fn runs(text: &str) -> Vec<&str> {
    let mut runs = Vec::new();
    let mut start = 0;
    for (index, letter) in text.char_indices().skip(1) {
        if is_tamil(&text[start..]) != is_tamil_letter(letter) {
            runs.push(&text[start..index]);
            start = index;
        }
    }
    if start < text.len() {
        runs.push(&text[start..]);
    }
    runs
}

fn is_tamil(run: &str) -> bool {
    run.starts_with(is_tamil_letter)
}

fn is_tamil_letter(letter: char) -> bool {
    ('\u{0B80}'..='\u{0BFF}').contains(&letter)
}

/// Written Tamil repeats the next word's first consonant at the end of a word ("நாளைக்குக் காலை"). Nobody types it.
fn without_link<'a>(word: &'a str, next_word: Option<&str>) -> &'a str {
    let Some(bare) = word.strip_suffix(VOWEL_REMOVER) else { return word };
    let Some(link) = bare.chars().next_back().filter(|letter| "கசதப".contains(*letter)) else { return word };
    if !next_word.is_some_and(|next| next.starts_with(link)) {
        return word;
    }
    let rest = &bare[..bare.len() - link.len_utf8()];
    // Tamil words that TinyASR links end in a vowel. Words of one syllable are English ones, like "டைப்".
    if rest.ends_with([VOWEL_REMOVER, F_MAKER]) || syllable_count(rest) <= 1 { word } else { rest }
}

fn syllable_count(letters: &str) -> usize {
    let bare_consonants = letters.chars().filter(|&letter| letter == VOWEL_REMOVER).count();
    letters.chars().filter(|letter| ('\u{0B85}'..='\u{0BB9}').contains(letter)).count() - bare_consonants
}

fn starting_sentences_with_capitals(text: &str) -> String {
    let mut is_start = true;
    let mut sentence_ended = false;
    let mut result = String::with_capacity(text.len());
    for letter in text.chars() {
        if letter.is_whitespace() {
            is_start |= sentence_ended;
            result.push(letter);
            continue;
        }
        sentence_ended = ".?!".contains(letter);
        if is_start && letter.is_alphanumeric() {
            is_start = false;
            result.extend(letter.to_uppercase());
        } else {
            result.push(letter);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spells_tamil_by_its_sound() {
        for (tamil, typed) in [
            ("ஆயிடுச்சு", "aayiduchu"),
            ("பண்ணிட்டு", "pannittu"),
            ("நாளைக்கு", "naalaikku"),
            ("இருக்கு", "irukku"),
            ("பண்ணனும்", "pannanum"),
            ("மழை", "mazhai"),
            ("என்று", "endru"),
            ("நினைக்கிறேன்", "ninaikkiren"),
            ("அப்புறம்", "appuram"),
            ("பண்றேன்", "panren"),
            ("சரி", "sari"),
            ("இந்த", "indha"),
            ("ரொம்ப", "romba"),
            ("கொஞ்சம்", "konjam"),
            ("வாங்க", "vaanga"),
            ("வேண்டாம்", "vendaam"),
            ("பார்க்க", "paarka"),
            ("எடுத்து", "eduthu"),
            ("நன்றி", "nandri"),
            ("வெற்றி", "vetri"),
            ("என்கிட்ட", "enkitta"),
            ("முடிஞ்சது", "mudinjadhu"),
            ("அம்மா", "amma"),
            ("வா", "vaa"),
            ("ஞாயிறு", "nyaayiru"),
            ("தெரியாது", "theriyaadhu"),
            ("கஷ்டம்", "kashtam"),
            ("போய்", "poi"),
            ("ஏன்", "yen"),
            ("ஏன்னா", "yenna"),
            ("ஆனா", "aana"),
            ("காரா", "kaara"),
            ("செக்கு", "chekku"),
            ("போனா", "pona"),
        ] {
            assert_eq!(in_english_letters(tamil).to_lowercase(), typed);
        }
    }

    #[test]
    fn spells_english_words_the_english_way() {
        for (tamil, typed) in [
            ("மீட்டிங்", "meeting"),
            ("மீட்டிங்க்கு", "meetingku"),
            ("ஆபீஸுக்கு", "officeku"),
            ("சர்வர்ல", "serverla"),
            ("லீவு", "leave"),
            ("கரெக்டா", "correcta"),
            ("ரெடியா", "readya"),
            ("ஃபைல்ஸ்", "files"),
            ("காபி", "coffee"),
            ("காப்பி", "copy"),
            ("கொஸ்டின்னு", "questionnu"),
            ("லேட்டா", "latea"),
            ("பஸ்ஸுக்கு", "busku"),
            ("டிக்கெட்டு", "ticket"),
            ("சென்னையில்", "chennaiyil"),
            ("மீட்டிங்குக்கு", "meetingku"),
        ] {
            assert_eq!(in_english_letters(tamil).to_lowercase(), typed);
        }
    }

    #[test]
    fn writes_whole_sentences() {
        for (heard, written) in [
            (
                "மீட்டிங்க்கு லேட் ஆயிடுச்சு, traffic. நாளைக்கு client call இருக்கா?",
                "Meetingku late aayiduchu, traffic. Naalaikku client call irukka?",
            ),
            ("நாளைக்குக் காலையில் மழை வரும்.", "Naalaikku kaalaiyil mazhai varum."),
            ("ஸ்கிப் பண்ணு, ஹெல்ப் பண்ணு", "Skip pannu, help pannu"),
            ("Open thedevlabs.io and version 2.0. thanks", "Open thedevlabs.io and version 2.0. Thanks"),
            ("", ""),
        ] {
            assert_eq!(in_english_letters(heard), written);
        }
    }

    /// Some keyboards write a vowel sign with two parts.
    #[test]
    fn understands_vowels_in_two_parts() {
        assert_eq!(in_english_letters("க\u{0BC6}\u{0BBE}ஞ்சம்"), in_english_letters("க\u{0BCA}ஞ்சம்"));
    }
}
