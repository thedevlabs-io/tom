//! Transcribes a recording the way a live dictation would, to test and measure without a microphone.

use std::path::Path;
use std::time::Duration;

use hound::{SampleFormat, WavReader};
use tom_core::piece_cutter::SAMPLE_RATE;
use tom_core::settings::Settings;
use tom_core::speech_model::SpeechModel;
use tom_core::{Failure, Language};

use crate::transcriber::Transcriber;

const SAMPLES_AT_ONCE: usize = SAMPLE_RATE / 20;

pub fn run(file: &Path, language: Language, model: Option<&'static SpeechModel>) -> Result<(), Failure> {
    let sound = read_sound(file)?;
    let model = model.or_else(|| Settings::load().usable_model(language));
    let transcriber = Transcriber::new(language, model, || {});
    for part in sound.chunks(SAMPLES_AT_ONCE) {
        transcriber.add(part.to_vec());
    }
    let (text, failure) = transcriber.finish(Duration::MAX, || {});
    println!("{text}");
    failure.map_or(Ok(()), Err)
}

fn read_sound(file: &Path) -> Result<Vec<f32>, Failure> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let mut recording = WavReader::open(file).map_err(|_| Failure(format!("Tom can’t open {name}.")))?;
    let format = recording.spec();
    if format.sample_rate != SAMPLE_RATE as u32 || format.channels != 1 {
        return Err(Failure(format!("{name} isn’t a 16 kHz mono recording.")));
    }
    let samples: hound::Result<Vec<f32>> = match format.sample_format {
        SampleFormat::Float => recording.samples().collect(),
        SampleFormat::Int => {
            let loudest = (1_i64 << (format.bits_per_sample - 1)) as f32;
            recording.samples::<i32>().map(|sample| sample.map(|sample| sample as f32 / loudest)).collect()
        }
    };
    samples.map_err(|_| Failure(format!("{name} is damaged.")))
}
