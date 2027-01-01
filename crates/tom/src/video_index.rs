//! The index of a video in an MP4 or MOV file. The library that reads the sound also reads every picture, and a film from a
//! camera has gigabytes of them. It also doesn't know where the sound begins: most encoders put some silence before it, and
//! players leave that out.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Range;

use symphonia::core::io::MediaSource;

/// More than any of the small entries that count here.
const MOST_BYTES: u64 = 1 << 16;

/// What the index says about the sound.
#[derive(Default)]
pub struct VideoIndex {
    sound: Vec<SoundTrack>,
    /// Where the other tracks say that they are tracks.
    others: Vec<u64>,
}

struct SoundTrack {
    id: u32,
    start: Option<f64>,
}

/// An entry of the index.
struct Entry {
    kind: [u8; 4],
    /// Where its kind is written.
    kind_position: u64,
    content: Range<u64>,
}

impl VideoIndex {
    /// Any other file has an empty index.
    pub fn read(file: &mut (impl Read + Seek)) -> io::Result<Self> {
        let whole = 0..file.seek(SeekFrom::End(0))?;
        let mut index = Self::default();
        let Some(movie) = entry(file, &whole, *b"moov")? else { return Ok(index) };
        let ticks = entry(file, &movie.content, *b"mvhd")?.map(|header| ticks(file, &header)).transpose()?;
        let parts = entries(file, &movie.content)?;
        // A file that is written in fragments, so that a crash doesn't damage it, names its tracks in every fragment.
        let has_fragments = parts.iter().any(|part| part.kind == *b"mvex");
        for track in parts.iter().filter(|part| part.kind == *b"trak") {
            match sound_track(file, track, ticks.unwrap_or(1.0))? {
                Some(sound) => index.sound.push(sound),
                None if has_fragments => {}
                None => index.others.push(track.kind_position),
            }
        }
        Ok(index)
    }

    pub fn has_only_pictures(&self) -> bool {
        self.sound.is_empty() && !self.others.is_empty()
    }

    /// When the first sound in the file is heard, in seconds, if the index says so. What is before 0 isn't heard at all.
    pub fn start_of_sound(&self, track: u32) -> Option<f64> {
        self.sound.iter().find(|sound| sound.id == track)?.start
    }
}

fn sound_track(file: &mut (impl Read + Seek), track: &Entry, movie_ticks: f64) -> io::Result<Option<SoundTrack>> {
    let (Some(header), Some(media)) = (entry(file, &track.content, *b"tkhd")?, entry(file, &track.content, *b"mdia")?)
    else {
        return Ok(None);
    };
    let Some(handler) = entry(file, &media.content, *b"hdlr")? else { return Ok(None) };
    if content(file, &handler)?.get(8..12) != Some(b"soun") {
        return Ok(None);
    }
    let media_ticks = entry(file, &media.content, *b"mdhd")?.map(|header| ticks(file, &header)).transpose()?;
    let edits = match entry(file, &track.content, *b"edts")? {
        Some(edits) => entry(file, &edits.content, *b"elst")?.map(|list| content(file, &list)).transpose()?,
        None => None,
    };
    let start = start(&edits.unwrap_or_default(), movie_ticks, media_ticks.unwrap_or(1.0));
    let header = content(file, &header)?;
    Ok(number(&header, after_dates(&header), 4).map(|id| SoundTrack { id: id as u32, start }))
}

/// The list of edits says what players show. Empty ones come first and delay the sound, and the next one says where in the sound
/// it begins.
fn start(edits: &[u8], movie_ticks: f64, media_ticks: f64) -> Option<f64> {
    let size = if edits.first() == Some(&1) { 8 } else { 4 };
    let mut delay = 0.0;
    for edit in edits.get(8..)?.chunks_exact(2 * size + 4) {
        let (duration, media_start) = (number(edit, 0, size)?, number(edit, size, size)?);
        // Minus one, in as many bytes as there are.
        if media_start != u64::MAX >> (64 - 8 * size) {
            return Some(delay - media_start as f64 / media_ticks);
        }
        delay += duration as f64 / movie_ticks;
    }
    None
}

/// How many parts a second has, which both kinds of headers say after their dates.
fn ticks(file: &mut (impl Read + Seek), header: &Entry) -> io::Result<f64> {
    let header = content(file, header)?;
    Ok(number(&header, after_dates(&header), 4).map_or(1.0, |ticks| ticks.max(1) as f64))
}

/// Newer versions of a header have longer dates.
fn after_dates(header: &[u8]) -> usize {
    if header.first() == Some(&1) { 20 } else { 12 }
}

fn number(bytes: &[u8], start: usize, size: usize) -> Option<u64> {
    Some(bytes.get(start..start + size)?.iter().fold(0, |number, &byte| number << 8 | u64::from(byte)))
}

fn content(file: &mut (impl Read + Seek), entry: &Entry) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(entry.content.start))?;
    let mut content = Vec::new();
    file.take((entry.content.end - entry.content.start).min(MOST_BYTES)).read_to_end(&mut content)?;
    Ok(content)
}

fn entry(file: &mut (impl Read + Seek), place: &Range<u64>, kind: [u8; 4]) -> io::Result<Option<Entry>> {
    Ok(entries(file, place)?.into_iter().find(|entry| entry.kind == kind))
}

/// Every entry begins with its size and its kind. What doesn't fit isn't an index.
fn entries(file: &mut (impl Read + Seek), place: &Range<u64>) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    let mut start = place.start;
    while start + 8 <= place.end {
        file.seek(SeekFrom::Start(start))?;
        let mut header = Vec::new();
        file.take(16).read_to_end(&mut header)?;
        let (Some(size), Some(Ok(kind))) = (number(&header, 0, 4), header.get(4..8).map(TryInto::try_into)) else {
            break;
        };
        let (header_size, size) = match size {
            0 => (8, place.end - start),
            1 => (16, number(&header, 8, 8).unwrap_or(0)),
            size => (8, size),
        };
        if size < header_size || size > place.end - start {
            break;
        }
        entries.push(Entry { kind, kind_position: start + 4, content: start + header_size..start + size });
        start += size;
    }
    Ok(entries)
}

/// A file whose index only has the tracks with sound, so that nobody reads the others.
pub struct SoundOfVideo {
    file: File,
    position: u64,
    hidden: Vec<u64>,
}

impl SoundOfVideo {
    pub fn new(mut file: File, index: &VideoIndex) -> io::Result<Self> {
        file.rewind()?;
        Ok(Self { file, position: 0, hidden: index.others.clone() })
    }
}

impl Read for SoundOfVideo {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let length = self.file.read(buffer)?;
        for &hidden in &self.hidden {
            // Readers skip an entry of this kind.
            for (place, letter) in (hidden..).zip(*b"free") {
                let index = place.checked_sub(self.position).and_then(|index| usize::try_from(index).ok());
                if let Some(byte) = index.and_then(|index| buffer[..length].get_mut(index)) {
                    *byte = letter;
                }
            }
        }
        self.position += length as u64;
        Ok(length)
    }
}

impl Seek for SoundOfVideo {
    fn seek(&mut self, place: SeekFrom) -> io::Result<u64> {
        self.position = self.file.seek(place)?;
        Ok(self.position)
    }
}

impl MediaSource for SoundOfVideo {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        self.file.metadata().ok().map(|file| file.len())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    const VIDEO: &[u8] = include_bytes!("../tests/sounds/video.mp4");

    #[test]
    fn finds_the_sound_and_hides_the_rest() {
        let index = VideoIndex::read(&mut Cursor::new(VIDEO)).unwrap();
        let [sound] = &index.sound[..] else { panic!("there is one track with sound") };
        // Half a second after the picture, without 1024 samples of silence.
        assert!((index.start_of_sound(sound.id).unwrap() - (0.5 - 1024.0 / 16_000.0)).abs() < 0.001);
        assert_eq!(index.start_of_sound(sound.id + 7), None);
        let &[hidden] = &index.others[..] else { panic!("there is one track with pictures") };
        assert_eq!(&VIDEO[hidden as usize..hidden as usize + 4], b"trak");
    }

    #[test]
    fn finds_nothing_in_other_files() {
        for file in [&b""[..], b"RIFF\x24\0\0\0WAVEfmt ", &VIDEO[..VIDEO.len() / 2], &[0; 64], &[0xFF; 64]] {
            let index = VideoIndex::read(&mut Cursor::new(file)).unwrap();
            assert!(index.sound.is_empty() && index.others.is_empty());
        }
    }
}
