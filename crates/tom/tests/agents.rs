//! Connects to Tom as an agent does. The voice isn't there, so nobody hears anything.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use tom_core::agent_messages::{AgentMessage, AgentMessages};
use tom_core::agent_talk::AgentSettings;
use tom_core::id::Id;
use tom_core::settings::{Settings, SettingsStore};

/// A folder for Tom that disappears with the test.
struct Home(PathBuf);

impl Home {
    fn new(may_speak: bool) -> Self {
        let home = Self(std::env::temp_dir().join(format!("tom-agents-{}", Id::new())));
        let agents = AgentSettings { may_speak, ..AgentSettings::default() };
        SettingsStore::new(&home.0).save(&Settings { agents, ..Settings::default() }).unwrap();
        home
    }

    fn connect(&self) -> Child {
        let mut tom = Command::new(env!("CARGO_BIN_EXE_tom"));
        tom.arg("--mcp").env("TOM_HOME", &self.0).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap()
    }

    /// Waits until Tom knows how the newest message ended.
    fn finished_message(&self) -> AgentMessage {
        let start = Instant::now();
        loop {
            let newest = AgentMessages::new(&self.0).all().unwrap().into_iter().next();
            if let Some(message) =
                newest.filter(|message| message.silence.as_ref().is_none_or(|text| text.starts_with("You")))
            {
                return message;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "nobody finished the message");
            thread::sleep(Duration::from_millis(50));
        }
    }
}

impl AsRef<Path> for Home {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn ask(tom: &mut Child, request: &[u8]) -> String {
    let input = tom.stdin.as_mut().unwrap();
    input.write_all(request).and_then(|()| input.write_all(b"\n")).unwrap();
    let mut answer = String::new();
    BufReader::new(tom.stdout.as_mut().unwrap()).read_line(&mut answer).unwrap();
    answer
}

const SPEAK: &[u8] =
    br#"{"id":1,"method":"tools/call","params":{"name":"speak","arguments":{"text":"The tests pass.","model":"m"}}}"#;

#[test]
fn keeps_what_an_agent_said_after_it_has_gone() {
    let home = Home::new(true);
    let mut tom = home.connect();
    // One damaged letter must not end the connection.
    assert!(ask(&mut tom, b"{\"id\":0,\"method\":\"\xFF\"}").contains("-32601"));
    assert!(ask(&mut tom, SPEAK).contains("\"isError\":false"));
    drop(tom.stdin.take());
    assert!(tom.wait().unwrap().success(), "the connection ends with its agent");
    let message = home.finished_message();
    assert_eq!((message.text.as_str(), message.model.as_deref()), ("The tests pass.", Some("m")));
    assert!(message.silence.is_some(), "without a voice, nobody heard it");
}

#[test]
fn leaves_no_trace_while_it_is_off() {
    let home = Home::new(false);
    let mut tom = home.connect();
    assert!(ask(&mut tom, br#"{"id":1,"method":"tools/list"}"#).contains("\"tools\":[]"));
    assert!(ask(&mut tom, SPEAK).contains("\"isError\":true"));
    drop(tom.stdin.take());
    tom.wait().unwrap();
    let files: Vec<_> = fs::read_dir(&home).unwrap().map(|file| file.unwrap().file_name()).collect();
    let usual = ["settings.json", ".lock", "agents.lock"];
    assert!(files.iter().all(|file| usual.iter().any(|usual| file == usual)), "{files:?}");
}
