use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::text::{is_word_part, with_capital, with_small_letter};

/// Stands for what a model couldn't understand.
pub const GAP: &str = "[…]";
/// A longer one ends the sentence, whatever the model wrote.
const LONGEST_PAUSE_IN_SENTENCE: f64 = 1.5;

/// One word as a model reports it, with times in seconds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RecognisedWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
    /// Whether the word continues the previous one, without a space between them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub join: bool,
}

impl RecognisedWord {
    pub fn new(text: impl Into<String>, start: f64, end: f64) -> Self {
        Self { text: text.into(), start, end, join: false }
    }

    /// Takes the place of sound that a model couldn't write.
    pub fn gap(duration: f64) -> Self {
        Self::new(GAP, 0.0, duration)
    }

    pub fn moved(&self, seconds: f64) -> Self {
        Self { start: self.start + seconds, end: self.end + seconds, ..self.clone() }
    }

    /// Without capitals and punctuation, to compare it with others.
    pub(crate) fn letters(&self) -> String {
        self.text.to_lowercase().chars().filter(|&letter| is_word_part(letter)).collect()
    }

    pub(crate) fn ends_sentence(&self) -> bool {
        let ending = self.text.strip_suffix('\'').unwrap_or(&self.text);
        !ending.ends_with("...") && ending.ends_with(['.', '?', '!'])
    }
}

pub fn text_of(words: &[RecognisedWord]) -> String {
    let mut text = String::new();
    for word in words {
        if !text.is_empty() && !word.join {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
    text
}

pub fn sentences(words: &[RecognisedWord]) -> impl Iterator<Item = &[RecognisedWord]> {
    words.chunk_by(|word, next| !word.ends_sentence() && next.start - word.end < LONGEST_PAUSE_IN_SENTENCE)
}

/// Whether one text says clearly more than another. A digit takes as long to say as a word. Every word counts once,
/// because a model that is stuck writes the same ones again and again.
pub fn says_more(first: &[RecognisedWord], second: &[RecognisedWord]) -> bool {
    let amount = |words: &[RecognisedWord]| -> usize {
        let different: HashSet<String> = words.iter().map(RecognisedWord::letters).collect();
        different.iter().flat_map(|word| word.chars()).map(|letter| if letter.is_numeric() { 5 } else { 1 }).sum()
    };
    4 * amount(first) > 5 * amount(second)
}

/// What a piece of sound ends with, when the next one goes on from there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ending {
    pub is_inside_sentence: bool,
    /// The first word after the cut, if one was heard.
    pub next_word: Option<String>,
}

/// Tidies the words of each piece, so that sentences read on across a cut.
#[derive(Default)]
pub(crate) struct SentenceJoiner {
    is_inside_sentence: bool,
    word_heard_next: Option<String>,
}

impl SentenceJoiner {
    /// The last piece has no ending.
    pub fn tidy(&mut self, piece: &[RecognisedWord], ending: Option<&Ending>) -> Vec<RecognisedWord> {
        let Some(last_heard) = piece.last() else { return Vec::new() };
        let mut words = piece.to_vec();
        for word in &mut words {
            word.text = without_abrupt_ending(&word.text);
        }
        words[0].text = if self.is_inside_sentence {
            self.continuing_sentence(&words[0].text)
        } else {
            starting_sentence(&words[0].text)
        };
        // With no word after the cut, the pause was still going on, and a long pause makes the first hearing unsure.
        let next_word = ending.and_then(|ending| ending.next_word.clone());
        let ended_in_pause = next_word.is_none() && last_heard.ends_sentence();
        self.is_inside_sentence = ending.is_some_and(|ending| ending.is_inside_sentence) && !ended_in_pause;
        self.word_heard_next = next_word;
        if self.is_inside_sentence
            && let Some(last) = words.last_mut()
            && last.text.ends_with('.')
        {
            last.text.pop();
        }
        words
    }

    /// TinyASR starts every piece with a capital. Inside a sentence, only a name, an abbreviation or "I" keeps it.
    fn continuing_sentence(&self, word: &str) -> String {
        let had_capital = self.word_heard_next.as_ref().is_some_and(|next| next.starts_with(char::is_uppercase));
        let is_abbreviation = word.chars().skip(1).any(char::is_uppercase);
        if had_capital || is_abbreviation || word == "I" || word.starts_with("I'") {
            return word.to_owned();
        }
        with_small_letter(word)
    }
}

/// Whisper sometimes starts a piece with a small letter.
fn starting_sentence(word: &str) -> String {
    if word == word.to_lowercase() { with_capital(word) } else { word.to_owned() }
}

/// When a piece stops right after its last word, TinyASR ends it with "..." in English and ".'" or "?'" in Tamil.
fn without_abrupt_ending(word: &str) -> String {
    const ENDINGS: [(&str, &str); 6] = [("...", "."), ("…", "."), (".'.", "."), (".'", "."), ("?'", "?"), ("!'", "!")];
    ENDINGS
        .iter()
        .find_map(|(ending, replacement)| word.strip_suffix(ending).map(|start| format!("{start}{replacement}")))
        .unwrap_or_else(|| word.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(texts: &[&str]) -> Vec<RecognisedWord> {
        texts.iter().map(|text| RecognisedWord::new(*text, 0.0, 0.0)).collect()
    }

    fn joined(
        joiner: &mut SentenceJoiner,
        first: &[&str],
        inside: bool,
        next: Option<&str>,
        second: &[&str],
    ) -> String {
        let ending = Ending { is_inside_sentence: inside, next_word: next.map(str::to_owned) };
        let mut all = joiner.tidy(&words(first), Some(&ending));
        all.extend(joiner.tidy(&words(second), None));
        text_of(&all)
    }

    #[test]
    fn reads_what_tinyasr_reports() {
        let json = r#"[{"text":"client","start":2.72,"end":3.08},{"text":"call","start":3.36,"end":3.40},{"text":"s.","start":3.4,"end":3.5,"join":true}]"#;
        let words: Vec<RecognisedWord> = serde_json::from_str(json).unwrap();
        assert_eq!(text_of(&words), "client calls.");
        assert_eq!(text_of(&[]), "");
    }

    #[test]
    fn joins_sentences_across_a_cut() {
        let mut joiner = SentenceJoiner::default();
        let cases: [(&[&str], bool, Option<&str>, &[&str], &str); 10] = [
            (
                &["Since", "the", "last..."],
                true,
                Some("release"),
                &["Release", "we", "moved."],
                "Since the last release we moved.",
            ),
            (&["I", "asked..."], true, Some("Priya"), &["Priya", "about", "it."], "I asked Priya about it."),
            (&["Spends", "a", "lot..."], true, None, &["Of", "time."], "Spends a lot of time."),
            (&["When", "it", "works..."], true, None, &["I", "smile."], "When it works I smile."),
            (&["It", "works..."], false, None, &["Thank", "you."], "It works. Thank you."),
            (&["One", "specimen."], true, None, &["People", "wait."], "One specimen. People wait."),
            (&["We", "sell..."], true, None, &["USB", "sticks."], "We sell USB sticks."),
            (&[], true, None, &["Hello."], "Hello."),
            (&["it", "works."], false, None, &["the", "end."], "It works. The end."),
            (&["iPhone", "calls."], false, None, &[GAP], "iPhone calls. […]"),
        ];
        for (first, inside, next, second, expected) in cases {
            assert_eq!(joined(&mut joiner, first, inside, next, second), expected);
        }
    }

    #[test]
    fn tidies_an_abrupt_ending() {
        for (word, expected) in [
            ("ஆகும்.'.", "ஆகும்."),
            ("call...", "call."),
            ("call…", "call."),
            ("பண்ணு.'", "பண்ணு."),
            ("வருதா?'", "வருதா?"),
            ("call?", "call?"),
            ("don't", "don't"),
        ] {
            assert_eq!(SentenceJoiner::default().tidy(&words(&["One", word]), None)[1].text, expected);
        }
    }

    #[test]
    fn compares_how_much_two_texts_say() {
        let says = |first: &str, second: &str| {
            let split = |text: &str| words(&text.split_whitespace().collect::<Vec<_>>());
            says_more(&split(first), &split(second))
        };
        let sentence = "Soon after the outbreak of hostilities, Britain initiated a naval blockade of Germany";
        assert!(says("In the yard. Their defence was good.", "In the yard."));
        assert!(!says("Six thousand of the three hundred thousand people", "6,000 of the 300,000 people"));
        assert!(!says(
            &format!("{sentence}, and the case of the case, and the case of the case, and the case."),
            sentence
        ));
        assert!(!says("We can not go.", "We cannot go."));
        assert!(says("Yes.", ""));
        assert!(!says("", ""));
    }
}
