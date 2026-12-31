use tom_core::Failure;
use tom_core::dictation_history::{DictationHistory, HistoryLength, SavedDictation};
use tom_core::id::Id;
use tom_system::local_time::Day;
use unicode_normalization::UnicodeNormalization;

use crate::text_edit::TextEdit;

/// The dictations that Tom keeps, as the window shows them.
pub struct Dictations {
    pub search: String,
    pub is_confirming_delete_all: bool,
    pub problem: Option<String>,
    /// What the user is correcting, also while they look at another page.
    pub edit: TextEdit,
    pub edited: Option<Id>,
    /// The one that was copied last, and until when the window says so.
    pub copied: Option<(Id, f64)>,
    pub history: DictationHistory,
    entries: Vec<Entry>,
}

pub struct Entry {
    pub dictation: SavedDictation,
    pub day: Day,
    /// What a search looks through.
    letters: String,
}

impl Dictations {
    pub fn new(history: DictationHistory, length: HistoryLength) -> Self {
        let mut dictations = Self {
            search: String::new(),
            is_confirming_delete_all: false,
            problem: None,
            edit: TextEdit::default(),
            edited: None,
            copied: None,
            history,
            entries: Vec::new(),
        };
        dictations.delete_old(length);
        dictations
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Newest first.
    pub fn found(&self) -> Vec<&Entry> {
        let wanted = searchable(self.search.trim());
        self.entries.iter().filter(|entry| wanted.is_empty() || entry.letters.contains(&wanted)).collect()
    }

    pub fn load(&mut self) {
        self.attempt(|_| Ok(()));
    }

    pub fn delete(&mut self, id: &Id) {
        if self.edited.as_ref() == Some(id) {
            self.edit.cancel();
        }
        self.attempt(|history| history.delete(id));
    }

    pub fn delete_all(&mut self) {
        self.edit.cancel();
        self.attempt(DictationHistory::delete_all);
    }

    pub fn delete_old(&mut self, length: HistoryLength) {
        self.attempt(|history| history.delete_old(length));
    }

    /// Opens a dictation to correct it.
    pub fn correct(&mut self, id: &Id) {
        if self.is_open(id) || !self.leave_edit() {
            return;
        }
        if let Some(entry) = self.entries.iter().find(|entry| entry.dictation.id == *id) {
            self.edit.begin(&entry.dictation.text);
            self.edited = Some(id.clone());
        }
    }

    fn is_open(&self, id: &Id) -> bool {
        self.edit.draft.is_some() && self.edited.as_ref() == Some(id)
    }

    pub fn finish_edit(&mut self) {
        let mut edit = std::mem::take(&mut self.edit);
        edit.finish(|text| self.save(text));
        self.edit = edit;
    }

    /// Returns whether nothing is open any more.
    pub fn leave_edit(&mut self) -> bool {
        let mut edit = std::mem::take(&mut self.edit);
        let is_closed = edit.leave(|text| self.save(text));
        self.edit = edit;
        is_closed
    }

    /// Without any text, there is nothing left to keep.
    fn save(&mut self, text: &str) -> bool {
        let Some(id) = self.edited.clone() else { return false };
        self.attempt(|history| if text.is_empty() { history.delete(&id) } else { history.replace(&id, text) })
    }

    fn attempt(&mut self, change: impl FnOnce(&DictationHistory) -> Result<(), Failure>) -> bool {
        let result = change(&self.history).and_then(|()| self.history.all());
        self.problem = result.as_ref().err().map(|failure| format!("Tom can’t open your dictations: {failure}"));
        let Ok(dictations) = result else { return false };
        self.entries = dictations.into_iter().map(Entry::new).collect();
        true
    }
}

impl Entry {
    fn new(dictation: SavedDictation) -> Self {
        Self { day: Day::of(dictation.date), letters: searchable(&dictation.text), dictation }
    }
}

/// Without capitals and accents, so that "resume" finds "Résumé".
fn searchable(text: &str) -> String {
    let letters = text.nfd().filter(|letter| !('\u{0300}'..='\u{036F}').contains(letter));
    letters.flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TemporaryFolder;
    use tom_core::Language;
    use tom_core::moment::Moment;

    fn dictations(folder: &TemporaryFolder, texts: &[&str]) -> Dictations {
        let history = DictationHistory::new(folder.path());
        for text in texts {
            let dictation = SavedDictation::new(Moment::now(), Language::English, *text);
            history.add(dictation, HistoryLength::Forever).unwrap();
        }
        Dictations::new(history, HistoryLength::Forever)
    }

    fn texts(dictations: &Dictations) -> Vec<&str> {
        dictations.found().into_iter().map(|entry| entry.dictation.text.as_str()).collect()
    }

    #[test]
    fn finds_words_whatever_their_capitals_and_accents() {
        let folder = TemporaryFolder::new();
        let mut dictations = dictations(&folder, &["Send the Résumé.", "Merge it.", "நாளைக்கு call."]);
        assert_eq!(texts(&dictations), ["நாளைக்கு call.", "Merge it.", "Send the Résumé."]);
        for (search, expected) in [(" resume ", 1), ("MERGE", 1), ("நாளை", 1), ("e", 2), ("nothing", 0)] {
            search.clone_into(&mut dictations.search);
            assert_eq!(dictations.found().len(), expected, "{search}");
        }
    }

    #[test]
    fn corrects_and_deletes() {
        let folder = TemporaryFolder::new();
        let mut dictations = dictations(&folder, &["First.", "Second."]);
        let [second, first] = [0, 1].map(|index| dictations.entries[index].dictation.id.clone());
        dictations.correct(&first);
        dictations.edit.draft = Some("The first one.".into());
        dictations.correct(&second);
        assert_eq!(texts(&dictations), ["Second.", "The first one."]);
        assert_eq!(
            (dictations.edited.clone(), dictations.edit.draft.as_deref()),
            (Some(second.clone()), Some("Second."))
        );
        dictations.edit.draft = Some(String::new());
        dictations.finish_edit();
        assert_eq!(texts(&dictations), ["The first one."]);
        dictations.delete_all();
        assert!(dictations.is_empty() && dictations.problem.is_none());
    }
}
