//! Transcribes a recording the way a live dictation would, to test and measure without a microphone.

use std::path::Path;

use tom_core::piece_cutter::SAMPLE_RATE;
use tom_core::settings::Settings;
use tom_core::speech_model::SpeechModel;
use tom_core::{Failure, Language};

use crate::media_file::MediaFile;
use crate::transcriber::Transcriber;

const SAMPLES_AT_ONCE: usize = SAMPLE_RATE / 20;

pub fn run(file: &Path, language: Language, model: Option<&'static SpeechModel>) -> Result<(), Failure> {
    let mut media = MediaFile::open(file)?;
    let mut sound = Vec::new();
    while let Some(part) = media.next_part()? {
        sound.extend(part);
    }
    let model = model.or_else(|| Settings::load().usable_model(language));
    let transcriber = Transcriber::new(language, model, || {});
    for part in sound.chunks(SAMPLES_AT_ONCE) {
        transcriber.add(part.to_vec());
    }
    let (text, failure) = transcriber.finish(|| {});
    println!("{text}");
    failure.map_or(Ok(()), Err)
}
