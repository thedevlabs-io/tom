//! What is said in a video or another recording, and when.

use serde::{Deserialize, Serialize};

use crate::engine_process::EngineProcess;
use crate::failure::Failure;
use crate::language::Language;
use crate::speech_model::{Engine, SpeechModel};
use crate::transcript::{self, RecognisedWord, text_of};
use crate::vocabulary::Vocabulary;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transcription {
    pub language: Language,
    /// The id of the model that wrote it.
    pub model: String,
    /// How long the recording is, in seconds.
    pub duration: f64,
    /// Why some of it is missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    pub sentences: Vec<Sentence>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sentence {
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub words: Vec<RecognisedWord>,
}

/// The models on this computer that can write down a recording. The first one has the most exact times, or for a text without
/// times the fewest mistakes.
pub fn models(language: Language, for_times: bool) -> Vec<&'static SpeechModel> {
    let has_engine = EngineProcess::is_available();
    let can_run = |model: &&SpeechModel| model.is_installed() && (has_engine || model.engine == Engine::TinyAsr);
    best_first(SpeechModel::of(language).filter(can_run), for_times)
}

fn best_first(models: impl Iterator<Item = &'static SpeechModel>, for_times: bool) -> Vec<&'static SpeechModel> {
    let mut models: Vec<_> = models.collect();
    let order = |model: &&SpeechModel| {
        let (time_error, mistakes) = (model.time_error, u16::from(model.mistakes));
        if for_times { (time_error, mistakes) } else { (mistakes, time_error) }
    };
    models.sort_by_key(order);
    models
}

/// Makes sentences of what the model wrote, in the letters and with the words that the user wants.
pub fn sentences(words: &[RecognisedWord], language: Language, vocabulary: &Vocabulary) -> Vec<Sentence> {
    let sentence = |words: &[RecognisedWord]| {
        let words = vocabulary.corrected_words(&language.readable_words(words));
        let words: Vec<RecognisedWord> = words
            .into_iter()
            .map(|word| RecognisedWord { start: rounded(word.start), end: rounded(word.end), ..word })
            .collect();
        Sentence { start: words[0].start, end: words[words.len() - 1].end, text: text_of(&words), words }
    };
    transcript::sentences(words).map(sentence).collect()
}

/// No model knows its times better than to a hundredth of a second.
pub fn rounded(seconds: f64) -> f64 {
    (seconds * 100.0).round() / 100.0
}

impl Transcription {
    /// A line for every sentence. With times, it begins with its start and its end in seconds.
    pub fn text(&self, with_times: bool) -> String {
        let line = |Sentence { start, end, text, .. }: &Sentence| {
            if with_times { format!("[{start:.2}-{end:.2}] {text}\n") } else { format!("{text}\n") }
        };
        self.sentences.iter().map(line).collect()
    }

    /// All of it, with the times of the words. Every sentence has a line of its own, because some programs only read a file with
    /// long lines in part.
    pub fn json(&self) -> Result<String, Failure> {
        let mut json = serde_json::to_string(&Self { sentences: Vec::new(), ..self.clone() })?;
        // What is left is an empty list and the end.
        json.truncate(json.len() - "]}".len());
        let sentences: Result<Vec<String>, _> = self.sentences.iter().map(serde_json::to_string).collect();
        Ok(format!("{json}\n{}\n]}}\n", sentences?.join(",\n")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vocabulary::VocabularyWord;

    fn transcription() -> Transcription {
        let words = [
            ("நாளைக்குக்", 0.204, 0.8),
            ("காலை", 0.8, 1.2),
            ("கால்", 1.2, 1.6),
            ("இருக்கு.", 1.6, 2.0),
            ("Ask", 2.5, 2.7),
            ("car", 2.7, 2.9),
            ("thick", 2.9, 3.1),
            // After a long pause, a new sentence begins.
            ("சரி", 9.0, 9.4),
        ];
        let words = words.map(|(text, start, end)| RecognisedWord::new(text, start, end));
        let vocabulary = Vocabulary::new(vec![VocabularyWord::new("Karthik", &["car thick"], false)]);
        let sentences = sentences(&words, Language::Tanglish, &vocabulary);
        Transcription {
            language: Language::Tanglish,
            model: "tinyasr-ta".into(),
            duration: 10.0,
            problem: None,
            sentences,
        }
    }

    #[test]
    fn prefers_exact_times_or_few_mistakes() {
        let ids = |for_times, without: &[&str]| -> Vec<&str> {
            let models = SpeechModel::of(Language::English).filter(|model| !without.contains(&model.id));
            best_first(models, for_times).iter().map(|model| model.id).take(2).collect()
        };
        assert_eq!(ids(true, &[]), ["cohere-2", "cohere-2-nano"]);
        assert_eq!(ids(false, &["cohere-2"]), ["cohere-2-nano", "whisper-turbo"]);
        // Whisper makes fewer mistakes than TinyASR, but only guesses its times.
        assert_eq!(ids(true, &["cohere-2", "cohere-2-nano", "parakeet-3"]), ["tinyasr-en", "whisper-turbo"]);
    }

    #[test]
    fn says_what_was_said_and_when() {
        let transcription = transcription();
        assert_eq!(transcription.text(false), "Naalaikku kaalai kaal irukku.\nAsk Karthik\nSari\n");
        assert_eq!(
            transcription.text(true),
            "[0.20-2.00] Naalaikku kaalai kaal irukku.\n[2.50-3.10] Ask Karthik\n[9.00-9.40] Sari\n"
        );
        let words = &transcription.sentences[1].words;
        assert_eq!(words[..], [RecognisedWord::new("Ask", 2.5, 2.7), RecognisedWord::new("Karthik", 2.7, 3.1)]);
    }

    #[test]
    fn writes_every_sentence_on_a_line_of_its_own() {
        let whole = transcription();
        let json = whole.json().unwrap();
        assert_eq!(json.lines().count(), 5);
        assert!(json.lines().nth(2).unwrap().contains(r#"{"text":"Karthik","start":2.7,"end":3.1}"#), "{json}");
        assert_eq!(serde_json::from_str::<Transcription>(&json).unwrap(), whole);
        let empty = Transcription { sentences: Vec::new(), problem: Some("The file is damaged.".into()), ..whole };
        assert_eq!(serde_json::from_str::<Transcription>(&empty.json().unwrap()).unwrap(), empty);
    }
}
