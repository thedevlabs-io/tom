//! Reads the sound of a video or another recording, with every moment where a player has it.

use std::collections::VecDeque;
use std::fs::File;
use std::io::ErrorKind;
use std::ops::RangeInclusive;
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
/// So many damaged packets are about a second of sound. With more of them, somebody has to know about it.
const MOST_DAMAGED: usize = 40;

pub struct MediaFile {
    name: String,
    format: Box<dyn FormatReader>,
    sound: SoundTrack,
    timeline: MediaTimeline,
    /// What has been read and comes next.
    pieces: VecDeque<Piece>,
    /// Is gone after the end.
    resampler: Option<Resampler>,
    /// How many packets couldn't be read.
    damaged: usize,
}

/// The track that Tom listens to.
struct SoundTrack {
    id: u32,
    decoder: Box<dyn AudioDecoder>,
    /// How many samples a second has.
    rate: u32,
    time_base: TimeBase,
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
        let sound = format.tracks().iter().find_map(SoundTrack::new).ok_or_else(|| unreadable(&name))?;
        let mut edits = index.edits(sound.id);
        if let Some(silence) = silence_before_sound(&mut *format).filter(|_| edits.is_empty()) {
            let silence = sound.time_base.calc_duration_saturating(Duration::new(silence.into()));
            edits.push(Edit::without_beginning(silence.as_secs_f64()));
        }
        let (timeline, resampler) = (MediaTimeline::new(sound.rate, edits), Some(Resampler::new(sound.rate)));
        Ok(Self { name, format, sound, timeline, pieces: VecDeque::new(), resampler, damaged: 0 })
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

    /// Returns the next part of the sound, in 16 kHz and with one channel, or nothing after the end. After a failure, there is
    /// nothing more.
    pub fn next_part(&mut self) -> Result<Option<Vec<f32>>, Failure> {
        while let Some(resampler) = &mut self.resampler {
            match self.pieces.pop_front() {
                Some(Piece::Sound(samples)) => return Ok(Some(resampler.add(&samples))),
                // It can last for hours, so it comes in parts of a second.
                Some(Piece::Silence(length)) => {
                    let part = length.min(self.sound.rate.into());
                    if length > part {
                        self.pieces.push_front(Piece::Silence(length - part));
                    }
                    return Ok(Some(resampler.add(&vec![0.0; part as usize])));
                }
                None => match self.next_packet()? {
                    Some(packet) => self.read(packet)?,
                    None => return Ok(self.resampler.take().map(Resampler::finish)),
                },
            }
        }
        Ok(None)
    }

    fn next_packet(&mut self) -> Result<Option<Packet>, Failure> {
        let problem = match self.format.next_packet() {
            Ok(Some(packet)) => return Ok(Some(packet)),
            Ok(None) => None,
            Err(Error::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => {
                // Without a length, nobody knows where the end should be.
                let is_too_early = self.duration().is_some_and(|duration| duration - self.length() > 1.0);
                is_too_early.then(|| "it ends too early".to_owned())
            }
            Err(Error::ResetRequired) => Some("another recording begins in it".to_owned()),
            Err(error) => Some(error.to_string()),
        };
        match problem {
            Some(problem) => Err(self.broken_off(&problem)),
            None if self.damaged > MOST_DAMAGED => Err(self.broken_off("a part of it is damaged")),
            None => Ok(None),
        }
    }

    fn read(&mut self, mut packet: Packet) -> Result<(), Failure> {
        let Some(moment) = self.moment(&packet) else { return Ok(()) };
        if packet.track_id != self.sound.id {
            self.timeline.notice(moment);
            return Ok(());
        }
        // An MP3 that was joined from others only knows the length of the first one, and everything after it would be left out.
        packet.trim_end = Duration::ZERO;
        match self.sound.decoder.decode(&packet) {
            Ok(sound) => self.pieces.extend(self.timeline.add(moment, &with_one_channel(&sound))),
            // The next one then leaves a gap for it.
            Err(Error::DecodeError(_) | Error::IoError(_) | Error::Unsupported(_)) => self.damaged += 1,
            Err(error) => return Err(self.broken_off(&error.to_string())),
        }
        Ok(())
    }

    /// When the packet begins, in the time of the file.
    fn moment(&self, packet: &Packet) -> Option<f64> {
        let time_base = self.format.tracks().iter().find(|track| track.id == packet.track_id)?.time_base?;
        // The decoder leaves out what the packet wants to be left out.
        let left_out = time_base.calc_duration_saturating(packet.trim_start).as_secs_f64();
        Some(time_base.calc_time_saturating(packet.pts).as_secs_f64() + left_out)
    }

    fn broken_off(&mut self, problem: &str) -> Failure {
        self.resampler = None;
        Failure(format!("Tom couldn’t read all of {}: {problem}.", self.name))
    }
}

impl SoundTrack {
    fn new(track: &Track) -> Option<Self> {
        let mut sound = track.codec_params.as_ref()?.audio()?.clone();
        if let Some(plain) = sound.extra_data.as_deref().and_then(plain_sound) {
            sound.extra_data = Some(plain.into());
        }
        let decoder =
            symphonia::default::get_codecs().make_audio_decoder(&sound, &AudioDecoderOptions::default()).ok()?;
        // The file can say how many there would be with the part that the decoder leaves out.
        let rate = decoder.codec_params().sample_rate.filter(|rate| RATES.contains(rate))?;
        Some(Self { id: track.id, decoder, rate, time_base: track.time_base? })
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
    }

    #[test]
    fn knows_whether_something_is_missing() {
        let (sound, failure) = heard("pipe.wav", &wav(16_000, None, &vec![9000; 16_000]));
        assert_eq!(failure, None);
        assert!(sound.len() > 15_000);

        let download = recording("tone.m4a");
        let (sound, failure) = heard("download.m4a", &download[..download.len() - 700]);
        assert!(failure.unwrap().ends_with("it ends too early."));
        assert!(sound.len() > 14_000);
    }

    #[test]
    fn says_what_it_cannot_read() {
        let failure = |path: &str| MediaFile::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).err().unwrap().0;
        assert!(failure("tests/sounds/nothing.mp4").starts_with("Tom can’t open nothing.mp4: "));
        assert!(failure("Cargo.toml").contains("the sound of Cargo.toml"));
        assert!(heard("slow.wav", &wav(1, Some(4), &[0, 0])).1.unwrap().contains("the sound of "));
    }
}
