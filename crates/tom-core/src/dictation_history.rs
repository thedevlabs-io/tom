use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::failure::Failure;
use crate::id::Id;
use crate::language::Language;
use crate::moment::{DAY, Moment};
use crate::storage;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedDictation {
    pub id: Id,
    pub date: Moment,
    pub language: Language,
    pub text: String,
}

impl SavedDictation {
    pub fn new(date: Moment, language: Language, text: impl Into<String>) -> Self {
        Self { id: Id::new(), date, language, text: text.into() }
    }
}

/// How long dictations are kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryLength {
    Nothing,
    Week,
    #[default]
    Month,
    Forever,
}

impl HistoryLength {
    pub const ALL: [Self; 4] = [Self::Nothing, Self::Week, Self::Month, Self::Forever];

    pub fn name(self) -> &'static str {
        match self {
            Self::Nothing => "Don’t keep them",
            Self::Week => "For 7 days",
            Self::Month => "For 30 days",
            Self::Forever => "Until I delete them",
        }
    }

    fn includes(self, date: Moment, now: Moment) -> bool {
        let days = match self {
            Self::Nothing => 0.0,
            Self::Week => 7.0,
            Self::Month => 30.0,
            Self::Forever => return true,
        };
        now.seconds_since(date) < days * DAY
    }
}

/// The dictations Tom keeps, oldest first in the file.
#[derive(Clone)]
pub struct DictationHistory {
    folder: PathBuf,
}

impl DictationHistory {
    pub fn standard() -> Self {
        Self::new(storage::folder())
    }

    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }

    /// Newest first.
    pub fn all(&self) -> Result<Vec<SavedDictation>, Failure> {
        let mut dictations = storage::locked(&self.folder, || self.read())?;
        dictations.reverse();
        Ok(dictations)
    }

    pub fn add(&self, dictation: SavedDictation, length: HistoryLength) -> Result<(), Failure> {
        let now = dictation.date;
        self.change(|dictations| {
            dictations.push(dictation);
            dictations.retain(|dictation| length.includes(dictation.date, now));
        })
    }

    pub fn delete(&self, id: &Id) -> Result<(), Failure> {
        self.change(|dictations| dictations.retain(|dictation| dictation.id != *id))
    }

    pub fn replace(&self, id: &Id, text: &str) -> Result<(), Failure> {
        self.change(|dictations| {
            for dictation in dictations.iter_mut().filter(|dictation| dictation.id == *id) {
                text.clone_into(&mut dictation.text);
            }
        })
    }

    pub fn delete_all(&self) -> Result<(), Failure> {
        self.change(Vec::clear)
    }

    pub fn delete_old(&self, length: HistoryLength) -> Result<(), Failure> {
        let now = Moment::now();
        self.change(|dictations| dictations.retain(|dictation| length.includes(dictation.date, now)))
    }

    /// How many dictations a shorter history would delete.
    pub fn count_old(&self, length: HistoryLength) -> Result<usize, Failure> {
        let now = Moment::now();
        Ok(self.all()?.iter().filter(|dictation| !length.includes(dictation.date, now)).count())
    }

    /// The old file, if Tom couldn't read it and had to start again.
    pub fn file_set_aside(&self) -> Option<PathBuf> {
        Some(self.damaged_file()).filter(|file| file.exists())
    }

    fn change(&self, edit: impl FnOnce(&mut Vec<SavedDictation>)) -> Result<(), Failure> {
        storage::locked(&self.folder, || {
            let mut dictations = self.read()?;
            edit(&mut dictations);
            storage::write(&self.file(), &serde_json::to_vec(&dictations)?)
        })
    }

    fn read(&self) -> Result<Vec<SavedDictation>, Failure> {
        if !self.file().exists() {
            return Ok(Vec::new());
        }
        let content = fs::read(self.file())?;
        if let Ok(dictations) = serde_json::from_slice(&content) {
            return Ok(dictations);
        }
        fs::rename(self.file(), self.damaged_file())?;
        Ok(Vec::new())
    }

    fn file(&self) -> PathBuf {
        self.folder.join("dictations.json")
    }

    fn damaged_file(&self) -> PathBuf {
        self.folder.join("dictations (damaged).json")
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;
    use crate::testing::TemporaryFolder;

    fn dictation(text: &str, days_ago: f64) -> SavedDictation {
        SavedDictation::new(Moment::now().before(days_ago * DAY), Language::English, text)
    }

    fn texts(history: &DictationHistory) -> Vec<String> {
        history.all().unwrap().into_iter().map(|dictation| dictation.text).collect()
    }

    #[test]
    fn keeps_dictations_newest_first_and_forgets_old_ones() {
        let folder = TemporaryFolder::new();
        let history = DictationHistory::new(&*folder);
        assert!(texts(&history).is_empty());
        for (text, days_ago) in [("old", 8.0), ("first", 1.0), ("second", 0.0)] {
            history.add(dictation(text, days_ago), HistoryLength::Month).unwrap();
        }
        assert_eq!(texts(&history), ["second", "first", "old"]);
        assert_eq!(history.count_old(HistoryLength::Week).unwrap(), 1);
        history.delete_old(HistoryLength::Week).unwrap();
        assert_eq!(texts(&history), ["second", "first"]);
        history.delete_old(HistoryLength::Nothing).unwrap();
        assert!(texts(&history).is_empty());
    }

    #[test]
    fn changes_and_deletes() {
        let folder = TemporaryFolder::new();
        let history = DictationHistory::new(&*folder);
        let (wrong, unwanted) = (dictation("midweed", 0.0), dictation("unwanted", 0.0));
        for item in [&wrong, &unwanted, &dictation("other", 0.0)] {
            history.add(item.clone(), HistoryLength::Month).unwrap();
        }
        history.replace(&wrong.id, "midweek").unwrap();
        history.delete(&unwanted.id).unwrap();
        assert_eq!(texts(&history), ["other", "midweek"]);
        history.delete_all().unwrap();
        assert!(texts(&history).is_empty());
    }

    #[test]
    fn loses_nothing_when_dictations_end_together() {
        let folder = TemporaryFolder::new();
        let history = DictationHistory::new(&*folder);
        thread::scope(|scope| {
            for number in 0..20 {
                let history = &history;
                scope.spawn(move || history.add(dictation(&number.to_string(), 0.0), HistoryLength::Month).unwrap());
            }
        });
        assert_eq!(texts(&history).len(), 20);
    }

    #[test]
    fn starts_again_after_a_damaged_file_and_keeps_it() {
        let folder = TemporaryFolder::new();
        let history = DictationHistory::new(&*folder);
        fs::write(folder.join("dictations.json"), "not a list").unwrap();
        assert!(texts(&history).is_empty());
        history.add(dictation("new", 0.0), HistoryLength::Month).unwrap();
        assert_eq!(texts(&history), ["new"]);
        assert_eq!(fs::read_to_string(history.file_set_aside().unwrap()).unwrap(), "not a list");
    }

    /// Written by Tom 0.6.0, the last version in Swift.
    #[test]
    fn reads_the_files_of_older_versions() {
        let folder = TemporaryFolder::new();
        let old = r#"[{"id":"7B0C1E0A-6A0B-4F5A-9D53-0B6B9B1D2C3E","text":"Ask Karthik about 1\/2.","language":"ta","date":788918400.25}]"#;
        fs::write(folder.join("dictations.json"), old).unwrap();
        let read = DictationHistory::new(&*folder).all().unwrap();
        assert_eq!((read[0].text.as_str(), read[0].language), ("Ask Karthik about 1/2.", Language::Tanglish));
        assert_eq!(read[0].date.unix(), 1_767_225_600.25);
    }

    #[cfg(unix)]
    #[test]
    fn only_this_user_can_open_the_folder() {
        use std::os::unix::fs::PermissionsExt;
        let folder = TemporaryFolder::new();
        let own = folder.join("Tom");
        DictationHistory::new(&own).add(dictation("private", 0.0), HistoryLength::Month).unwrap();
        assert_eq!(fs::metadata(own).unwrap().permissions().mode() & 0o777, 0o700);
    }
}
