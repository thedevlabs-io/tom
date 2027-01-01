use serde::{Deserialize, Serialize};

use crate::id::Id;
use crate::language::Language;
use crate::meeting_text::MeetingParagraph;
use crate::moment::Moment;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meeting {
    pub id: Id,
    pub title: String,
    pub start: Moment,
    pub language: Language,
}

impl Meeting {
    pub fn new(title: impl Into<String>, start: Moment, language: Language) -> Self {
        Self { id: Id::new(), title: title.into(), start, language }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Speaker {
    /// Whoever speaks into this computer's microphone.
    You,
    /// Everyone the computer plays.
    Others,
}

impl Speaker {
    pub const ALL: [Self; 2] = [Self::You, Self::Others];

    pub fn name(self) -> &'static str {
        match self {
            Self::You => "You",
            Self::Others => "Others",
        }
    }
}

/// What the user wrote in place of all sentences that one side started between `start` and `last_start`. The sentences
/// themselves stay as they are.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingEdit {
    pub speaker: Speaker,
    pub start: f64,
    pub last_start: f64,
    pub end: f64,
    pub text: String,
}

impl MeetingEdit {
    pub fn new(paragraph: &MeetingParagraph, text: impl Into<String>) -> Self {
        let MeetingParagraph { speaker, start, last_start, end, .. } = *paragraph;
        Self { speaker, start, last_start, end, text: text.into() }
    }

    pub(crate) fn covers(&self, speaker: Speaker, start: f64) -> bool {
        speaker == self.speaker && (self.start..=self.last_start).contains(&start)
    }
}

/// A sentence, with times in seconds since the meeting started. The text is as the model wrote it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeetingLine {
    pub speaker: Speaker,
    pub start: f64,
    pub end: f64,
    pub text: String,
}
