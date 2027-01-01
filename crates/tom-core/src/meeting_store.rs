use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::failure::Failure;
use crate::id::Id;
use crate::meeting::{Meeting, MeetingEdit, MeetingLine};
use crate::storage;

const DETAILS: &str = "meeting.json";
const LINES: &str = "lines.jsonl";
const EDITS: &str = "edits.json";
const RECORDING: &str = "recording";
const WRITING: &str = "writing";

/// The meetings Tom keeps. Each has a folder with its details and its lines.
#[derive(Clone)]
pub struct MeetingStore {
    folder: PathBuf,
}

#[derive(Default)]
pub struct FoundMeetings {
    /// Newest first.
    pub meetings: Vec<Meeting>,
    /// Folders that Tom can't read.
    pub unreadable: Vec<PathBuf>,
}

/// What is still happening to a meeting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Recording,
    /// The recording has ended, but not all of it is written yet.
    Writing,
    /// Tom was ended while it was writing, so the rest is missing.
    CutOff,
}

/// Tells other processes what is happening to a meeting, for as long as this is kept. A crash takes it away too.
pub struct ProgressMark {
    /// Closing a file gives it up.
    recording: Option<File>,
    _writing: File,
}

impl MeetingStore {
    pub fn standard() -> Self {
        Self::new(storage::folder().join("Meetings"))
    }

    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }

    pub fn all(&self) -> Result<FoundMeetings, Failure> {
        let mut found = FoundMeetings::default();
        if !self.folder.exists() {
            return Ok(found);
        }
        for item in fs::read_dir(&self.folder)? {
            let item = item?;
            if item.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let details = fs::read(item.path().join(DETAILS)).ok();
            match details.and_then(|details| serde_json::from_slice(&details).ok()) {
                Some(meeting) => found.meetings.push(meeting),
                None => found.unreadable.push(item.path()),
            }
        }
        found.meetings.sort_by(|first, second| second.start.unix().total_cmp(&first.start.unix()));
        Ok(found)
    }

    /// Adds the meeting, or saves its new title.
    pub fn save(&self, meeting: &Meeting) -> Result<(), Failure> {
        let folder = self.folder_of(&meeting.id);
        storage::locked(&folder, || storage::write(&folder.join(DETAILS), &serde_json::to_vec(meeting)?))
    }

    pub fn delete(&self, id: &Id) -> Result<(), Failure> {
        Ok(fs::remove_dir_all(self.folder_of(id))?)
    }

    /// Lines are written one by one, so that a crash loses nothing that was already recognised.
    pub fn add(&self, lines: &[MeetingLine], id: &Id) -> Result<(), Failure> {
        let mut file = File::options().append(true).create(true).open(self.folder_of(id).join(LINES))?;
        for line in lines {
            let mut json = serde_json::to_vec(line)?;
            json.push(b'\n');
            file.write_all(&json)?;
        }
        Ok(())
    }

    pub fn lines(&self, id: &Id) -> Result<Vec<MeetingLine>, Failure> {
        let file = self.folder_of(id).join(LINES);
        if !file.exists() {
            return Ok(Vec::new());
        }
        // The last line may still be on its way.
        Ok(fs::read(file)?.split(|&byte| byte == b'\n').filter_map(|line| serde_json::from_slice(line).ok()).collect())
    }

    pub fn edits(&self, id: &Id) -> Result<Vec<MeetingEdit>, Failure> {
        let file = self.folder_of(id).join(EDITS);
        if !file.exists() {
            return Ok(Vec::new());
        }
        Ok(serde_json::from_slice(&fs::read(file)?)?)
    }

    /// Keeps the edit beside the lines, which the recording may still be adding to.
    pub fn add_edit(&self, edit: MeetingEdit, id: &Id) -> Result<(), Failure> {
        let folder = self.folder_of(id);
        storage::locked(&folder, || {
            let mut edits = self.edits(id)?;
            edits.retain(|other| !edit.covers(other.speaker, other.start));
            edits.push(edit);
            storage::write(&folder.join(EDITS), &serde_json::to_vec(&edits)?)
        })
    }

    pub fn mark_as_recording(&self, id: &Id) -> Result<ProgressMark, Failure> {
        // Both are there from the start. The second one goes only when everything is written, so it also stays behind when the
        // recording is cut off. The first one is in all old meetings.
        let [recording, writing] = [RECORDING, WRITING].map(|name| lock(&self.folder_of(id).join(name)));
        Ok(ProgressMark { recording: Some(recording?), _writing: writing? })
    }

    /// Nothing is happening any more when a meeting is written to the end.
    pub fn progress(&self, id: &Id) -> Option<Progress> {
        match [RECORDING, WRITING].map(|name| is_kept(&self.folder_of(id).join(name))) {
            [Some(true), _] => Some(Progress::Recording),
            [_, Some(true)] => Some(Progress::Writing),
            [_, Some(false)] => Some(Progress::CutOff),
            [_, None] => None,
        }
    }

    pub fn mark_as_written(&self, id: &Id) -> Result<(), Failure> {
        Ok(fs::remove_file(self.folder_of(id).join(WRITING))?)
    }

    fn folder_of(&self, id: &Id) -> PathBuf {
        self.folder.join(id.to_string())
    }
}

impl ProgressMark {
    pub fn change_to_writing(&mut self) {
        self.recording = None;
    }
}

/// Whether a process still keeps the mark, and nothing without one. To look must not make one.
fn is_kept(mark: &Path) -> Option<bool> {
    let lock = File::options().read(true).write(true).open(mark).ok()?;
    Some(lock.try_lock().is_err())
}

fn lock(file: &Path) -> Result<File, Failure> {
    let lock = storage::open_lock(file)?;
    lock.lock()?;
    Ok(lock)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Language;
    use crate::meeting::Speaker;
    use crate::meeting_text::paragraphs;
    use crate::moment::Moment;
    use crate::testing::TemporaryFolder;
    use crate::vocabulary::Vocabulary;

    fn meeting(title: &str) -> Meeting {
        Meeting::new(title, Moment::now(), Language::English)
    }

    fn line(speaker: Speaker, start: f64, text: &str) -> MeetingLine {
        MeetingLine { speaker, start, end: start + 1.0, text: text.to_owned() }
    }

    #[test]
    fn keeps_meetings_with_their_lines() {
        let folder = TemporaryFolder::new();
        let store = MeetingStore::new(&*folder);
        let mut call = meeting("Zoom call");
        store.save(&call).unwrap();
        let lines = [line(Speaker::Others, 0.0, "Shall we start?"), line(Speaker::You, 3.0, "Yes.")];
        for line in &lines {
            store.add(std::slice::from_ref(line), &call.id).unwrap();
        }
        assert_eq!(store.lines(&call.id).unwrap(), lines);
        "Weekly call".clone_into(&mut call.title);
        store.save(&call).unwrap();
        assert_eq!(store.all().unwrap().meetings, [call.clone()]);
        assert_eq!(store.lines(&call.id).unwrap(), lines);
        store.delete(&call.id).unwrap();
        assert!(store.all().unwrap().meetings.is_empty());
    }

    #[test]
    fn keeps_only_the_newest_edit_of_a_paragraph() {
        let folder = TemporaryFolder::new();
        let store = MeetingStore::new(&*folder);
        let call = meeting("Call");
        store.save(&call).unwrap();
        store.add(&[line(Speaker::You, 1.0, "midweed")], &call.id).unwrap();
        for text in ["mid week", "midweek"] {
            let (lines, edits) = (store.lines(&call.id).unwrap(), store.edits(&call.id).unwrap());
            let paragraphs = paragraphs(&lines, &edits, Language::English, &Vocabulary::default());
            store.add_edit(MeetingEdit::new(&paragraphs[0], text), &call.id).unwrap();
        }
        assert_eq!(
            store.edits(&call.id).unwrap().iter().map(|edit| edit.text.as_str()).collect::<Vec<_>>(),
            ["midweek"]
        );
    }

    #[test]
    fn one_damaged_meeting_does_not_hide_the_others() {
        let folder = TemporaryFolder::new();
        let store = MeetingStore::new(&*folder);
        let (good, damaged) = (meeting("Good"), meeting("Damaged"));
        store.save(&good).unwrap();
        store.save(&damaged).unwrap();
        fs::write(folder.join(damaged.id.to_string()).join(DETAILS), "{").unwrap();
        let found = store.all().unwrap();
        assert_eq!(found.meetings, [good]);
        assert_eq!(found.unreadable, [folder.join(damaged.id.to_string())]);
    }

    #[test]
    fn knows_what_is_happening_to_a_meeting() {
        let folder = TemporaryFolder::new();
        let store = MeetingStore::new(&*folder);
        let (now, earlier) = (meeting("Now"), meeting("Earlier"));
        store.save(&now).unwrap();
        store.save(&earlier).unwrap();
        let mut mark = store.mark_as_recording(&now.id).unwrap();
        assert_eq!((store.progress(&now.id), store.progress(&earlier.id)), (Some(Progress::Recording), None));
        mark.change_to_writing();
        assert_eq!(store.progress(&now.id), Some(Progress::Writing));
        drop(mark);
        assert_eq!(store.progress(&now.id), Some(Progress::CutOff));
        store.mark_as_written(&now.id).unwrap();
        assert_eq!(store.progress(&now.id), None);
        // Looking must not bring the mark back.
        assert!(!folder.join(now.id.to_string()).join(WRITING).exists());
    }

    #[test]
    fn says_that_a_recording_was_cut_off() {
        let folder = TemporaryFolder::new();
        let store = MeetingStore::new(&*folder);
        let call = meeting("Call");
        store.save(&call).unwrap();
        let mark = store.mark_as_recording(&call.id).unwrap();
        assert_eq!(store.progress(&call.id), Some(Progress::Recording));
        drop(mark);
        assert_eq!(store.progress(&call.id), Some(Progress::CutOff));
    }
}
