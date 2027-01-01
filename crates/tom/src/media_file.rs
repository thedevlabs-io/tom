//! Reads the sound of a video or another recording, with every moment where a player has it.

use std::collections::VecDeque;
use std::fs::File;
use std::io::ErrorKind;
use std::ops::RangeInclusive;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;

use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, Track};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::packet::Packet;
use symphonia::core::units::{Duration, TimeBase};
use tom_core::Failure;
use tom_core::media_timeline::{Edit, MediaTimeline, Piece};
use tom_core::resampler::Resampler;

use crate::video_index::{SoundOfVideo, VideoIndex};

/// How many samples a second can have. Anything else is a damaged file, and would take a lot of memory.
const RATES: RangeInclusive<u32> = 4_000..=384_000;
/// When more sound is missing than this, somebody has to know about it. In seconds.
const MOST_LOST: f64 = 1.0;
/// Not every file says how long a packet is, and most are about as long as this one. In seconds.
const USUAL_PACKET: f64 = 0.02;

pub struct MediaFile {
    name: String,
    format: Box<dyn FormatReader>,
    sound: ChosenTrack,
    timeline: MediaTimeline,
    /// What has been read and comes next.
    pieces: VecDeque<Piece>,
    /// Is gone after the end.
    resampler: Option<Resampler>,
    /// How long all sound is that couldn't be read, in seconds.
    damaged: f64,
    /// Whether the index knows that the end of the file is missing.
    is_cut_off: bool,
    /// Why there is nothing more, once everything has been read.
    ending: Option<Ending>,
}

enum Ending {
    Complete,
    Problem(String),
}

/// The track that Tom listens to.
struct ChosenTrack {
    id: u32,
    decoder: Box<dyn AudioDecoder>,
    /// How many samples a second has.
    rate: u32,
    time_base: TimeBase,
    /// Whether its length was measured, and isn't a guess.
    has_exact_length: bool,
}

impl MediaFile {
    pub fn open(path: &Path) -> Result<Self, Failure> {
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        let unopened = |error| Failure(format!("Tom can’t open {name}: {error}"));
        let mut file = File::open(path).map_err(unopened)?;
        let index = VideoIndex::read(&mut file).map_err(unopened)?;
        let silent = || Failure(format!("{name} has no sound."));
        if index.has_only_pictures() {
            return Err(silent());
        }
        let source = Box::new(SoundOfVideo::new(file, &index).map_err(unopened)?);
        let source = MediaSourceStream::new(source, MediaSourceStreamOptions::default());
        let mut hint = Hint::new();
        if let Some(ending) = path.extension().and_then(|ending| ending.to_str()) {
            hint.with_extension(ending);
        }
        let probe = symphonia::default::get_probe();
        let format = probe.probe(&hint, source, FormatOptions::default(), MetadataOptions::default());
        let mut format = format.map_err(|_| unreadable(&name))?;
        // A track of an unknown kind could be sound.
        if !format.tracks().iter().any(|track| track.codec_params.as_ref().is_none_or(CodecParameters::is_audio)) {
            return Err(silent());
        }
        // A phone can write the same sound twice, for its own speakers and for everybody else.
        let sound = format.tracks().iter().find_map(ChosenTrack::new).ok_or_else(|| unreadable(&name))?;
        let mut edits = index.edits(sound.id);
        if let Some(silence) = silence_before_sound(&mut *format).filter(|_| edits.is_empty()) {
            let silence = sound.time_base.calc_duration_saturating(Duration::new(silence.into()));
            edits.push(Edit::without_beginning(silence.as_secs_f64()));
        }
        let timeline = MediaTimeline::new(sound.rate, edits).ok_or_else(|| unreadable(&name))?;
        let (resampler, is_cut_off) = (Some(Resampler::new(sound.rate)), index.is_cut_off());
        let pieces = VecDeque::new();
        Ok(Self { name, format, sound, timeline, pieces, resampler, damaged: 0.0, is_cut_off, ending: None })
    }

    /// How long it is in seconds, if the file says so. A recording that was interrupted doesn't.
    pub fn duration(&self) -> Option<f64> {
        let media = self.format.media_info();
        let duration = media.time_base?.calc_duration_saturating(media.duration?).as_secs_f64();
        Some(duration).filter(|&duration| duration > 0.0)
    }

    /// How much of it has been read, in seconds.
    pub fn length(&self) -> f64 {
        self.timeline.length()
    }

    /// Returns the next part of the sound, in 16 kHz and with one channel, or nothing after the end. If something is missing, it fails
    /// after the last part.
    pub fn next_part(&mut self) -> Result<Option<Vec<f32>>, Failure> {
        while self.pieces.is_empty() && self.ending.is_none() {
            self.read_on();
        }
        let samples = match self.pieces.pop_front() {
            Some(Piece::Sound(samples)) => samples,
            // It can last for hours, so it comes in parts of a second.
            Some(Piece::Silence(length)) => {
                let part = length.min(self.sound.rate.into());
                if length > part {
                    self.pieces.push_front(Piece::Silence(length - part));
                }
                vec![0.0; part as usize]
            }
            None => {
                let rest = self.resampler.take().map(Resampler::finish);
                return match self.ending.replace(Ending::Complete) {
                    Some(Ending::Problem(problem)) => {
                        Err(Failure(format!("Tom couldn’t read all of {}: {problem}.", self.name)))
                    }
                    _ => Ok(rest),
                };
            }
        };
        Ok(self.resampler.as_mut().map(|resampler| resampler.add(&samples)))
    }

    fn read_on(&mut self) {
        // The library crashes over some damaged files, which must not take the text with it that was written until then.
        let next = panic::catch_unwind(AssertUnwindSafe(|| self.format.next_packet()));
        let problem = match next.unwrap_or(Err(Error::DecodeError("damaged"))) {
            Ok(Some(packet)) => match self.read(packet) {
                Ok(()) => return,
                Err(error) => Some(error),
            },
            Ok(None) => None,
            Err(error) => Some(error),
        };
        self.pieces.extend(self.timeline.finish());
        self.ending = Some(self.what_is_missing(problem).map_or(Ending::Complete, Ending::Problem));
    }

    fn read(&mut self, mut packet: Packet) -> Result<(), Error> {
        let Some(time_base) =
            self.format.tracks().iter().find(|track| track.id == packet.track_id).and_then(|track| track.time_base)
        else {
            return Ok(());
        };
        let seconds = |duration| time_base.calc_duration_saturating(duration).as_secs_f64();
        // The decoder leaves out what the packet wants to be left out.
        let moment = time_base.calc_time_saturating(packet.pts).as_secs_f64() + seconds(packet.trim_start);
        if packet.track_id != self.sound.id {
            self.timeline.notice(moment);
            return Ok(());
        }
        let length = seconds(packet.block_dur());
        // An MP3 that was joined from others only knows the length of the first one, and everything after it would be left out.
        packet.trim_end = Duration::ZERO;
        match self.sound.decoder.decode(&packet) {
            Ok(sound) => self.pieces.extend(self.timeline.add(moment, with_one_channel(&sound))),
            // The next one then leaves a gap for it.
            Err(Error::DecodeError(_) | Error::IoError(_) | Error::Unsupported(_)) => {
                self.damaged += length.max(USUAL_PACKET);
            }
            Err(error) => return Err(error),
        }
        Ok(())
    }

    /// To be called after the last packet, with the reason why there are no more, if there is one.
    fn what_is_missing(&self, reason: Option<Error>) -> Option<String> {
        let should_go_on = match reason {
            // Most files know where they end. An MP3 just stops.
            None => self.is_cut_off || self.sound.has_exact_length,
            Some(Error::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => true,
            Some(Error::ResetRequired) => return Some("another recording begins in it".to_owned()),
            Some(error) => return Some(error.to_string()),
        };
        // What was written into a pipe doesn't know its length, and nothing has to be missing there.
        let is_too_short = self.duration().map_or(self.is_cut_off, |duration| duration - self.length() > MOST_LOST);
        if should_go_on && is_too_short {
            return Some("it ends too early".to_owned());
        }
        if self.damaged > MOST_LOST {
            return Some("a part of it is damaged".to_owned());
        }
        (self.length() == 0.0).then(|| "there is no sound in it".to_owned())
    }
}

impl ChosenTrack {
    fn new(track: &Track) -> Option<Self> {
        let mut sound = track.codec_params.as_ref()?.audio()?.clone();
        if let Some(plain) = sound.extra_data.as_deref().and_then(plain_sound) {
            sound.extra_data = Some(plain.into());
        }
        let decoder =
            symphonia::default::get_codecs().make_audio_decoder(&sound, &AudioDecoderOptions::default()).ok()?;
        // The file can say how many there would be with the part that the decoder leaves out.
        let rate = decoder.codec_params().sample_rate.filter(|rate| RATES.contains(rate))?;
        // Whoever has noted down how much silence there is at the start has also counted the rest.
        Some(Self { id: track.id, decoder, rate, time_base: track.time_base?, has_exact_length: track.delay.is_some() })
    }
}

fn unreadable(name: &str) -> Failure {
    Failure(format!("Tom can’t read the sound of {name}. Turn it into a WAV file first, for example with ffmpeg."))
}

/// The smallest files have HE-AAC: ordinary AAC with the lower tones, and hints for guessing the higher ones. The decoder refuses
/// that if the file announces it. Speech doesn't need the higher ones, so this announces ordinary AAC with the same rate and
/// channels.
fn plain_sound(announced: &[u8]) -> Option<[u8; 2]> {
    const PLAIN: u16 = 2;
    const WITH_HINTS: [u16; 2] = [5, 29];
    let announced = u16::from_be_bytes(*announced.first_chunk()?);
    WITH_HINTS.contains(&(announced >> 11)).then(|| (PLAIN << 11 | announced & 0x07F8).to_be_bytes())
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
    use tom_core::id::Id;

    use super::*;

    fn recording(name: &str) -> Vec<u8> {
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sounds").join(name)).unwrap()
    }

    /// Returns everything that is heard in a file, and the failure that ended it.
    fn heard(name: &str, file: &[u8]) -> (Vec<f32>, Option<String>) {
        let path = std::env::temp_dir().join(format!("{}-{name}", Id::new()));
        std::fs::write(&path, file).unwrap();
        let mut sound = Vec::new();
        let result = MediaFile::open(&path).and_then(|mut media| {
            while let Some(part) = media.next_part()? {
                sound.extend(part);
            }
            Ok(())
        });
        std::fs::remove_file(path).unwrap();
        (sound, result.err().map(|failure| failure.0))
    }

    fn loudest(sound: &[f32]) -> f32 {
        sound.iter().fold(0.0, |loudest, sample| loudest.max(sample.abs()))
    }

    /// In seconds. The tone has to go on for a while without a break.
    fn start_of_tone(sound: &[f32]) -> f64 {
        let start = sound.iter().position(|sample| sample.abs() > 0.2).unwrap();
        assert!(sound[start..start + 6400].chunks(160).all(|part| loudest(part) > 0.2), "the tone has gaps");
        start as f64 / 16_000.0
    }

    /// Without a length, a program has written it into a pipe.
    fn wav(rate: u32, length: Option<u32>, samples: &[i16]) -> Vec<u8> {
        let (whole, data) = length.map_or((u32::MAX, u32::MAX), |length| (36 + length, length));
        let mut file = [&b"RIFF"[..], &whole.to_le_bytes(), b"WAVEfmt \x10\0\0\0\x01\0\x01\0"].concat();
        file.extend([rate, rate * 2].iter().flat_map(|number| number.to_le_bytes()));
        file.extend([&b"\x02\0\x10\0data"[..], &data.to_le_bytes()].concat());
        file.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
        file
    }

    /// Each has a tone that begins after a second. The sound of the video starts half a second after the picture. All of them have
    /// silence before the sound, and say so in three ways.
    #[test]
    fn hears_everything_when_a_player_does() {
        for (name, expected) in [("video.mp4", 1.5), ("tone.m4a", 1.0), ("tone.mp3", 1.0)] {
            let (sound, failure) = heard(name, &recording(name));
            let start = start_of_tone(&sound);
            assert!((start - expected).abs() < 0.005, "{name}: {start}");
            assert!((sound.len() as f64 / 16_000.0 - expected - 1.0).abs() < 0.1, "{name}: {}", sound.len());
            assert_eq!(failure, None);
        }
    }

    /// It should have 32 kHz, but has half of that without the hints for the higher tones. Its tone begins after 1.024 s. That there
    /// are 0.132 s of silence before the sound got lost in the download.
    #[test]
    fn hears_the_smallest_files() {
        let (sound, failure) = heard("downloaded.m4a", &recording("downloaded.m4a"));
        assert!((start_of_tone(&sound) - 1.156).abs() < 0.005, "{}", start_of_tone(&sound));
        assert_eq!(failure, None);
        // Kind 5 with 16 kHz and one channel becomes 32 kHz, and contains kind 2.
        assert_eq!(plain_sound(&[0b0010_1100, 0b0000_1010, 0b1000_1000, 0]), Some([0x14, 0x08]));
        assert_eq!(plain_sound(&[0x14, 0x08]), None);
    }

    #[test]
    fn hears_all_of_a_file_that_was_joined_or_damaged() {
        let one = recording("tone.mp3");
        let (sound, failure) = heard("joined.mp3", &[&one[..], &one].concat());
        assert!((start_of_tone(&sound[16_000 * 5 / 2..]) - 0.6).abs() < 0.1, "{}", sound.len());
        assert_eq!(failure, None);

        let mut damaged = recording("tone.m4a");
        let whole = heard("tone.m4a", &damaged).0;
        let end = damaged.len();
        // The second packet of the tone.
        damaged[end - 690..end - 600].fill(0xFF);
        let (sound, failure) = heard("damaged.m4a", &damaged);
        assert_eq!((sound.len(), failure), (whole.len(), None));
        assert!(loudest(&sound[16_000 * 13 / 10..]) > 0.2);
        damaged[end - 950..].fill(0x48);
        let failure = heard("damaged.m4a", &damaged).1.unwrap();
        assert!(failure.ends_with("a part of it is damaged."), "{failure}");
    }

    #[test]
    fn knows_whether_something_is_missing() {
        let (sound, failure) = heard("pipe.wav", &wav(16_000, None, &vec![9000; 16_000]));
        assert_eq!(failure, None);
        assert!(sound.len() > 15_000);

        let (video, music) = (recording("tone.m4a"), recording("tone.mp3"));
        for (name, download) in [("video.m4a", &video[..video.len() - 700]), ("music.mp3", &music[..music.len() / 2])] {
            let (sound, failure) = heard(name, download);
            assert!(failure.unwrap().ends_with("it ends too early."), "{name}");
            assert!(sound.len() > 14_000, "{name}: {}", sound.len());
        }
    }

    #[test]
    fn says_what_it_cannot_read() {
        let failure = |path: &str| MediaFile::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).err().unwrap().0;
        assert!(failure("tests/sounds/nothing.mp4").starts_with("Tom can’t open nothing.mp4: "));
        assert!(failure("Cargo.toml").contains("the sound of Cargo.toml"));
        assert!(heard("slow.wav", &wav(1, Some(4), &[0, 0])).1.unwrap().contains("the sound of "));
        assert!(heard("empty.wav", &wav(16_000, Some(0), &[])).1.unwrap().ends_with("there is no sound in it."));
    }
}
