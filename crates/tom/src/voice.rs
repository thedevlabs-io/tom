//! Turns a text into sound. The voice needs about 170 MB for that, and only the end of a process gives them back. So it has one
//! of its own, which has ended before anybody hears the sound.

use std::fs;
use std::io::{self, Write};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

use ptts::checkpoint::read_config;
use ptts::preprocess::Lang;
use ptts::synth::{DeviceKind, Quant, Synth};
use tom_core::Failure;
use tom_core::process::{self, lasting_program};
use tom_core::voice_files::VoiceFiles;
use tom_core::word_pieces::WordPieces;

/// How many samples of its sound make a second.
pub const SAMPLE_RATE: u32 = 24_000;
/// With more of them, the voice gets slower: they wait for each other.
const THREADS: usize = 4;
/// A slow computer needs about half a minute for the longest message.
const LONGEST_WORK: Duration = Duration::from_secs(90);
/// What the process ends with when it has written down a reason instead of sound.
const HAS_REASON: u8 = 1;

/// The voice may crash or run out of memory. That ends only the process it is in.
pub fn sound(text: &str) -> Result<Vec<f32>, Failure> {
    let mut command = Command::new(lasting_program()?);
    command.arg("--voice").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut process = command.spawn()?;
    // Not as an argument, which every user of the computer could read. If it fails, the process has ended, and says why.
    if let Some(mut input) = process.stdin.take() {
        drop(input.write_all(text.as_bytes()));
    }
    let output = process.wait_with_output()?;
    match output.status.code() {
        Some(0) if !output.stdout.is_empty() => {
            Ok(output.stdout.as_chunks().0.iter().map(|sample| f32::from_le_bytes(*sample)).collect())
        }
        Some(code) if code == i32::from(HAS_REASON) => Err(Failure::new(String::from_utf8_lossy(&output.stdout))),
        // On Windows, an update of Tom ends it without an error.
        _ => Err(Failure::new("The voice stopped unexpectedly.")),
    }
}

pub fn run() -> ExitCode {
    process::end_after(LONGEST_WORK);
    let text = io::read_to_string(io::stdin()).map_err(Failure::from);
    let (content, code) = match text.and_then(|text| read(&text)) {
        Ok(samples) => (samples.iter().flat_map(|sample| sample.to_le_bytes()).collect(), ExitCode::SUCCESS),
        Err(reason) => (reason.0.into_bytes(), ExitCode::from(HAS_REASON)),
    };
    if io::stdout().write_all(&content).is_ok() { code } else { ExitCode::FAILURE }
}

fn read(text: &str) -> Result<Vec<f32>, Failure> {
    xn::set_num_threads(THREADS);
    let files = VoiceFiles::standard();
    if !files.are_complete() {
        return Err(Failure::new("The voice isn’t downloaded."));
    }
    let pieces = WordPieces::read(&fs::read(files.tokenizer())?).ok_or_else(|| cannot_work("unknown word pieces"))?;
    let voice = Synth::builder(read_config(files.config()).map_err(cannot_work)?, files.model(), Lang::En)
        .device(DeviceKind::Cpu)
        .quant(Quant::Q80)
        // The voice has a second thread for this, which would take 90 MB more.
        .inline_decode(true)
        .tokenizer(Box::new(Tokenizer(pieces)))
        .add_voice("default", files.speaker())
        .build()
        .map_err(cannot_work)?;
    if voice.sample_rate() != SAMPLE_RATE {
        return Err(cannot_work("unknown sample rate"));
    }
    voice.say(text).map_err(cannot_work)
}

fn cannot_work(problem: impl std::fmt::Display) -> Failure {
    Failure(format!("The voice can’t work: {problem}"))
}

struct Tokenizer(WordPieces);

impl ptts::Tokenizer for Tokenizer {
    fn encode(&self, text: &str) -> xn::Result<Vec<u32>> {
        Ok(self.0.pieces(text))
    }

    fn decode(&self, pieces: &[u32]) -> xn::Result<String> {
        Ok(self.0.text(pieces))
    }
}
