use std::fs;
use std::path::PathBuf;

use tom_core::helper_event::WindowRequest;
use tom_core::id::Id;
use tom_core::meeting::{Meeting, MeetingEdit};
use tom_core::meeting_store::{MeetingStore, Progress};
use tom_core::meeting_text::{MeetingParagraph, paragraphs, plain_text};
use tom_core::vocabulary::VocabularyStore;
use tom_core::{Failure, Language};
use tom_system::local_time::{Day, time};
use tom_system::{clipboard, desktop};

use crate::text_edit::TextEdit;
use crate::updates::tell_waiting_app;

/// The meetings that Tom keeps, and the one that is open.
pub struct Meetings {
    /// Newest first.
    pub all: Vec<Meeting>,
    pub recording: Option<Id>,
    /// The ones that aren't recorded any more, but that a slow model is still writing.
    pub writing: Vec<Id>,
    pub open: Option<OpenMeeting>,
    pub problem: Option<String>,
    /// Folders with a meeting that Tom can't open.
    pub unreadable: Vec<PathBuf>,
    pub is_confirming_delete: bool,
    /// What the user is correcting. The paragraphs stay as they are until that is done.
    pub edit: TextEdit,
    pub edited: Option<MeetingParagraph>,
    store: MeetingStore,
    vocabulary: VocabularyStore,
}

pub struct OpenMeeting {
    pub meeting: Meeting,
    /// What the field for the title holds.
    pub title: String,
    pub paragraphs: Vec<MeetingParagraph>,
}

impl Meetings {
    pub fn new(store: MeetingStore, vocabulary: VocabularyStore) -> Self {
        let mut meetings = Self {
            all: Vec::new(),
            recording: None,
            writing: Vec::new(),
            open: None,
            problem: None,
            unreadable: Vec::new(),
            is_confirming_delete: false,
            edit: TextEdit::default(),
            edited: None,
            store,
            vocabulary,
        };
        meetings.load();
        meetings
    }

    /// What is still happening to a meeting.
    pub fn progress(&self, id: &Id) -> Option<Progress> {
        if self.recording.as_ref() == Some(id) {
            Some(Progress::Recording)
        } else {
            self.writing.contains(id).then_some(Progress::Writing)
        }
    }

    pub fn load(&mut self) {
        let result = self.store.all();
        if let Some(found) = self.note(result) {
            (self.recording, self.writing) = (None, Vec::new());
            for meeting in &found.meetings {
                match self.store.progress(&meeting.id) {
                    Some(Progress::Recording) => self.recording = Some(meeting.id.clone()),
                    Some(Progress::Writing) => self.writing.push(meeting.id.clone()),
                    None => {}
                }
            }
            (self.all, self.unreadable) = (found.meetings, found.unreadable);
        }
        let is_deleted =
            self.open.as_ref().is_some_and(|open| self.all.iter().all(|meeting| meeting.id != open.meeting.id));
        if is_deleted {
            self.close_deleted();
        }
        self.load_paragraphs();
    }

    pub fn start_or_stop(&self) {
        let is_recording = self.recording.is_some();
        tell_waiting_app(if is_recording { &WindowRequest::StopMeeting } else { &WindowRequest::StartMeeting });
    }

    // MARK: - One meeting

    pub fn open(&mut self, meeting: Meeting) {
        self.close();
        self.open = Some(OpenMeeting { title: meeting.title.clone(), meeting, paragraphs: Vec::new() });
        self.load_paragraphs();
    }

    /// Goes back to the list, unless a correction can't be saved.
    pub fn close(&mut self) {
        if self.leave_edit() {
            (self.open, self.edited) = (None, None);
        }
    }

    pub fn rename(&mut self) {
        let Some(open) = &mut self.open else { return };
        if open.title.trim().is_empty() || open.title == open.meeting.title {
            return;
        }
        open.meeting.title.clone_from(&open.title);
        let result = self.store.save(&open.meeting).and_then(|()| self.store.all());
        if let Some(found) = self.note(result) {
            self.all = found.meetings;
        }
    }

    pub fn correct(&mut self, paragraph: &MeetingParagraph) {
        let is_open = self.edited.as_ref().is_some_and(|edited| edited.is_same_place(paragraph));
        if is_open && self.edit.draft.is_some() || !self.leave_edit() {
            return;
        }
        // Closing the other text may have brought new sentences.
        let newest =
            self.open.as_ref().and_then(|open| open.paragraphs.iter().find(|other| other.is_same_place(paragraph)));
        if let Some(paragraph) = newest.cloned() {
            self.edit.begin(&paragraph.text);
            self.edited = Some(paragraph);
        }
    }

    pub fn finish_edit(&mut self) {
        let mut edit = std::mem::take(&mut self.edit);
        edit.finish(|text| self.save(text));
        self.edit = edit;
        self.load_paragraphs();
    }

    /// Returns whether nothing is open any more.
    pub fn leave_edit(&mut self) -> bool {
        let mut edit = std::mem::take(&mut self.edit);
        let is_closed = edit.leave(|text| self.save(text));
        self.edit = edit;
        self.load_paragraphs();
        is_closed
    }

    pub fn cancel_edit(&mut self) {
        self.edit.cancel();
        self.load_paragraphs();
    }

    fn save(&mut self, text: &str) -> bool {
        let (Some(open), Some(paragraph)) = (&self.open, &self.edited) else { return false };
        let result = self.store.add_edit(MeetingEdit::new(paragraph, text), &open.meeting.id);
        self.note(result).is_some()
    }

    pub fn delete_open(&mut self) {
        let Some(open) = &self.open else { return };
        let result = self.store.delete(&open.meeting.id);
        if self.note(result).is_some() {
            self.close_deleted();
            self.load();
        }
    }

    /// There is nothing left to save a correction to.
    fn close_deleted(&mut self) {
        self.edit.cancel();
        (self.open, self.edited) = (None, None);
    }

    pub fn copy_open(&mut self) {
        if let Some(text) = self.open_text() {
            self.problem = clipboard::copy(&text).err().map(|failure| failure.0);
        }
    }

    /// Returns the file.
    pub fn save_open_as_file(&mut self) -> Option<PathBuf> {
        let text = self.open_text()?;
        let title = self.open.as_ref().map(|open| file_name(&open.meeting.title))?;
        let file = desktop::ask_where_to_save(&title)?;
        self.problem = fs::write(&file, text).err().map(|error| error.to_string());
        self.problem.is_none().then_some(file)
    }

    /// Everything that was said until now. The page stands still while the user corrects something.
    fn open_text(&mut self) -> Option<String> {
        if !self.leave_edit() {
            return None;
        }
        let OpenMeeting { meeting, paragraphs, .. } = self.open.as_ref()?;
        Some(plain_text(meeting, &date_and_time(meeting), paragraphs))
    }

    fn load_paragraphs(&mut self) {
        if self.edit.draft.is_some() {
            return;
        }
        let Some(open) = &self.open else { return };
        let (id, language) = (&open.meeting.id, open.meeting.language);
        let vocabulary = self.vocabulary.load().unwrap_or_default();
        // Damaged corrections must not hide the meeting.
        let edits = self.store.edits(id);
        let known_edits = edits.as_ref().map_or_default(Vec::as_slice);
        let result = self.store.lines(id).map(|lines| paragraphs(&lines, known_edits, language, &vocabulary));
        if let (Ok(paragraphs), Some(open)) = (&result, &mut self.open) {
            open.paragraphs.clone_from(paragraphs);
        }
        if let Some(failure) = result.err().or(edits.err()) {
            self.problem = Some(failure.0);
        }
    }

    fn note<T>(&mut self, result: Result<T, Failure>) -> Option<T> {
        self.problem = result.as_ref().err().map(ToString::to_string);
        result.ok()
    }
}

pub fn date_and_time(meeting: &Meeting) -> String {
    format!("{} at {}", Day::of(meeting.start).date(), time(meeting.start))
}

/// Without the signs that a system doesn't allow in a name.
fn file_name(title: &str) -> String {
    let name: String =
        title.trim().chars().map(|letter| if "/\\:*?\"<>|".contains(letter) { '-' } else { letter }).collect();
    format!("{name}.txt")
}

pub fn language_choices() -> [(Language, &'static str); 2] {
    Language::ALL.map(|language| (language, language.name()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TemporaryFolder;
    use tom_core::meeting::{MeetingLine, Speaker};
    use tom_core::moment::Moment;

    fn line(speaker: Speaker, start: f64, text: &str) -> MeetingLine {
        MeetingLine { speaker, start, end: start + 2.0, text: text.into() }
    }

    fn meetings(folder: &TemporaryFolder) -> (Meetings, MeetingStore, Meeting) {
        let store = MeetingStore::new(folder.path().join("Meetings"));
        let meeting = Meeting::new("Zoom call", Moment::now(), Language::English);
        store.save(&meeting).unwrap();
        let lines = [line(Speaker::Others, 0.0, "Shall we start?"), line(Speaker::You, 3.0, "Ask car thick.")];
        store.add(&lines, &meeting.id).unwrap();
        (Meetings::new(store.clone(), VocabularyStore::new(folder.path())), store, meeting)
    }

    fn texts(meetings: &Meetings) -> Vec<&str> {
        let paragraphs = meetings.open.as_ref().map(|open| &open.paragraphs);
        paragraphs.into_iter().flatten().map(|paragraph| paragraph.text.as_str()).collect()
    }

    #[test]
    fn corrects_what_was_said_while_the_meeting_goes_on() {
        let folder = TemporaryFolder::new();
        let (mut meetings, store, meeting) = meetings(&folder);
        meetings.open(meeting.clone());
        let paragraph = meetings.open.as_ref().unwrap().paragraphs[1].clone();
        meetings.correct(&paragraph);
        store.add(&[line(Speaker::Others, 9.0, "Good idea.")], &meeting.id).unwrap();
        meetings.load();
        assert_eq!(texts(&meetings), ["Shall we start?", "Ask car thick."]);
        meetings.edit.draft = Some("Ask Karthik.".into());
        meetings.finish_edit();
        assert_eq!(texts(&meetings), ["Shall we start?", "Ask Karthik.", "Good idea."]);
        assert_eq!(meetings.edit.offers.len(), 1);
        assert!(meetings.open_text().unwrap().contains("[0:03] You: Ask Karthik."));
    }

    #[test]
    fn renames_and_deletes() {
        let folder = TemporaryFolder::new();
        let (mut meetings, store, meeting) = meetings(&folder);
        meetings.open(meeting);
        for (title, expected) in [("", "Zoom call"), ("Planning", "Planning")] {
            title.clone_into(&mut meetings.open.as_mut().unwrap().title);
            meetings.rename();
            assert_eq!(meetings.all[0].title, expected);
        }
        meetings.delete_open();
        assert!(meetings.open.is_none() && meetings.all.is_empty() && store.all().unwrap().meetings.is_empty());
    }

    #[test]
    fn closes_a_meeting_that_is_gone() {
        let folder = TemporaryFolder::new();
        let (mut meetings, store, meeting) = meetings(&folder);
        meetings.open(meeting.clone());
        let paragraph = meetings.open.as_ref().unwrap().paragraphs[0].clone();
        meetings.correct(&paragraph);
        store.delete(&meeting.id).unwrap();
        meetings.load();
        assert!(meetings.open.is_none() && meetings.edit.draft.is_none());
    }

    #[test]
    fn makes_a_name_for_a_file() {
        assert_eq!(file_name("Q1/Q2: plan?"), "Q1-Q2- plan-.txt");
    }
}
