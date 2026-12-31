use tom_core::dictionary::Dictionary;
use tom_core::id::Id;
use tom_core::vocabulary::{Vocabulary, VocabularyStore, VocabularyWord};

/// The user's own words, and the form for them.
pub struct Words {
    pub vocabulary: Vocabulary,
    pub problem: Option<String>,
    pub text: String,
    pub mistakes: String,
    /// The word that the user is changing. Otherwise the form adds a new one.
    pub changing: Option<Id>,
    store: VocabularyStore,
}

impl Words {
    pub fn new(store: VocabularyStore) -> Self {
        let loaded = store.load();
        let problem = loaded.is_err().then(|| {
            store.set_damaged_file_aside();
            "Your vocabulary was damaged, so Tom started a new one. The old file is in Tom’s folder.".to_owned()
        });
        Self {
            vocabulary: loaded.unwrap_or_default(),
            problem,
            text: String::new(),
            mistakes: String::new(),
            changing: None,
            store,
        }
    }

    /// Returns whether texts that are already on the screen may look different now. That is so for every change that was
    /// saved.
    pub fn add(&mut self, text: &str, mistakes: &[&str]) -> bool {
        let mut changed = self.vocabulary.clone();
        changed.add(text, mistakes, is_ordinary(text));
        self.save(changed)
    }

    pub fn delete(&mut self, id: &Id) -> bool {
        let mut changed = self.vocabulary.clone();
        changed.remove(id);
        if self.changing.as_ref() == Some(id) {
            self.clear_form();
        }
        self.save(changed)
    }

    pub fn can_submit(&self) -> bool {
        !self.text.trim().is_empty()
    }

    pub fn submit(&mut self) -> bool {
        if !self.can_submit() {
            return false;
        }
        let mut changed = self.vocabulary.clone();
        if let Some(id) = &self.changing {
            changed.remove(id);
        }
        let mistakes: Vec<&str> = self.mistakes.split(',').collect();
        changed.add(&self.text, &mistakes, is_ordinary(&self.text));
        let is_saved = self.save(changed);
        if is_saved {
            self.clear_form();
        }
        is_saved
    }

    pub fn begin_changing(&mut self, word: &VocabularyWord) {
        self.changing = Some(word.id.clone());
        self.text.clone_from(&word.text);
        self.mistakes = word.mistakes.join(", ");
    }

    pub fn clear_form(&mut self) {
        self.text.clear();
        self.mistakes.clear();
        self.changing = None;
    }

    fn save(&mut self, changed: Vocabulary) -> bool {
        let result = self.store.save(&changed);
        self.problem = result.as_ref().err().map(|failure| format!("Tom couldn’t save your vocabulary: {failure}"));
        if result.is_ok() {
            self.vocabulary = changed;
        }
        result.is_ok()
    }
}

/// Whether it is also an ordinary word, such as Will or IT.
fn is_ordinary(text: &str) -> bool {
    Dictionary::default().contains(&text.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TemporaryFolder;
    use std::fs;

    #[test]
    fn adds_changes_and_deletes_words() {
        let folder = TemporaryFolder::new();
        let mut words = Words::new(VocabularyStore::new(folder.path()));
        assert!(!words.submit());
        (words.text, words.mistakes) = (" Karthik ".into(), "car thick, kartik,".into());
        assert!(words.submit() && words.text.is_empty());
        let word = words.vocabulary.words()[0].clone();
        assert_eq!((word.text.as_str(), word.mistakes.join("|")), ("Karthik", "car thick|kartik".into()));
        words.begin_changing(&word);
        assert_eq!(words.mistakes, "car thick, kartik");
        words.text = "Karthick".into();
        assert!(words.submit());
        let again = Words::new(VocabularyStore::new(folder.path()));
        assert_eq!(again.vocabulary.words().iter().map(|word| word.text.as_str()).collect::<Vec<_>>(), ["Karthick"]);
        assert!(words.delete(&words.vocabulary.words()[0].id.clone()) && words.vocabulary.words().is_empty());
    }

    #[test]
    fn keeps_a_damaged_file() {
        let folder = TemporaryFolder::new();
        fs::write(folder.path().join("vocabulary.json"), "[{").unwrap();
        let words = Words::new(VocabularyStore::new(folder.path()));
        assert!(words.problem.is_some());
        assert_eq!(fs::read_to_string(folder.path().join("vocabulary (damaged).json")).unwrap(), "[{");
    }
}
