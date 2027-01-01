//! The index of a video in an MP4 or MOV file. The library that reads the sound also reads every picture, and a film from a
//! camera has gigabytes of them. It also doesn't know where the sound begins: most encoders put some silence before it, and
//! players leave that out.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Range;

use symphonia::core::io::MediaSource;
use tom_core::media_timeline::Edit;

/// Where an edit begins in the track if it shows nothing of it.
const NOTHING: i64 = -1;
/// More than any of the small entries that count here.
const MOST_BYTES: u64 = 1 << 16;

/// What the index says about the sound.
#[derive(Default)]
pub struct VideoIndex {
    sound: Vec<SoundTrack>,
    /// Where the other tracks say that they are tracks.
    others: Vec<u64>,
    /// How long the file should be, and how long it is. A download or a recording that stopped early is shorter.
    length: u64,
    real_length: u64,
}

struct SoundTrack {
    id: u32,
    edits: Vec<Edit>,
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
        let complete = entries(file, &whole)?;
        let rest = complete.last().map_or(0, |part| part.content.end)..whole.end;
        let stopped = entry_at(file, &rest)?.filter(|part| part.kind == *b"mdat");
        let length = stopped.map_or(whole.end, |part| part.content.end);
        let mut index = Self { length, real_length: whole.end, ..Self::default() };
        let Some(movie) = complete.into_iter().find(|part| part.kind == *b"moov") else { return Ok(index) };
        let ticks = entry(file, &movie.content, *b"mvhd")?.map(|header| ticks(file, &header)).transpose()?;
        let parts = entries(file, &movie.content)?;
        // A file that is written in fragments, so that a crash doesn't damage it, names its tracks in every fragment.
        let has_fragments = parts.iter().any(|part| part.kind == *b"mvex");
        for track in parts.iter().filter(|part| part.kind == *b"trak") {
            match sound_track(file, track, ticks.unwrap_or(1.0))? {
                Some(mut sound) => {
                    // While such a file was being written, nobody knew its length yet.
                    if let Some(last) = sound.edits.last_mut().filter(|_| has_fragments) {
                        last.to = f64::INFINITY;
                    }
                    index.sound.push(sound);
                }
                None if has_fragments => {}
                None => index.others.push(track.kind_position),
            }
        }
        Ok(index)
    }

    pub fn has_only_pictures(&self) -> bool {
        self.sound.is_empty() && !self.others.is_empty()
    }

    pub fn is_cut_off(&self) -> bool {
        self.length > self.real_length
    }

    /// What players show of the track. Without any edits, that is all of it.
    pub fn edits(&self, track: u32) -> Vec<Edit> {
        self.sound.iter().find(|sound| sound.id == track).map_or_default(|sound| sound.edits.clone())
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
    let list = match entry(file, &track.content, *b"edts")? {
        Some(edits) => entry(file, &edits.content, *b"elst")?.map(|list| content(file, &list)).transpose()?,
        None => None,
    };
    let edits = edits(&list.unwrap_or_default(), movie_ticks, media_ticks.unwrap_or(1.0));
    let header = content(file, &header)?;
    Ok(number(&header, after_dates(&header), 4).map(|id| SoundTrack { id: id as u32, edits }))
}

/// Every edit says how long it is, and where it begins in the track. An empty one delays what comes after it.
fn edits(list: &[u8], movie_ticks: f64, media_ticks: f64) -> Vec<Edit> {
    let size = if list.first() == Some(&1) { 8 } else { 4 };
    let mut edits = Vec::new();
    let mut start = 0.0;
    for edit in list.get(8..).unwrap_or_default().chunks_exact(2 * size + 4) {
        let Some((length, from)) = number(edit, 0, size).zip(number(edit, size, size)) else { break };
        let length = length as f64 / movie_ticks;
        // It has a sign, in as many bytes as there are.
        let from = (from as i64) << (64 - 8 * size) >> (64 - 8 * size);
        if from != NOTHING {
            let from = from.max(0) as f64 / media_ticks;
            edits.push(Edit { from, to: from + length, start });
        }
        start += length;
    }
    // A file that isn't finished yet shows everything, and doesn't know how long that will be.
    if let [only] = &mut edits[..]
        && only.to <= only.from
    {
        only.to = f64::INFINITY;
    }
    edits.retain(|edit| edit.to > edit.from);
    edits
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

/// All that fit. Anything else isn't an index.
fn entries(file: &mut (impl Read + Seek), place: &Range<u64>) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    let mut start = place.start;
    while let Some(entry) = entry_at(file, &(start..place.end))?.filter(|entry| entry.content.end <= place.end) {
        start = entry.content.end;
        entries.push(entry);
    }
    Ok(entries)
}

/// Every entry begins with its size and its kind.
fn entry_at(file: &mut (impl Read + Seek), place: &Range<u64>) -> io::Result<Option<Entry>> {
    let start = place.start;
    file.seek(SeekFrom::Start(start))?;
    let mut header = Vec::new();
    file.take(16.min(place.end - start)).read_to_end(&mut header)?;
    let Some((size, kind)) = number(&header, 0, 4).zip(header.get(4..8)) else { return Ok(None) };
    let (header_size, size) = match size {
        0 => (8, place.end - start),
        1 => (16, number(&header, 8, 8).unwrap_or(0)),
        size => (8, size),
    };
    let content = start + header_size..start.saturating_add(size);
    let kind = [kind[0], kind[1], kind[2], kind[3]];
    Ok((size >= header_size).then_some(Entry { kind, kind_position: start + 4, content }))
}

/// A file whose index only has the tracks with sound, so that nobody reads the others.
pub struct SoundOfVideo {
    file: File,
    position: u64,
    hidden: Vec<u64>,
    /// The library ignores all of the sound if it should be longer than the file. So it hears the length that there should be.
    length: u64,
}

impl SoundOfVideo {
    pub fn new(mut file: File, index: &VideoIndex) -> io::Result<Self> {
        file.rewind()?;
        Ok(Self { file, position: 0, hidden: index.others.clone(), length: index.length })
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
        self.position = self.file.seek(match place {
            SeekFrom::End(distance) => SeekFrom::Start(self.length.saturating_add_signed(distance)),
            place => place,
        })?;
        Ok(self.position)
    }
}

impl MediaSource for SoundOfVideo {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.length)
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
        // Half a second after the picture, and before that 1024 samples of silence.
        let [edit] = index.edits(sound.id)[..] else { panic!("there is one edit") };
        assert_eq!((edit.from, edit.start), (0.0, 0.5 - 1024.0 / 16_000.0));
        assert_eq!(index.edits(sound.id + 7), []);
        let &[hidden] = &index.others[..] else { panic!("there is one track with pictures") };
        assert_eq!(&VIDEO[hidden as usize..hidden as usize + 4], b"trak");
    }

    #[test]
    fn reads_cuts_in_both_versions() {
        // Nothing for 1 s, 2 s from the third second on, and 5 s from the tenth on.
        let list = [(1000, None), (2000, Some(3000)), (5000, Some(10_000))];
        let (mut short, mut long) = (vec![0, 0, 0, 0, 0, 0, 0, 3], vec![1, 0, 0, 0, 0, 0, 0, 3]);
        for (length, from) in list {
            short.extend([u32::to_be_bytes(length), from.map_or([0xFF; 4], u32::to_be_bytes), [0, 1, 0, 0]].concat());
            long.extend(u64::from(length).to_be_bytes());
            long.extend(from.map_or([0xFF; 8], |from| u64::from(from).to_be_bytes()));
            long.extend([0, 1, 0, 0]);
        }
        let expected = [Edit { from: 3.0, to: 5.0, start: 1.0 }, Edit { from: 10.0, to: 15.0, start: 3.0 }];
        assert_eq!(edits(&short, 1000.0, 1000.0), expected);
        assert_eq!(edits(&long, 1000.0, 1000.0), expected);
        // Without a length, and from before the start.
        let odd = [0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0, 0, 1, 0, 0];
        assert_eq!(edits(&odd, 1000.0, 1000.0), [Edit::without_beginning(0.0)]);
        // The first one has no length, and there are others.
        short[8..16].fill(0);
        let expected = [Edit { from: 3.0, to: 5.0, start: 0.0 }, Edit { from: 10.0, to: 15.0, start: 2.0 }];
        assert_eq!(edits(&short, 1000.0, 1000.0), expected);
    }

    #[test]
    fn finds_nothing_in_other_files() {
        for file in [&b""[..], b"RIFF\x24\0\0\0WAVEfmt ", &VIDEO[..VIDEO.len() / 2], &[0; 64], &[0xFF; 64]] {
            let index = VideoIndex::read(&mut Cursor::new(file)).unwrap();
            assert!(index.sound.is_empty() && index.others.is_empty());
        }
    }

    #[test]
    fn knows_how_long_the_file_should_be() {
        let length = |file: &[u8]| {
            let index = VideoIndex::read(&mut Cursor::new(file)).unwrap();
            (index.length, index.is_cut_off())
        };
        assert_eq!(length(VIDEO), (VIDEO.len() as u64, false));
        // Everything before the index, and then half of it.
        let sound_end = 2681;
        assert_eq!(length(&VIDEO[..1000]), (sound_end, true));
        assert_eq!(length(&VIDEO[..3000]), (3000, false));
        assert_eq!(length(b"RIFF\x24\0\0\0WAVEfmt "), (16, false));
    }
}
