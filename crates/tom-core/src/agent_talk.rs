//! How coding agents, such as Claude Code, talk to the user. They should sound like an assistant who looks in for a moment, and
//! not like somebody who reads out a screen.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::failure::Failure;
use crate::text::{is_word_part, tidy, with_capital};

/// What only code and Markdown have. Some code gets through, because refusing an ordinary sentence is worse.
const CODE: [&str; 14] = ["`", "{", "|", "\\", "**", "&&", "::", "()", "==", "=>", "](", "</", "www.", "\": \""];
/// A link without its beginning is known by these.
const ENDINGS_OF_SITES: [&str; 7] = ["ai", "app", "com", "dev", "io", "net", "org"];

/// An experiment, so nothing of it happens until the user turns it on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AgentSettings {
    pub may_speak: bool,
    pub may_transcribe: bool,
    /// What the agents call the user. They use no name if it is empty.
    pub user_name: String,
    pub length: MessageLength,
    /// Anything else that the user wants, in their own words.
    pub wishes: String,
    /// Newest first.
    pub pronunciations: Vec<Pronunciation>,
}

/// A word that the voice gets wrong, and another way to write it that sounds right.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pronunciation {
    pub word: String,
    pub sound: String,
}

/// How much an agent may say at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MessageLength {
    #[default]
    OneSentence,
    FewSentences,
}

impl MessageLength {
    pub const ALL: [Self; 2] = [Self::OneSentence, Self::FewSentences];

    pub fn name(self) -> &'static str {
        match self {
            Self::OneSentence => "One sentence",
            Self::FewSentences => "A few",
        }
    }

    fn rule(self) -> &'static str {
        match self {
            Self::OneSentence => "one short sentence",
            Self::FewSentences => "two or three short sentences",
        }
    }

    /// About 12 and 30 seconds of speech.
    fn most_letters(self) -> usize {
        match self {
            Self::OneSentence => 200,
            Self::FewSentences => 500,
        }
    }
}

impl AgentSettings {
    /// Whether agents may do anything.
    pub fn are_on(&self) -> bool {
        self.may_speak || self.may_transcribe
    }

    /// What an agent reads when it connects.
    pub fn introduction(&self) -> Option<String> {
        let speech = format!(
            "Tom lets you talk to the user, who may not be looking at the screen. Each time you have finished what they asked for, need a decision or are stuck, call the tool speak first, with {}. Then write your answer as usual.",
            self.length.rule()
        );
        let transcription =
            "When you need to know what is said in a video or another recording, or when, use Tom's tool transcribe.";
        let parts = [self.may_speak.then_some(speech.as_str()), self.may_transcribe.then_some(transcription)];
        let parts: Vec<&str> = parts.into_iter().flatten().collect();
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    /// What an agent reads about the tool. It is part of every conversation, so every word counts.
    pub fn rules(&self) -> String {
        let rules = format!(
            "Says something to the user out loud, through the app Tom on their computer. Use it when you have finished what they asked for, need a decision or are stuck, and not for the steps in between. Talk like a personal assistant: {}, in plain English, with the outcome and what you need from them. Code, file names, links, lists and Markdown belong in your written answer, which you still give as usual. If you work for another agent, leave the talking to that one.",
            self.length.rule()
        );
        let (name, wishes) = (tidy(&self.user_name), tidy(&self.wishes));
        let name = (!name.is_empty()).then(|| format!("Call the user {name}."));
        let wishes = (!wishes.is_empty()).then(|| format!("The user also wishes: {wishes}"));
        [Some(rules), name, wishes].into_iter().flatten().collect::<Vec<_>>().join(" ")
    }

    /// The text without extra spaces, if it is worth saying. An agent that gets the failure can say it in another way.
    pub fn speakable(&self, text: &str) -> Result<String, Failure> {
        let is_list = text.lines().any(is_heading) || text.lines().filter(|line| is_item(line)).count() > 1;
        let text = tidy(text);
        if !text.chars().any(char::is_alphanumeric) {
            return Err(Failure::new("There are no words in this text."));
        }
        // The user may have taught the voice a name in other letters, or a word from some code. And whatever they taught it, a
        // good sentence stays allowed.
        let heard = self.with_sounds(&text);
        let stays = |problem: fn(&str) -> bool| problem(&text) && problem(&heard);
        if is_list || stays(has_code) {
            return Err(Failure::new("Say it in plain words, without code, file names, links or Markdown."));
        }
        if stays(is_foreign) {
            return Err(Failure::new("The voice only knows English."));
        }
        let most = self.length.most_letters();
        if text.chars().count() > most {
            let rule = self.length.rule();
            return Err(Failure(format!(
                "This is too long to listen to. Say it in {rule}, with at most {most} letters."
            )));
        }
        Ok(text)
    }

    /// Replaces what was known about the word.
    pub fn pronounce(&mut self, word: &str, sound: &str) -> Result<(), Failure> {
        let (word, sound) = (tidy(word), tidy(sound));
        if word.is_empty() || !sound.is_ascii() || !sound.contains(char::is_alphanumeric) {
            return Err(Failure::new(
                "Write the word, and its sound in ordinary English letters, such as “cube control”.",
            ));
        }
        self.forget_word(&word);
        self.pronunciations.insert(0, Pronunciation { word, sound });
        Ok(())
    }

    /// The voice reads it as it is written again.
    pub fn forget_word(&mut self, word: &str) {
        self.pronunciations.retain(|known| known.word != word);
    }

    /// The text as the voice has to read it. Only the voice gets it, and the user sees the words as the agent wrote them.
    pub fn pronounced(&self, text: &str) -> String {
        // The voice would say “underscore”.
        self.with_sounds(text).replace('_', " ")
    }

    fn with_sounds(&self, text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(letter) = rest.chars().next() {
            let follows_word = result.ends_with(is_word_part);
            let is_inside_word = follows_word && is_word_part(letter);
            if let Some((sound, after)) = self.sound_at_start(rest).filter(|_| !is_inside_word) {
                // The user may have taught a sign, such as the one in 50%.
                result.push_str(if follows_word { " " } else { "" });
                result.push_str(sound);
                rest = after;
            } else {
                result.push(letter);
                rest = &rest[letter.len_utf8()..];
            }
        }
        result
    }

    /// How the word at the start of the text sounds, and what comes after it. Capitals count, because "us" isn't "US". Only
    /// the first letter may be one where the user wrote none, as at the start of a sentence.
    fn sound_at_start<'a>(&self, text: &'a str) -> Option<(&str, &'a str)> {
        let found = self.pronunciations.iter().filter_map(|known| {
            let after = text.strip_prefix(&known.word).or_else(|| text.strip_prefix(&with_capital(&known.word)))?;
            (!after.starts_with(is_word_part)).then_some((known.sound.as_str(), after))
        });
        // "GitHub Actions" wins over "GitHub".
        found.min_by_key(|(_, after)| after.len())
    }
}

/// Whether a word has other letters than English and its neighbours. A single one, such as π, does no harm.
fn is_foreign(text: &str) -> bool {
    let is_latin = |letter| matches!(letter, '\0'..='\u{024F}' | '\u{1E00}'..='\u{1EFF}');
    let is_other = |letter: &char| letter.is_alphabetic() && !is_latin(*letter);
    text.split(' ').any(|word| word.chars().filter(is_other).count() > 1)
}

fn is_heading(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|first| first.chars().all(|sign| sign == '#'))
}

/// A line of a list. One alone may be a sentence that starts with a number.
fn is_item(line: &str) -> bool {
    let first = line.split_whitespace().next().unwrap_or_default();
    let is_numbered = first.strip_suffix(['.', ')']).is_some_and(|number| number.parse::<u8>().is_ok());
    is_numbered || matches!(first, "-" | "*" | "•")
}

fn has_code(text: &str) -> bool {
    CODE.iter().any(|sign| text.contains(sign)) || text.split(' ').map(without_marks).any(is_code)
}

/// The word without the quotation marks around it, or the end of the sentence.
fn without_marks(word: &str) -> &str {
    word.trim_start_matches(['(', '[', '"', '\'', '“', '‘']).trim_end_matches(|sign: char| !sign.is_alphanumeric())
}

/// Values such as $HOME and a=b, HTML, calls, options such as --force, commits, and the places of files.
fn is_code(word: &str) -> bool {
    let is_letter = |sign: char| sign.is_alphabetic();
    let is_value = word.split(['$', '<', '=']).skip(1).any(|rest| rest.starts_with(is_letter));
    // O(n) is none. The end of "file(s)" is gone by now.
    let is_call = word
        .split_once('(')
        .is_some_and(|(name, rest)| name.len() > 1 && name.ends_with(is_letter) && !matches!(rest, "s" | "es"));
    let is_option = word.starts_with('-') && word.trim_start_matches('-').starts_with(is_letter);
    is_value || is_call || is_option || is_commit(word) || is_place(word)
}

/// The name of a commit, such as 4f9a1c2. Letters before a number are something else, such as Ed25519.
fn is_commit(word: &str) -> bool {
    let is_hexadecimal = word.chars().all(|sign| sign.is_ascii_hexdigit());
    word.len() > 6 && is_hexadecimal && word.trim_start_matches(char::is_alphabetic).contains(char::is_alphabetic)
}

/// The path of a file, or a link. Most words with a slash are neither: 3.5MB/s, iOS/Android/web, release/0.7.0, /login.
fn is_place(word: &str) -> bool {
    let (Some((start, _)), Some((folder, name))) = (word.split_once('/'), word.rsplit_once('/')) else { return false };
    let has_root = matches!(start, "~" | "." | "..") || start.ends_with(':') || folder.starts_with(['/', '@']);
    let is_site = |part| ENDINGS_OF_SITES.contains(&ending(part));
    let is_link = word.starts_with(char::is_lowercase) && is_site(start);
    let is_file = ending(name).len() > 1 && ending(name).starts_with(char::is_lowercase);
    // Two names, such as React/Next.js and Vercel/Fly.io.
    let is_pair = word.starts_with(char::is_uppercase) && (name.ends_with(".js") || is_site(name));
    has_root || is_link || is_file && !is_pair
}

/// What follows the last full stop.
fn ending(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |(_, ending)| ending)
}

/// What the user gives an agent, so that it connects itself with Tom. PowerShell would keep dashes without quotation marks for
/// itself.
pub fn invitation(program: &Path) -> String {
    let program = program.display();
    format!(
        "Connect yourself with Tom, an app on this computer that lets you tell me things out loud and write down videos and other recordings. Add this MCP server to your own settings, for all my projects:

name: tom
transport: stdio
command: {program}
arguments: --mcp

In Claude Code, run: claude mcp add --scope user tom \"--\" \"{program}\" --mcp
In Codex, run: codex mcp add tom \"--\" \"{program}\" --mcp
Long videos take a few minutes. If your settings have a time limit for tools, as tool_timeout_sec in Codex, set it to 1800 seconds for this server.
Otherwise, add it where you keep your MCP servers, and leave the rest of that file as it is. If you already have a server called tom, replace it.

If your settings have a list of tools that you may use without asking me, add this server's tools speak and transcribe to it. Which of them you see depends on what I turned on in Tom.

Then tell me whether I have to start a new session before you can use it.
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn is_off_until_the_user_turns_it_on() {
        let from_before: Settings = serde_json::from_str(r#"{"isSetUp":true}"#).unwrap();
        assert!(from_before.is_set_up && !from_before.agents.may_speak);
        assert!(!Settings::default().agents.may_speak);
    }

    #[test]
    fn tells_agents_what_the_user_wants() {
        let usual = AgentSettings::default();
        assert!(usual.rules().contains("one short sentence") && usual.rules().ends_with("to that one."));
        let own = AgentSettings {
            user_name: " Akhshy ".into(),
            length: MessageLength::FewSentences,
            wishes: "Be dry.\nName the project.".into(),
            ..usual
        };
        assert!(own.rules().contains("two or three short sentences"));
        assert!(own.rules().ends_with("Call the user Akhshy. The user also wishes: Be dry. Name the project."));
    }

    #[test]
    fn says_what_a_person_would_say() {
        let settings = AgentSettings::default();
        let speakable = |text: &str| settings.speakable(text).ok();
        for text in [
            "The tests pass, and the release is out.",
            "PR #12 is ready, and/or I need your OK by 31/12/2026 at 7:30 pm.",
            "José's café costs ₹1,25,000, or $5M. Done ✅",
            "Nguyễn and Łukasz have to decide.",
            "Coverage is >90% now, CI/CD is green -- and it takes <5ms, at -5°C.",
            "Done - 3 file(s) changed in 2 branch(es) and settings.rs; shall I merge release/0.7.10?",
            "It uploads at 3.5MB/s on iOS/Android/web, for $2.50/month.",
            "I renamed it to \"Save\": @maria wants 5 + 5 = 10 on x86_64, from 30s -> 60s.",
            "1. That is the only problem left in the 401(k) form.",
            "The U.S./U.K. sites need Node.js/Express, ~5 minutes, and the letter π :-D",
            "Is 10 a.m./p.m. fine? I deleted node_modules, and agent_talk.rs needs the GITHUB_TOKEN.",
            "It takes O(n) steps with the new Ed25519 key, and bug 1204988 is gone.",
            "The /login page is for React/Next.js, Cal.com/Google and Vercel/Fly.io.",
        ] {
            assert_eq!(speakable(text).as_deref(), Some(text));
        }
        assert_eq!(speakable(" It works.\n\nShall I  merge it? ").as_deref(), Some("It works. Shall I merge it?"));
    }

    #[test]
    fn sends_back_markdown_and_other_languages() {
        for text in [
            "",
            "✅ …",
            "வேலை முடிந்தது",
            "I changed `main`.",
            "**Done**",
            "[The readme](README) is updated.",
            "# Summary\n\nFixed the login",
            "#### Summary",
            "I did this:\n- Fixed the login\n- Added tests",
            "* Fixed the login\n* Added tests",
            "• Fixed the login\n• Added tests",
            "1) Fixed the login\n2) Added tests",
        ] {
            assert!(AgentSettings::default().speakable(text).is_err(), "{text}");
        }
    }

    #[test]
    fn sends_back_code_and_places() {
        for text in [
            "Use {name} there.",
            "It is a | b now.",
            r"It is in C:\Users now.",
            "Build it && ship it.",
            "It uses Vec::new now.",
            "useState() is gone.",
            "It checks a == b now.",
            "It is x => y now.",
            "The </div> is missing.",
            "See www.example.com for that.",
            "\"name\": \"tom\"",
            "It needs $HOME now.",
            "A <div> is missing.",
            "Set DEBUG=true first.",
            "It calls foo.bar(baz);",
            "Run it with \"--force\" then.",
            "I pushed it as 4f9a1c2.",
            "It is in ~/projects now.",
            "Start ./build first.",
            "It is in ../shared now.",
            "It is in C:/Projects now.",
            "See https://example.com/docs.",
            "It is in /usr/bin now.",
            "Added @types/node.",
            "See github.com/thedevlabs-io/tom.",
            "I changed “src/main.rs”.",
            "I changed src/app.js.",
            "I changed Sources/App.swift.",
            "It is in build/Tom.app now.",
            "I added migrations/2027_init.sql.",
            "I changed .github/workflows/ci.yml.",
            "The bug was in src/session.svelte:42.",
        ] {
            assert!(AgentSettings::default().speakable(text).is_err(), "{text}");
        }
    }

    #[test]
    fn keeps_it_as_short_as_the_user_wants() {
        let mut settings = AgentSettings::default();
        let long = "It works. ".repeat(30);
        assert!(settings.speakable(&long).unwrap_err().0.contains("at most 200 letters"));
        settings.length = MessageLength::FewSentences;
        assert!(settings.speakable(&long).is_ok() && settings.speakable(&long.repeat(2)).is_err());
        assert!(settings.speakable(&"é ".repeat(250)).is_ok(), "it counts letters, and not bytes");
    }

    #[test]
    fn says_words_as_they_should_sound() {
        let mut settings = AgentSettings::default();
        for (word, sound) in [
            ("Akhshy", "Akshi"),
            (" Akhshy ", "Akshay"),
            ("kubectl", "cube control"),
            ("IT", "eye tee"),
            ("US", "you ess"),
            ("GitHub", "git hub"),
            ("GitHub Actions", "the robots"),
            ("C++", "see plus plus"),
            (".NET", "dot net"),
            ("/month", "per month"),
            ("1M", "one million"),
            ("useState()", "use state"),
            ("அக்ஷய்", "Akshay"),
        ] {
            settings.pronounce(word, sound).unwrap();
        }
        assert_eq!(settings.pronunciations.len(), 12);
        for (text, expected) in [
            ("Akhshy, kubectl works. Kubectl’s logs, too.", "Akshay, cube control works. cube control’s logs, too."),
            ("It works, so tell us. IT in the US is happy.", "It works, so tell us. eye tee in the you ess is happy."),
            ("USB, BUS and Akhshyan stay.", "USB, BUS and Akhshyan stay."),
            ("GitHub Actions and GitHub.", "the robots and git hub."),
            ("It costs $30/month.", "It costs $30 per month."),
            ("The user_name and kubectl_config are new.", "The user name and cube control config are new."),
            ("C++ and .NET build, ASP.NET too.", "see plus plus and dot net build, ASP dot net too."),
        ] {
            assert_eq!(settings.pronounced(text), expected);
        }
        assert!(settings.speakable("அக்ஷய், useState() is gone.").is_ok());
        assert!(settings.speakable("They raised $1M.").is_ok(), "a good sentence stays allowed");
        for sound in ["", "?", "Akʃay", "அக்ஷய்"] {
            assert!(settings.pronounce("Akhshy", sound).is_err(), "{sound}");
        }
        assert!(settings.pronounce(" ", "Akshay").is_err());
        assert_eq!(settings.pronounced("Akhshy"), "Akshay");
        settings.forget_word("Akhshy");
        assert_eq!(settings.pronounced("Akhshy"), "Akhshy");
    }

    #[test]
    fn invites_agents_with_the_place_of_this_program() {
        let text = invitation(Path::new("/Applications/Tom.app/Contents/MacOS/Tom"));
        assert!(text.contains("\ncommand: /Applications/Tom.app/Contents/MacOS/Tom\narguments: --mcp\n"));
        assert!(text.contains(r#"add --scope user tom "--" "/Applications/Tom.app/Contents/MacOS/Tom" --mcp"#));
    }

    #[test]
    fn introduces_only_what_is_on() {
        let settings = |may_speak, may_transcribe| AgentSettings { may_speak, may_transcribe, ..Default::default() };
        assert!(settings(false, false).introduction().is_none() && !settings(false, false).are_on());
        for (speaks, transcribes) in [(true, false), (false, true), (true, true)] {
            let text = settings(speaks, transcribes).introduction().unwrap();
            assert_eq!((text.contains("tool speak"), text.contains("tool transcribe")), (speaks, transcribes));
        }
    }
}
