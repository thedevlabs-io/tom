//! Reads the sound of a video or another recording, with every moment where a player has it.

use std::fs::File;
use std::path::Path;

use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::packet::Packet;
use symphonia::core::units::TimeBase;
use tom_core::Failure;
use tom_core::resampler::Resampler;

use crate::video_index::{SoundOfVideo, VideoIndex};

/// Some files round their times, so a shorter gap between two parts of the sound isn't one. In seconds.
const SHORTEST_GAP: f64 = 0.02;

pub struct MediaFile {
    name: String,
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    time_base: TimeBase,
    /// When the first sound of the file is heard, in seconds.
    start: f64,
    /// How many samples a second has in the file.
    rate: u32,
    /// How many samples came before, counted from the start of the video.
    position: i64,
    /// Is gone after the end.
    resampler: Option<Resampler>,
}

impl MediaFile {
    pub fn open(path: &Path) -> Result<Self, Failure> {
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        let unopened = |error| Failure(format!("Tom can’t open {name}: {error}"));
        let mut file = File::open(path).map_err(unopened)?;
        let index = VideoIndex::read(&mut file).map_err(unopened)?;
        if index.has_only_pictures() {
            return Err(Failure(format!("{name} has no sound.")));
        }
        let source = Box::new(SoundOfVideo::new(file, &index).map_err(unopened)?);
        let source = MediaSourceStream::new(source, MediaSourceStreamOptions::default());
        let mut hint = Hint::new();
        if let Some(ending) = path.extension().and_then(|ending| ending.to_str()) {
            hint.with_extension(ending);
        }
        let probe = symphonia::default::get_probe();
        let unreadable = || {
            Failure(format!(
                "Tom can’t read the sound of {name}. Turn it into a WAV file first, for example with ffmpeg."
            ))
        };
        let format = probe.probe(&hint, source, FormatOptions::default(), MetadataOptions::default());
        let mut format = format.map_err(|_| unreadable())?;
        // A phone can write the same sound twice, for its own speakers and for everybody else.
        let readable = format.tracks().iter().find_map(|track| {
            let sound = track.codec_params.as_ref()?.audio()?;
            let decoder = symphonia::default::get_codecs().make_audio_decoder(sound, &AudioDecoderOptions::default());
            Some((track.id, sound.sample_rate?, track.time_base?, decoder.ok()?))
        });
        let (track, rate, time_base, decoder) = readable.ok_or_else(unreadable)?;
        let silence = silence_before_sound(&mut *format).map(|samples| -f64::from(samples) / f64::from(rate));
        let start = index.start_of_sound(track).or(silence).unwrap_or(0.0);
        let resampler = Some(Resampler::new(rate));
        Ok(Self { name, format, decoder, track, time_base, start, rate, position: 0, resampler })
    }

    /// How long it is in seconds, if the file says so.
    pub fn duration(&self) -> Option<f64> {
        let duration = self.format.tracks().iter().find(|track| track.id == self.track)?.duration?;
        Some(self.time_base.calc_duration_saturating(duration).as_secs_f64() + self.start)
    }

    /// How much of it has been read, in seconds.
    pub fn position(&self) -> f64 {
        self.position as f64 / f64::from(self.rate)
    }

    /// Returns the next part of the sound, in 16 kHz and with one channel, or nothing after the end. After a failure, there is
    /// nothing more.
    pub fn next_part(&mut self) -> Result<Option<Vec<f32>>, Failure> {
        while self.resampler.is_some() {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                // What begins again inside a file is another recording.
                Ok(None) | Err(Error::ResetRequired) => return Ok(self.resampler.take().map(Resampler::finish)),
                Err(error) => return Err(self.broken_off(&error)),
            };
            if packet.track_id != self.track {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(sound) => {
                    let samples = with_one_channel(&sound);
                    let samples = self.in_place(&packet, samples);
                    return Ok(self.resampler.as_mut().map(|resampler| resampler.add(&samples)));
                }
                // The next part then leaves a gap for it.
                Err(Error::DecodeError(_)) => {}
                Err(error) => return Err(self.broken_off(&error)),
            }
        }
        Ok(None)
    }

    /// Leaves out what is before the start of the video, and puts silence where something is missing.
    fn in_place(&mut self, packet: &Packet, mut samples: Vec<f32>) -> Vec<f32> {
        // The decoder has already left out what the packet wants to be left out.
        let left_out = self.time_base.calc_duration_saturating(packet.trim_start).as_secs_f64();
        let time = self.time_base.calc_time_saturating(packet.pts).as_secs_f64() + left_out + self.start;
        let begin = (time * f64::from(self.rate)).round() as i64;
        let gap = begin - self.position;
        if gap as f64 > SHORTEST_GAP * f64::from(self.rate) {
            samples.splice(..0, std::iter::repeat_n(0.0, gap as usize));
        } else if self.position == 0 {
            samples.drain(..samples.len().min(begin.min(0).unsigned_abs() as usize));
        }
        self.position += samples.len() as i64;
        samples
    }

    fn broken_off(&mut self, error: &Error) -> Failure {
        self.resampler = None;
        Failure(format!("Tom couldn’t read {} to the end: {error}", self.name))
    }
}

/// Apple's programs write into a comment how many samples of silence they have put before the sound, as the second of several
/// hexadecimal numbers.
fn silence_before_sound(format: &mut dyn FormatReader) -> Option<u32> {
    let mut metadata = format.metadata();
    let comments = &metadata.skip_to_latest()?.media.tags;
    let comment = comments.iter().find(|comment| comment.raw.key.ends_with("iTunSMPB"))?;
    u32::from_str_radix(comment.raw.value.to_string().split_whitespace().nth(1)?, 16).ok()
}

fn with_one_channel(sound: &GenericAudioBufferRef) -> Vec<f32> {
    let mut samples: Vec<f32> = Vec::new();
    sound.copy_to_vec_interleaved(&mut samples);
    let channels = sound.spec().channels().count();
    samples.chunks_exact(channels).map(|channels| channels.iter().sum::<f32>() / channels.len() as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(name: &str) -> Vec<f32> {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sounds").join(name);
        let mut media = MediaFile::open(&file).unwrap();
        let mut sound = Vec::new();
        while let Some(part) = media.next_part().unwrap() {
            sound.extend(part);
        }
        sound
    }

    /// Each has a tone that begins after a second. The sound of the video starts half a second after the picture. All of them have
    /// silence before the sound, and say so in three ways.
    #[test]
    fn hears_everything_when_a_player_does() {
        for (name, expected) in [("video.mp4", 1.5), ("tone.m4a", 1.0), ("tone.mp3", 1.0)] {
            let sound = sound(name);
            let start = sound.iter().position(|sample| sample.abs() > 0.2).unwrap() as f64 / 16_000.0;
            assert!((start - expected).abs() < 0.005, "{name}: {start}");
            assert!((sound.len() as f64 / 16_000.0 - expected - 1.0).abs() < 0.1, "{name}: {}", sound.len());
        }
    }

    #[test]
    fn says_what_it_cannot_read() {
        let failure = |path: &str| MediaFile::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).err().unwrap().0;
        assert!(failure("tests/sounds/nothing.mp4").starts_with("Tom can’t open nothing.mp4: "));
        assert!(failure("Cargo.toml").contains("the sound of Cargo.toml"));
    }
}
