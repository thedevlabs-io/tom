//! What Tom's processes tell each other, one line for each message.

/// What a dictation or a meeting tells the menu bar app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HelperEvent {
    Listening,
    /// The recording has ended, but not all of it is written yet. Comes again and again while the model works, so that a slow
    /// one isn't taken for one that hangs.
    Writing,
    AskingForMicrophone,
    /// The user has just allowed it, but the key that started the dictation was let go long ago.
    MicrophoneAllowed,
    MicrophoneOff,
    Problem(String),

    /// Tom put the text where the cursor is.
    Pasted(String),
    /// The text is only on the clipboard, because Tom may not paste.
    Copied(String),
    /// The user copied something else before Tom could paste, so the text is only in the menu and the history.
    Kept(String),
    NothingHeard,

    MeetingChanged,
    OthersNotHeard,
    /// Something is wrong, but the meeting is still being recorded.
    Warning(String),
    /// Why Tom stopped the recording by itself. The text may still take a while.
    CallEnded,
    MeetingWentQuiet,
    /// The model has done nothing for so long that it won't come back.
    ModelStandsStill,
    MeetingSaved,
}

/// What the menu bar app tells a dictation or a meeting. It stops when the menu bar app closes the connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HelperRequest {
    /// The user changed how a recording looks.
    LookChanged,
}

/// What the window asks the menu bar app to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowRequest {
    StartMeeting,
    StopMeeting,
    /// Shortcuts, or the languages that they are for, have changed.
    UseNewShortcuts,
    /// The user is picking a shortcut, so the current ones must not react.
    PauseShortcuts,
    AskToPaste,
    LookChanged,
    LookForUpdate,
    InstallUpdate,
}

/// What the menu bar app tells the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowUpdate {
    DictationsChanged,
    MeetingsChanged,
    ComeToFront,
    /// The user wants to use a language without a model.
    ShowModels,
    /// The desktop has other keys for Tom now.
    KeysChosen,
    /// The user wants to know whether there is an update.
    ShowUpdates,
    /// Something the user should read.
    Notice(String),
    /// A line of `UpdateStatus`.
    UpdateStatus(String),
}

/// A message that fits on one line.
pub trait Message: Sized {
    fn line(&self) -> String;
    fn from_line(line: &str) -> Option<Self>;
}

/// Writes both directions from one list, so that they can't drift apart.
macro_rules! messages {
    ($type:ident { $($name:ident = $line:literal),* $(,)? } with text { $($with_text:ident = $prefix:literal),* $(,)? }) => {
        impl Message for $type {
            fn line(&self) -> String {
                match self {
                    $(Self::$name => $line.to_owned(),)*
                    $(Self::$with_text(text) => format!(concat!($prefix, ": {}"), text.replace(['\n', '\r'], " ")),)*
                }
            }

            fn from_line(line: &str) -> Option<Self> {
                $(if line == $line { return Some(Self::$name); })*
                $(if let Some(text) = line.strip_prefix(concat!($prefix, ": ")) { return Some(Self::$with_text(text.to_owned())); })*
                None
            }
        }
    };
}

messages!(HelperEvent {
    Listening = "listening",
    Writing = "writing",
    AskingForMicrophone = "asking for microphone",
    MicrophoneAllowed = "microphone allowed",
    MicrophoneOff = "microphone off",
    NothingHeard = "nothing heard",
    MeetingChanged = "meeting changed",
    OthersNotHeard = "others not heard",
    MeetingSaved = "meeting saved",
    CallEnded = "call ended",
    MeetingWentQuiet = "meeting went quiet",
    ModelStandsStill = "model stands still",
} with text {
    Problem = "problem",
    Warning = "warning",
    Pasted = "pasted",
    Copied = "copied",
    Kept = "kept",
});

messages!(HelperRequest { LookChanged = "look changed" } with text {});

messages!(WindowRequest {
    StartMeeting = "start meeting",
    StopMeeting = "stop meeting",
    UseNewShortcuts = "use new shortcuts",
    PauseShortcuts = "pause shortcuts",
    AskToPaste = "ask to paste",
    LookChanged = "look changed",
    LookForUpdate = "look for update",
    InstallUpdate = "install update",
} with text {});

messages!(WindowUpdate {
    DictationsChanged = "dictations changed",
    KeysChosen = "keys chosen",
    MeetingsChanged = "meetings changed",
    ComeToFront = "come to front",
    ShowModels = "show models",
    ShowUpdates = "show updates",
} with text {
    Notice = "notice",
    UpdateStatus = "update",
});

impl HelperEvent {
    /// Whether the dictation or meeting is over.
    pub fn is_final(&self) -> bool {
        !matches!(
            self,
            Self::Listening
                | Self::Writing
                | Self::AskingForMicrophone
                | Self::MeetingChanged
                | Self::OthersNotHeard
                | Self::Warning(_)
                | Self::CallEnded
                | Self::MeetingWentQuiet
                | Self::ModelStandsStill
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_the_trip_between_processes() {
        let text = || "No microphone is connected. ".to_owned();
        for event in [
            HelperEvent::Listening,
            HelperEvent::Writing,
            HelperEvent::AskingForMicrophone,
            HelperEvent::MicrophoneAllowed,
            HelperEvent::MicrophoneOff,
            HelperEvent::NothingHeard,
            HelperEvent::MeetingChanged,
            HelperEvent::OthersNotHeard,
            HelperEvent::MeetingSaved,
            HelperEvent::CallEnded,
            HelperEvent::MeetingWentQuiet,
            HelperEvent::ModelStandsStill,
            HelperEvent::Problem(text()),
            HelperEvent::Warning(text()),
            HelperEvent::Pasted(text()),
            HelperEvent::Copied(text()),
            HelperEvent::Kept(text()),
        ] {
            assert_eq!(HelperEvent::from_line(&event.line()), Some(event));
        }
        for update in [WindowUpdate::DictationsChanged, WindowUpdate::ShowModels, WindowUpdate::Notice(text())] {
            assert_eq!(WindowUpdate::from_line(&update.line()), Some(update));
        }
    }

    #[test]
    fn keeps_a_message_on_one_line_and_ignores_other_output() {
        assert_eq!(HelperEvent::Problem("one\ntwo".into()).line(), "problem: one two");
        assert_eq!(HelperEvent::from_line("some warning from a library"), None);
    }
}
