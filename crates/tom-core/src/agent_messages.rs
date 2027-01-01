use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::failure::Failure;
use crate::id::Id;
use crate::moment::Moment;
use crate::storage;

/// Every message starts with it, so that the list stays right when the voice, the computer or the agent stops in the middle.
const NOT_YET: &str = "Tom hasn’t said this to the end.";
/// Older ones are forgotten, so that the file stays small.
pub const MOST_MESSAGES: usize = 200;

/// Something that an agent told the user.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentMessage {
    pub id: Id,
    pub date: Moment,
    /// The program that the agent runs in, such as Claude Code, as it names itself.
    pub agent: String,
    /// What the agent calls its model.
    pub model: Option<String>,
    pub text: String,
    /// Why the user may have missed it, in words for them. Nothing means that Tom said it to the end.
    #[serde(default)]
    pub silence: Option<String>,
}

impl AgentMessage {
    pub fn new(agent: impl Into<String>, model: Option<String>, text: impl Into<String>) -> Self {
        let silence = Some(NOT_YET.to_owned());
        Self { id: Id::new(), date: Moment::now(), agent: agent.into(), model, text: text.into(), silence }
    }
}

/// The newest messages, each on a line of its own, so that a damaged one doesn't take the others with it.
#[derive(Clone)]
pub struct AgentMessages {
    folder: PathBuf,
}

impl AgentMessages {
    pub fn standard() -> Self {
        Self::new(storage::folder())
    }

    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }

    pub fn file(&self) -> PathBuf {
        self.folder.join("agent-messages.jsonl")
    }

    /// Newest first.
    pub fn all(&self) -> Result<Vec<AgentMessage>, Failure> {
        let mut messages = storage::locked(&self.folder, || self.read())?;
        messages.reverse();
        Ok(messages)
    }

    pub fn with_id(&self, id: &Id) -> Result<Option<AgentMessage>, Failure> {
        Ok(self.all()?.into_iter().find(|message| message.id == *id))
    }

    pub fn add(&self, message: AgentMessage) -> Result<(), Failure> {
        self.change(|messages| messages.push(message))
    }

    /// Remembers that Tom said a message to the end, or why not.
    pub fn finish(&self, id: &Id, silence: Option<&str>) -> Result<(), Failure> {
        self.change(|messages| {
            if let Some(message) = messages.iter_mut().find(|message| message.id == *id) {
                message.silence = silence.map(str::to_owned);
            }
        })
    }

    pub fn delete_all(&self) -> Result<(), Failure> {
        storage::locked(&self.folder, || if self.file().exists() { Ok(fs::remove_file(self.file())?) } else { Ok(()) })
    }

    fn change(&self, edit: impl FnOnce(&mut Vec<AgentMessage>)) -> Result<(), Failure> {
        storage::locked(&self.folder, || {
            let mut messages = self.read()?;
            edit(&mut messages);
            let mut content = String::new();
            for message in &messages[messages.len().saturating_sub(MOST_MESSAGES)..] {
                content += &serde_json::to_string(message)?;
                content.push('\n');
            }
            storage::write(&self.file(), content.as_bytes())
        })
    }

    fn read(&self) -> Result<Vec<AgentMessage>, Failure> {
        if !self.file().exists() {
            return Ok(Vec::new());
        }
        let content = fs::read(self.file())?;
        Ok(content.split(|&byte| byte == b'\n').filter_map(|line| serde_json::from_slice(line).ok()).collect())
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;
    use crate::testing::TemporaryFolder;

    fn texts(messages: &AgentMessages) -> Vec<String> {
        messages.all().unwrap().into_iter().map(|message| message.text).collect()
    }

    #[test]
    fn remembers_who_said_what() {
        let folder = TemporaryFolder::new();
        let messages = AgentMessages::new(&*folder);
        assert!(texts(&messages).is_empty());
        let first = AgentMessage::new("Claude Code", Some("Opus 5.6".into()), "The tests pass.");
        messages.add(first.clone()).unwrap();
        messages.add(AgentMessage::new("Codex", None, "I need your decision.")).unwrap();
        assert_eq!(texts(&messages), ["I need your decision.", "The tests pass."]);
        assert!(messages.all().unwrap().iter().all(|message| message.silence.as_deref() == Some(NOT_YET)));
        for silence in [None, Some("The microphone was in use.")] {
            messages.finish(&first.id, silence).unwrap();
            let expected = AgentMessage { silence: silence.map(str::to_owned), ..first.clone() };
            assert_eq!(messages.with_id(&first.id).unwrap(), Some(expected));
        }
        assert_eq!(messages.all().unwrap()[0].silence.as_deref(), Some(NOT_YET));
        messages.delete_all().unwrap();
        assert!(texts(&messages).is_empty());
    }

    #[test]
    fn forgets_only_the_oldest_when_agents_speak_together() {
        let folder = TemporaryFolder::new();
        let messages = AgentMessages::new(&*folder);
        messages.add(AgentMessage::new("Codex", None, "The oldest.")).unwrap();
        thread::scope(|scope| {
            for agent in 0..4 {
                let messages = &messages;
                scope.spawn(move || {
                    for number in 0..MOST_MESSAGES / 4 {
                        messages.add(AgentMessage::new("Codex", None, format!("{agent}-{number}"))).unwrap();
                    }
                });
            }
        });
        assert_eq!(texts(&messages).len(), MOST_MESSAGES);
        assert!(!texts(&messages).contains(&"The oldest.".to_owned()));
    }

    #[test]
    fn survives_a_damaged_line() {
        let folder = TemporaryFolder::new();
        let messages = AgentMessages::new(&*folder);
        messages.add(AgentMessage::new("Codex", None, "First.")).unwrap();
        let content = fs::read_to_string(messages.file()).unwrap();
        fs::write(messages.file(), format!("{{\"id\":\n{content}\0\0")).unwrap();
        messages.add(AgentMessage::new("Codex", None, "Second.")).unwrap();
        assert_eq!(texts(&messages), ["Second.", "First."]);
    }
}
