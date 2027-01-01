//! How agents ask for what is said in a video or another recording.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::failure::Failure;
use crate::language::Language;
use crate::speech_model::SpeechModel;
use crate::transcription::Transcription;

pub const TOOL: &str = "transcribe";
/// In bytes, for somebody who has all of it in a file. Claude Code takes 25,000 tokens, and a token of Tanglish has about two
/// letters.
const MOST_TEXT: usize = 40_000;
const SPELLED_BY_SOUND: &str = "Some English words in it are spelled by their sound, such as “tevalappar” for developer. Correct them from the context, and keep the times.";

/// Finds the models for a language that can be used, the best one first. They depend on whether the times matter.
pub type FindModels = fn(Language, bool) -> Vec<&'static SpeechModel>;

/// What an agent wants to know about a recording.
#[derive(Clone, Debug, PartialEq)]
pub struct TranscriptionRequest {
    pub file: PathBuf,
    pub model: &'static SpeechModel,
    with_times: bool,
    /// Where all of it goes, with the times of the words.
    save_to: Option<PathBuf>,
}

impl TranscriptionRequest {
    /// The failure tells the agent how to ask.
    pub fn new(arguments: &Value, find_models: FindModels) -> Result<Self, Failure> {
        let file = full_path(&arguments["file"])?
            .ok_or_else(|| Failure::new("Say which file it is, as “file”, with its full path."))?;
        let language = arguments["language"].as_str().and_then(Language::with_code);
        let language = language.ok_or_else(|| {
            Failure::new("Say which language it is, as “language”: en for English, ta for Tamil or Tanglish.")
        })?;
        let save_to = full_path(&arguments["save_to"])?;
        if save_to.as_ref().is_some_and(|file| file.extension().is_none_or(|ending| ending != "json")) {
            return Err(Failure::new("The name of the file for “save_to” has to end in .json."));
        }
        if let Some(file) = save_to.as_ref().filter(|file| file.exists()) {
            return Err(Failure(format!("There is already a file at {}. Choose another name.", file.display())));
        }
        if let Some(folder) = save_to.as_ref().and_then(|file| file.parent()).filter(|folder| !folder.is_dir()) {
            return Err(Failure(format!("There is no folder {}. Make it first.", folder.display())));
        }
        let with_times = arguments["times"].as_bool().unwrap_or(true);
        let models = find_models(language, with_times || save_to.is_some());
        let Some(&best) = models.first() else {
            return Err(Failure(format!(
                "Tom has no model for {} yet. Ask the user to open Tom and download one on the page Models.",
                language.name()
            )));
        };
        let wanted = arguments["model"].as_str().filter(|id| !id.is_empty());
        let model = wanted.map_or(Some(best), |id| models.iter().copied().find(|model| model.id == id));
        let model = model.ok_or_else(|| {
            let ids: Vec<&str> = models.iter().map(|model| model.id).collect();
            Failure(format!("For {}, this computer only has: {}.", language.name(), ids.join(", ")))
        })?;
        Ok(Self { file, model, with_times, save_to })
    }

    /// Saves what the agent wants to have in a file, and returns what it reads at once.
    pub fn answer(&self, transcription: &Transcription) -> String {
        let mut notes = vec![about(self.model)];
        if self.model.language == Language::Tanglish {
            notes.push(SPELLED_BY_SOUND.to_owned());
        }
        if let Some(problem) = &transcription.problem {
            notes.push(format!("Some of it is missing. {problem}"));
        }
        let saved = self.save_to.as_ref().map(|file| (file.display(), save(transcription, file)));
        match &saved {
            Some((file, Ok(()))) => {
                notes.push(format!("All of it is in {file}, with the start and end of every word."));
            }
            // A recording can take long, so its text isn't thrown away.
            Some((file, Err(error))) => notes.push(format!("Tom couldn’t save {file}: {error}")),
            None => {}
        }
        let mut text = transcription.text(self.with_times);
        if text.is_empty() {
            text.push_str("Tom heard no words in it.");
        } else if matches!(saved, Some((_, Ok(())))) && text.len() > MOST_TEXT {
            notes.push("Below is only the beginning.".to_owned());
            let end = text[..text.floor_char_boundary(MOST_TEXT)].rfind('\n').unwrap_or(0);
            text.truncate(end);
        }
        format!("{}\n\n{}", notes.join(" "), text.trim_end())
    }
}

/// Never replaces a file.
fn save(transcription: &Transcription, file: &Path) -> Result<(), Failure> {
    let json = transcription.json()?;
    let written = File::create_new(file)?.write_all(json.as_bytes());
    // Half a file would be in the way of the next try.
    Ok(written.inspect_err(|_| drop(fs::remove_file(file)))?)
}

/// The agent may have another working folder than Tom.
fn full_path(path: &Value) -> Result<Option<PathBuf>, Failure> {
    let path = path.as_str().map(PathBuf::from);
    match path {
        Some(path) if !path.is_absolute() => Err(Failure(format!("{} isn’t a full path.", path.display()))),
        path => Ok(path),
    }
}

fn about(model: &SpeechModel) -> String {
    let (name, mistakes, seconds) = (model.name, model.mistakes, seconds(model));
    format!(
        "Written by {name}. In tests, it got {mistakes} of 100 words wrong, and the times were usually off by {seconds} s."
    )
}

fn seconds(model: &SpeechModel) -> f64 {
    f64::from(model.time_error) / 1000.0
}

/// What an agent reads about the tool. It is part of every conversation, so every word counts.
pub fn tool(find_models: FindModels) -> Value {
    let mut tool = json!({
        "name": TOOL,
        "title": "Transcribe a recording",
        "description": "Writes down what is said in a video or another recording, in English or Tanglish (Tamil mixed with English, in English letters). The app Tom does it on this computer. Returns a line for every sentence, with its start and end in seconds if you want.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "file": {"type": "string", "description": "Full path of the video or recording"},
                "language": {"type": "string", "enum": ["en", "ta"], "description": "en for English, ta for Tamil or Tanglish"},
                "times": {"type": "boolean", "default": true, "description": "Choose false if you only need the text"},
                "save_to": {"type": "string", "description": "Full path of a new .json file for all of it, with the start and end of every word. Use it for captions, and for more than half an hour"},
            },
            "required": ["file", "language"],
        },
        "annotations": {"destructiveHint": false, "openWorldHint": false},
    });
    // Without a choice, there is nothing to say about it.
    let choices =
        Language::ALL.map(|language| find_models(language, true)).into_iter().filter(|models| models.len() > 1);
    let choices: Vec<&SpeechModel> = choices.flatten().collect();
    if !choices.is_empty() {
        let about = |model: &&SpeechModel| {
            let (id, language) = (model.id, model.language.code());
            format!("{id} ({language}, {} of 100 words wrong, times off by {} s)", model.mistakes, seconds(model))
        };
        let list: Vec<String> = choices.iter().map(about).collect();
        let description = format!(
            "Leave it out, and Tom takes the one with the most exact times, or without times the one with the fewest mistakes. You can choose {}.",
            list.join(", ")
        );
        let ids: Vec<&str> = choices.iter().map(|model| model.id).collect();
        tool["inputSchema"]["properties"]["model"] = json!({"type": "string", "enum": ids, "description": description});
    }
    tool
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TemporaryFolder;
    use crate::transcript::RecognisedWord;
    use crate::transcription::sentences;
    use crate::vocabulary::Vocabulary;

    fn with_ids(ids: &[&str], language: Language) -> Vec<&'static SpeechModel> {
        ids.iter().filter_map(|id| SpeechModel::with_id(id)).filter(|model| model.language == language).collect()
    }

    /// A computer with both small models and a bigger one.
    fn three(language: Language, for_times: bool) -> Vec<&'static SpeechModel> {
        let english = if for_times { ["cohere-2-nano", "tinyasr-en"] } else { ["tinyasr-en", "cohere-2-nano"] };
        with_ids(&[english[0], english[1], "tinyasr-ta"], language)
    }

    fn only_tamil(language: Language, _: bool) -> Vec<&'static SpeechModel> {
        with_ids(&["tinyasr-ta"], language)
    }

    fn recording() -> PathBuf {
        std::env::temp_dir().join("talk.mp4")
    }

    fn refusal(arguments: &Value, find_models: FindModels) -> String {
        TranscriptionRequest::new(arguments, find_models).unwrap_err().0
    }

    #[test]
    fn lets_an_agent_choose_the_model() {
        let model = |arguments: Value| {
            let mut all = json!({"file": recording(), "language": "en"});
            all.as_object_mut().unwrap().extend(arguments.as_object().unwrap().clone());
            TranscriptionRequest::new(&all, three).unwrap().model.id
        };
        assert_eq!(model(json!({})), "cohere-2-nano");
        assert_eq!(model(json!({"times": false})), "tinyasr-en");
        // The times of the words also have to be right when the sentences have none.
        assert_eq!(model(json!({"times": false, "save_to": std::env::temp_dir().join("new.json")})), "cohere-2-nano");
        assert_eq!(model(json!({"model": "tinyasr-en"})), "tinyasr-en");
        assert_eq!(model(json!({"language": "ta"})), "tinyasr-ta");
        let other = json!({"file": recording(), "language": "ta", "model": "tinyasr-en"});
        assert!(refusal(&other, three).ends_with("only has: tinyasr-ta."));
    }

    #[test]
    fn says_what_is_missing() {
        for (arguments, expected) in [
            (json!({"language": "en"}), "which file"),
            (json!({"file": "talk.mp4", "language": "en"}), "full path"),
            (json!({"file": recording()}), "which language"),
            (json!({"file": recording(), "language": "fr"}), "which language"),
            (json!({"file": recording(), "language": "ta", "save_to": recording()}), "end in .json"),
            (json!({"file": recording(), "language": "ta", "save_to": recording().join("a.json")}), "no folder"),
            (json!({"file": recording(), "language": "en"}), "no model for English"),
        ] {
            assert!(refusal(&arguments, only_tamil).contains(expected), "{arguments}");
        }
    }

    #[test]
    fn offers_models_only_if_there_is_a_choice() {
        assert!(tool(only_tamil)["inputSchema"]["properties"]["model"].is_null());
        let choice = &tool(three)["inputSchema"]["properties"]["model"];
        assert_eq!(choice["enum"], json!(["cohere-2-nano", "tinyasr-en"]));
        assert!(
            choice["description"]
                .as_str()
                .unwrap()
                .contains("tinyasr-en (en, 9 of 100 words wrong, times off by 0.06 s)")
        );
    }

    #[test]
    fn saves_the_times_of_the_words_and_never_replaces_a_file() {
        let folder = TemporaryFolder::new();
        let file = folder.join("words.json");
        let arguments = json!({"file": recording(), "language": "en", "times": false, "save_to": file});
        let request = TranscriptionRequest::new(&arguments, three).unwrap();
        let words = [RecognisedWord::new("It", 0.5, 0.7), RecognisedWord::new("works.", 0.7, 1.1)];
        let transcription = Transcription {
            language: Language::English,
            model: request.model.id.into(),
            duration: 2.0,
            problem: Some("The file is damaged.".into()),
            sentences: sentences(&words, Language::English, &Vocabulary::default()),
        };
        let answer = request.answer(&transcription);
        assert!(answer.ends_with("\n\nIt works.") && answer.contains("The file is damaged."), "{answer}");
        let saved: Transcription = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(saved, transcription);
        assert!(refusal(&arguments, three).contains("already a file"));
        // It may have come while Tom was writing. The text isn't lost then.
        let answer = request.answer(&transcription);
        assert!(answer.contains("couldn’t save") && answer.ends_with("It works."), "{answer}");
        let long = Transcription { sentences: vec![transcription.sentences[0].clone(); 9000], ..transcription.clone() };
        let request = TranscriptionRequest { save_to: Some(folder.join("long.json")), ..request };
        let answer = request.answer(&long);
        assert!(
            answer.contains("only the beginning") && answer.len() < MOST_TEXT + 500 && answer.ends_with("It works.")
        );
        let silence = Transcription { sentences: Vec::new(), ..transcription };
        let request = TranscriptionRequest { save_to: None, ..request };
        assert!(request.answer(&silence).ends_with("Tom heard no words in it."));
    }
}
