use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::ops::Range;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::failure::Failure;
use crate::id::Id;
use crate::storage;
use crate::text::{is_word_part, tidy, with_capital};
use crate::transcript::{RecognisedWord, text_of};
use crate::word_times;

/// A word or name that Tom should know, and how Tom has got it wrong before.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VocabularyWord {
    pub id: Id,
    pub text: String,
    pub mistakes: Vec<String>,
    /// Whether it is also an ordinary word, such as Will or IT. Then Tom must not change the capitals of every "will". The
    /// first files didn't say it, so Tom only corrects the mistakes of those words.
    #[serde(default = "yes")]
    pub is_ordinary: bool,
}

fn yes() -> bool {
    true
}

impl VocabularyWord {
    pub fn new(text: &str, mistakes: &[&str], is_ordinary: bool) -> Self {
        let mistakes = mistakes.iter().map(|mistake| (*mistake).to_owned()).collect();
        Self { id: Id::new(), text: text.to_owned(), mistakes, is_ordinary }
    }
}

/// Something to look for in a text.
#[derive(Clone, Debug)]
struct Wanted {
    /// In lower case and without the spaces between them, because a text may have more than one.
    words: Vec<String>,
    /// What takes its place. An ordinary word stays as it is, but is looked for as well: otherwise its mistake would be
    /// found inside it, "Dev Labs" in "The Dev Labs".
    correction: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Vocabulary {
    words: Vec<VocabularyWord>,
    /// By their first letter. Of two that start at the same place, the longer one comes first.
    wanted: HashMap<char, Vec<Wanted>>,
}

impl PartialEq for Vocabulary {
    fn eq(&self, other: &Self) -> bool {
        self.words == other.words
    }
}

impl Vocabulary {
    /// The newest word comes first.
    pub fn new(words: Vec<VocabularyWord>) -> Self {
        let wanted = wanted(&words);
        Self { words, wanted }
    }

    pub fn words(&self) -> &[VocabularyWord] {
        &self.words
    }

    /// Adds the mistakes to the word if it is there already. A text is either a word or a mistake, and the newest answer
    /// counts: if a word turns out to be a mistake, its own mistakes now belong to the new word.
    pub fn add(&mut self, text: &str, mistakes: &[&str], is_ordinary: bool) {
        let text = tidy(text);
        if text.is_empty() {
            return;
        }
        let mistakes: Vec<String> =
            mistakes.iter().map(|mistake| tidy(mistake)).filter(|mistake| !mistake.is_empty()).collect();
        let is_new_answer = |other: &str| mistakes.iter().chain([&text]).any(|new| is_same(new, other));
        let (replaced, mut others): (Vec<_>, Vec<_>) = self.words.drain(..).partition(|word| is_new_answer(&word.text));
        // If the user turns an answer around, the word itself was a mistake until now.
        let known = replaced.iter().flat_map(|word| {
            let is_same_word = is_same(&word.text, &text);
            word.mistakes.iter().filter(|mistake| is_same_word || !is_same(mistake, &text)).collect::<Vec<_>>()
        });
        let mut all: Vec<String> = Vec::new();
        for mistake in known.chain(&mistakes) {
            if !all.iter().any(|other| is_same(other, mistake)) {
                all.push(mistake.clone());
            }
        }
        for word in &mut others {
            word.mistakes.retain(|mistake| !is_new_answer(mistake));
        }
        let id = replaced.iter().find(|word| is_same(&word.text, &text)).map_or_else(Id::new, |word| word.id.clone());
        others.insert(0, VocabularyWord { id, text, mistakes: all, is_ordinary });
        *self = Self::new(others);
    }

    pub fn remove(&mut self, id: &Id) {
        let mut words = std::mem::take(&mut self.words);
        words.retain(|word| word.id != *id);
        *self = Self::new(words);
    }

    /// Replaces the mistakes, and writes the words themselves with the right capitals. It goes through the text only once:
    /// otherwise "The Dev Labs" instead of "Dev Labs" would turn into "The The Dev Labs".
    pub fn corrected(&self, text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        let mut end = 0;
        for (place, correction) in self.corrections(text) {
            result.push_str(&text[end..place.start]);
            result.push_str(&correction);
            end = place.end;
        }
        result + &text[end..]
    }

    /// Corrects the words of a sentence. What takes the place of several words shares their time.
    pub fn corrected_words(&self, sentence: &[RecognisedWord]) -> Vec<RecognisedWord> {
        let mut result = Vec::with_capacity(sentence.len());
        let mut end = 0;
        for changed in self.changed_words(sentence) {
            result.extend_from_slice(&sentence[end..changed.start]);
            let words = &sentence[changed.clone()];
            let text = self.corrected(&text_of(words));
            let texts: Vec<&str> = text.split_whitespace().collect();
            if texts.len() == words.len() {
                let renamed = words.iter().zip(texts);
                result.extend(renamed.map(|(word, text)| RecognisedWord { text: text.to_owned(), ..word.clone() }));
            } else {
                result.extend(word_times::spread(&texts, words[0].start..words[words.len() - 1].end, &[]));
            }
            end = changed.end;
        }
        result.extend_from_slice(&sentence[end..]);
        result
    }

    /// Which words of the sentence have to be corrected together.
    fn changed_words(&self, sentence: &[RecognisedWord]) -> Vec<Range<usize>> {
        let starts = sentence.iter().scan(0, |next, word| Some(std::mem::replace(next, *next + word.text.len() + 1)));
        let starts: Vec<usize> = starts.collect();
        let word_at = |position: usize| starts.partition_point(|&start| start <= position) - 1;
        let mut changed: Vec<Range<usize>> = Vec::new();
        for (place, _) in self.corrections(&text_of(sentence)) {
            let words = word_at(place.start)..word_at(place.end - 1) + 1;
            match changed.last_mut().filter(|last| words.start < last.end) {
                Some(last) => last.end = last.end.max(words.end),
                None => changed.push(words),
            }
        }
        changed
    }

    /// Every place in the text that is wrong, and what belongs there.
    fn corrections(&self, text: &str) -> Vec<(Range<usize>, String)> {
        let mut corrections = Vec::new();
        let mut previous = None;
        let mut start = 0;
        while let Some(letter) = text[start..].chars().next() {
            let found = if previous.is_some_and(is_word_part) { None } else { self.find_at_start(&text[start..]) };
            let place = start..start + found.map_or(letter.len_utf8(), |(_, length)| length);
            let part = &text[place.clone()];
            if let Some(correction) = found.and_then(|(wanted, _)| wanted.correction.as_deref()) {
                corrections.push((place.clone(), capitalised(correction, part)));
            }
            previous = part.chars().next_back();
            start = place.end;
        }
        corrections
    }

    fn find_at_start(&self, text: &str) -> Option<(&Wanted, usize)> {
        let first = text.chars().next()?.to_lowercase().next()?;
        self.wanted.get(&first)?.iter().find_map(|wanted| wanted.length_at_start(text).map(|length| (wanted, length)))
    }
}

impl Wanted {
    /// How much of the text it takes, whatever the capitals and the spaces. Only whole words count.
    fn length_at_start(&self, text: &str) -> Option<usize> {
        let mut rest = text;
        for (index, word) in self.words.iter().enumerate() {
            if index > 0 {
                let after_space = rest.trim_start();
                if after_space.len() == rest.len() {
                    return None;
                }
                rest = after_space;
            }
            rest = without_start(rest, word)?;
        }
        (!rest.starts_with(is_word_part)).then(|| text.len() - rest.len())
    }
}

fn without_start<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let mut wanted = start.chars();
    let mut letters = text.chars();
    while !wanted.as_str().is_empty() {
        let is_equal = letters.next()?.to_lowercase().all(|letter| wanted.next() == Some(letter));
        if !is_equal {
            return None;
        }
    }
    Some(letters.as_str())
}

fn wanted(words: &[VocabularyWord]) -> HashMap<char, Vec<Wanted>> {
    let mut corrections: BTreeMap<String, Option<&str>> = BTreeMap::new();
    // The newest word comes last here, so that it wins.
    for word in words.iter().rev().filter(|word| !word.is_ordinary) {
        corrections.insert(key(&word.text), Some(&word.text));
    }
    for word in words.iter().rev() {
        for mistake in &word.mistakes {
            corrections.insert(key(mistake), Some(&word.text));
        }
    }
    for word in words {
        corrections.entry(key(&word.text)).or_insert(None);
    }
    let mut wanted: HashMap<char, Vec<Wanted>> = HashMap::new();
    for (key, correction) in corrections {
        let Some(first) = key.chars().next() else { continue };
        let words = key.split(' ').map(str::to_owned).collect();
        wanted.entry(first).or_default().push(Wanted { words, correction: correction.map(str::to_owned) });
    }
    for candidates in wanted.values_mut() {
        candidates.sort_by_key(|wanted| {
            std::cmp::Reverse(wanted.words.iter().map(|word| word.chars().count() + 1).sum::<usize>())
        });
    }
    wanted
}

/// Keeps the capital at the start of a sentence. A name brings its own capitals.
fn capitalised(correction: &str, found: &str) -> String {
    let needs_capital = found.starts_with(char::is_uppercase) && !correction.contains(char::is_uppercase);
    if needs_capital { with_capital(correction) } else { correction.to_owned() }
}

fn key(text: &str) -> String {
    tidy(text).to_lowercase()
}

fn is_same(first: &str, second: &str) -> bool {
    key(first) == key(second)
}

/// Where the vocabulary is kept.
#[derive(Clone)]
pub struct VocabularyStore {
    folder: PathBuf,
}

impl VocabularyStore {
    pub fn standard() -> Self {
        Self::new(storage::folder())
    }

    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }

    pub fn load(&self) -> Result<Vocabulary, Failure> {
        if !self.file().exists() {
            return Ok(Vocabulary::default());
        }
        Ok(Vocabulary::new(serde_json::from_slice(&fs::read(self.file())?)?))
    }

    /// Keeps a file that Tom can't read, so that the next word doesn't overwrite it.
    pub fn set_damaged_file_aside(&self) {
        drop(fs::rename(self.file(), self.folder.join("vocabulary (damaged).json")));
    }

    pub fn save(&self, vocabulary: &Vocabulary) -> Result<(), Failure> {
        storage::locked(&self.folder, || storage::write(&self.file(), &serde_json::to_vec(&vocabulary.words)?))
    }

    fn file(&self) -> PathBuf {
        self.folder.join("vocabulary.json")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TemporaryFolder;

    fn check(vocabulary: &Vocabulary, cases: &[(&str, &str)]) {
        for (text, corrected) in cases {
            assert_eq!(vocabulary.corrected(text), *corrected);
        }
    }

    #[test]
    fn replaces_whole_words() {
        let vocabulary = Vocabulary::new(vec![
            VocabularyWord::new("midweek", &["midweed", "mid weed"], false),
            VocabularyWord::new("Postbox", &["post bugs"], false),
            VocabularyWord::new("C++", &["see plus plus"], false),
            VocabularyWord::new("நாளை", &["naalai"], false),
        ]);
        check(
            &vocabulary,
            &[
                ("I realise it midweed.", "I realise it midweek."),
                ("Mid weed is fine, midweed's too.", "Midweek is fine, midweek's too."),
                ("Send it with post  bugs, not postbox.", "Send it with Postbox, not Postbox."),
                ("We write see plus plus.", "We write C++."),
                ("The midweeds stay.", "The midweeds stay."),
                ("Nothing to fix here.", "Nothing to fix here."),
                ("“Post\nbugs” and POST BUGS", "“Postbox” and Postbox"),
                ("naalai, நாளைக்கு", "நாளை, நாளைக்கு"),
                ("", ""),
            ],
        );
    }

    #[test]
    fn corrects_every_word_only_once() {
        let vocabulary = Vocabulary::new(vec![
            VocabularyWord::new("The Dev Labs", &["Dev Labs"], true),
            VocabularyWord::new("Karthik Raja", &["Karthik"], false),
            VocabularyWord::new("Will", &[], true),
            VocabularyWord::new("US", &[], true),
            VocabularyWord::new("IT", &[], true),
            VocabularyWord::new("board", &["port"], true),
            VocabularyWord::new("port", &["bort"], true),
        ]);
        check(
            &vocabulary,
            &[
                ("The Dev Labs is hiring. Dev Labs grows.", "The Dev Labs is hiring. The Dev Labs grows."),
                ("Karthik Raja called.", "Karthik Raja called."),
                ("Karthik called.", "Karthik Raja called."),
                ("When will they tell us that it works?", "When will they tell us that it works?"),
                ("Use the port, not the bort.", "Use the board, not the port."),
            ],
        );
    }

    #[test]
    fn keeps_the_times_of_corrected_words() {
        let vocabulary = Vocabulary::new(vec![
            VocabularyWord::new("midweek", &["mid weed"], false),
            VocabularyWord::new("The Dev Labs", &["Dev Labs"], false),
            VocabularyWord::new("Karthik", &["Cartic"], false),
        ]);
        let corrected = |text: &str| -> Vec<(String, f64, f64)> {
            let words = text.split(' ').enumerate();
            let words: Vec<_> = words.map(|(at, word)| RecognisedWord::new(word, at as f64, at as f64 + 0.8)).collect();
            let words = vocabulary.corrected_words(&words);
            words.into_iter().map(|word| (word.text, word.start, word.end)).collect()
        };
        let word = |text: &str, start, end| (text.to_owned(), start, end);
        assert_eq!(
            corrected("Call cartic, please."),
            [word("Call", 0.0, 0.8), word("Karthik,", 1.0, 1.8), word("please.", 2.0, 2.8)]
        );
        assert_eq!(
            corrected("The mid weed's (mid weed) call"),
            [word("The", 0.0, 0.8), word("midweek's", 1.0, 2.8), word("(midweek)", 3.0, 4.8), word("call", 5.0, 5.8)]
        );
        // Three words share the time of two.
        let names = corrected("At Dev Labs");
        assert_eq!(names.iter().map(|(text, ..)| text.as_str()).collect::<Vec<_>>(), ["At", "The", "Dev", "Labs"]);
        assert!(names[1].1 == 1.0 && names[1].2 == names[2].1 && (names[3].2 - 2.8).abs() < 1e-9, "{names:?}");
        assert_eq!(corrected("Nothing here"), [word("Nothing", 0.0, 0.8), word("here", 1.0, 1.8)]);
    }

    #[test]
    fn counts_on_the_newest_answer() {
        let mut vocabulary = Vocabulary::default();
        vocabulary.add("Kartik", &["car thick"], false);
        vocabulary.add("Karthik", &["Kartik"], false);
        check(&vocabulary, &[("Kartik and car thick", "Karthik and Karthik")]);
        // There is a second person, who really is called Kartik.
        vocabulary.add("Kartik", &[], true);
        check(&vocabulary, &[("Kartik and car thick", "Kartik and Karthik")]);
        vocabulary.add("Cartier", &["car thick"], false);
        check(&vocabulary, &[("car thick", "Cartier")]);
        // Turning an answer around doesn't make a word its own mistake.
        vocabulary.add("Marc", &["Mark"], false);
        vocabulary.add("Mark", &["Marc"], true);
        check(&vocabulary, &[("Let me mark what Marc said", "Let me mark what Mark said")]);
    }

    #[test]
    fn collects_the_mistakes_of_a_word() {
        let mut vocabulary = Vocabulary::default();
        vocabulary.add(" Post  Box ", &["post bugs", ""], false);
        vocabulary.add("Karthik", &[], false);
        vocabulary.add("post box", &["Post Bugs", " post  bocks "], false);
        assert_eq!(
            vocabulary.words().iter().map(|word| word.text.as_str()).collect::<Vec<_>>(),
            ["post box", "Karthik"]
        );
        assert_eq!(vocabulary.words()[0].mistakes, ["post bugs", "post bocks"]);
        let id = vocabulary.words()[0].id.clone();
        vocabulary.remove(&id);
        check(&vocabulary, &[("post bugs", "post bugs")]);
    }

    #[test]
    fn is_kept_in_a_file() {
        let folder = TemporaryFolder::new();
        let store = VocabularyStore::new(&*folder);
        assert!(store.load().unwrap().words().is_empty());
        let vocabulary = Vocabulary::new(vec![VocabularyWord::new("Karthik", &["car thick"], false)]);
        store.save(&vocabulary).unwrap();
        assert_eq!(store.load().unwrap(), vocabulary);
        let old = r#"[{"id":"7B0C1E0A-6A0B-4F5A-9D53-0B6B9B1D2C3E","text":"Will","mistakes":["wheel"]}]"#;
        fs::write(folder.join("vocabulary.json"), old).unwrap();
        assert_eq!(store.load().unwrap().corrected("They will wheel it"), "They will Will it");
    }
}
