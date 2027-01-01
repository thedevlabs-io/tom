//! Puts the sound of a file where a player has it. Files begin with silence that nobody hears, leave something out, or have been
//! cut and joined without changing the sound itself.

use std::collections::VecDeque;

/// Some files round their times. A shorter gap or overlap than this isn't one. In seconds.
const SHORTEST_GAP: f64 = 0.005;
/// Many recorders note down a clock that is early one time and late the next, and some give several packets the same time. So a gap
/// or an overlap only counts if the sound stays later or earlier for so long. In seconds.
const LASTING: f64 = 3.0;
/// Less is left at the end of a file. With even less than this, the sound stays as it is, or the last word could lose its end.
const LASTING_AT_END: f64 = 0.5;
/// The length of an edit can be rounded to that of a picture. In seconds.
const LONGEST_ROUNDING: f64 = 0.05;
/// The times of a damaged file can be anything. Beyond these limits, they are wrong. In seconds.
const LONGEST_OVERLAP: f64 = 1.0;
const LONGEST_SILENCE: f64 = 24.0 * 3600.0;

/// A part of a track that players show. All times are in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edit {
    /// Where it begins and ends in the track.
    pub from: f64,
    pub to: f64,
    /// When players show it.
    pub start: f64,
}

impl Edit {
    /// The whole track, without this much silence at its beginning.
    pub fn without_beginning(silence: f64) -> Self {
        Self { from: silence, to: f64::INFINITY, start: 0.0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    /// So many samples.
    Silence(u64),
    Sound(Vec<f32>),
}

pub struct MediaTimeline {
    /// How many samples a second has.
    rate: f64,
    /// In the order of the track.
    edits: Vec<Edit>,
    /// What the file calls the beginning. One that was cut out of a longer recording can keep its old times.
    beginning: f64,
    /// What has been read but not placed yet, each with the delay that the file wants for it.
    waiting: VecDeque<(f64, Vec<f32>)>,
    /// How long all sound is that has been read, and all that has been placed. In seconds.
    read: f64,
    placed: f64,
    /// How much later than without any gaps the sound comes now, in seconds.
    delay: Option<f64>,
    /// How many samples came before.
    position: u64,
}

impl MediaTimeline {
    /// Returns nothing if players show parts of the track in another order. The sound can only be read in one.
    pub fn new(rate: u32, mut edits: Vec<Edit>) -> Option<Self> {
        edits.retain(|edit| edit.start < LONGEST_SILENCE);
        if edits.is_empty() {
            edits.push(Edit::without_beginning(0.0));
        }
        let is_in_order = edits.is_sorted_by(|edit, next| edit.to <= next.from + LONGEST_ROUNDING);
        is_in_order.then(|| Self {
            rate: rate.into(),
            edits,
            beginning: f64::INFINITY,
            waiting: VecDeque::new(),
            read: 0.0,
            placed: 0.0,
            delay: None,
            position: 0,
        })
    }

    /// How long it is until now, in seconds.
    pub fn length(&self) -> f64 {
        self.position as f64 / self.rate
    }

    /// The file has something at this moment, maybe a picture. Players begin with whatever comes first.
    pub fn notice(&mut self, moment: f64) {
        if self.read == 0.0 {
            self.beginning = self.beginning.min(moment.max(0.0));
        }
    }

    /// Takes the samples that begin at this moment of the file. Returns what has found its place by now, with silence where something
    /// is missing. What overlaps with the sound before is left out.
    pub fn add(&mut self, moment: f64, samples: Vec<f32>) -> Vec<Piece> {
        self.notice(moment);
        let (delay, length) = (moment - self.read, samples.len() as f64 / self.rate);
        // Uncompressed sound can come one sample at a time.
        let is_same = |before: &f64| (delay - before).abs() * self.rate < 0.5;
        let is_short = |samples: &Vec<f32>| samples.len() as f64 / self.rate < SHORTEST_GAP;
        match self.waiting.back_mut().filter(|(before, waiting)| is_same(before) && is_short(waiting)) {
            Some((_, waiting)) => waiting.extend(samples),
            None => self.waiting.push_back((delay, samples)),
        }
        self.read += length;
        let mut pieces = Vec::new();
        while self.read - self.placed > LASTING && !self.waiting.is_empty() {
            pieces.extend(self.place_next());
        }
        pieces
    }

    /// Returns what is left after the last samples.
    pub fn finish(&mut self) -> Vec<Piece> {
        let mut pieces = Vec::new();
        while !self.waiting.is_empty() {
            pieces.extend(self.place_next());
        }
        pieces
    }

    fn place_next(&mut self) -> Vec<Piece> {
        let delay = self.next_delay();
        self.delay = Some(delay);
        let Some((_, samples)) = self.waiting.pop_front() else { return Vec::new() };
        let begin = self.placed + delay;
        self.placed += samples.len() as f64 / self.rate;
        self.cut(begin, &samples)
    }

    /// It only changes if everything that waits is later or earlier. Nobody knows when something with a wrong time was, so that comes
    /// right after the sound before.
    fn next_delay(&self) -> f64 {
        let wanted = || self.waiting.iter().map(|(moment, _)| moment - self.beginning);
        let (earliest, latest) = (wanted().fold(f64::INFINITY, f64::min), wanted().fold(f64::NEG_INFINITY, f64::max));
        let before = self.delay.unwrap_or(0.0);
        if self.delay.is_some() && self.read - self.placed < LASTING_AT_END {
            return before;
        }
        let now = self.delay.or_else(|| wanted().next()).unwrap_or(0.0);
        let is_right = (earliest - SHORTEST_GAP..=latest + SHORTEST_GAP).contains(&now);
        let delay = if is_right { now } else { now.clamp(earliest, latest) };
        if delay - before > -LONGEST_OVERLAP && delay < LONGEST_SILENCE { delay } else { before }
    }

    /// Follows the edits with samples that begin at this moment of the track.
    fn cut(&mut self, begin: f64, samples: &[f32]) -> Vec<Piece> {
        let end = begin + samples.len() as f64 / self.rate;
        let sample_at = |time: f64| ((time * self.rate).round() as usize).min(samples.len());
        let mut pieces = Vec::new();
        for edit in &self.edits {
            let (from, to) = (edit.from.max(begin), edit.to.min(end));
            if from >= to {
                continue;
            }
            let heard = &samples[sample_at(from - begin)..sample_at(to - begin)];
            let position = ((edit.start + from - edit.from) * self.rate).round() as i64;
            // Rounding can be one sample off.
            let gap = Some(position - self.position as i64).filter(|gap| gap.abs() > 1).unwrap_or(0);
            if gap > 0 {
                pieces.push(Piece::Silence(gap.unsigned_abs()));
            }
            let heard = heard.get(gap.min(0).unsigned_abs() as usize..).unwrap_or_default();
            if !heard.is_empty() {
                pieces.push(Piece::Sound(heard.to_vec()));
            }
            self.position += gap.max(0).unsigned_abs() + heard.len() as u64;
        }
        pieces
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1000;

    /// Adds packets of 100 samples that begin at these moments. Returns which of them are heard, each with how many of its samples, and
    /// 0 for silence. Packets that are heard as a whole, one after the other, are only counted.
    fn heard(edits: &[Edit], moments: &[f64]) -> Vec<(usize, u64)> {
        let mut timeline = MediaTimeline::new(RATE, edits.to_vec()).unwrap();
        let mut pieces = Vec::new();
        for (index, &moment) in moments.iter().enumerate() {
            pieces.extend(timeline.add(moment, vec![(index + 1) as f32; 100]));
        }
        pieces.extend(timeline.finish());
        let mut heard: Vec<(usize, u64)> = Vec::new();
        for piece in pieces {
            let (number, length) = match piece {
                Piece::Silence(length) => (0, length),
                Piece::Sound(samples) => (samples[0] as usize, samples.len() as u64),
            };
            match heard.last_mut() {
                Some(last) if number > 0 && length == 100 && last.0 > 0 && last.1 % 100 == 0 => last.1 += 100,
                _ => heard.push((number, length)),
            }
        }
        let length = heard.iter().map(|(_, length)| length).sum::<u64>() as f64 / f64::from(RATE);
        assert!((length - timeline.length()).abs() < 1e-9, "{length}");
        heard
    }

    /// The moments of so many packets, one right after the other.
    fn even(start: f64, count: usize) -> impl Iterator<Item = f64> {
        (0..count).map(move |index| start + index as f64 / 10.0)
    }

    fn moments(parts: &[(f64, usize)]) -> Vec<f64> {
        parts.iter().flat_map(|&(start, count)| even(start, count)).collect()
    }

    #[test]
    fn leaves_out_the_beginning_that_players_leave_out() {
        let sound = moments(&[(0.0, 50)]);
        assert_eq!(heard(&[Edit::without_beginning(0.130)], &sound), [(2, 70), (3, 4800)]);
        // Some files say it with a time before the start.
        assert_eq!(heard(&[], &moments(&[(-0.130, 50)])), [(2, 70), (3, 4800)]);
        // Sound that comes later than the picture.
        let late = Edit { from: 0.050, to: f64::INFINITY, start: 0.5 };
        assert_eq!(heard(&[late], &sound), [(0, 500), (1, 50), (2, 4900)]);
    }

    #[test]
    fn fills_gaps_and_leaves_out_overlaps() {
        // A part is missing, and later another one begins 60 ms too early.
        assert_eq!(heard(&[], &moments(&[(0.0, 50), (5.2, 50)])), [(1, 5000), (0, 200), (51, 5000)]);
        assert_eq!(heard(&[], &moments(&[(0.0, 50), (4.94, 50)])), [(1, 5000), (51, 40), (52, 4900)]);
        // It can be longer than a packet.
        assert_eq!(heard(&[], &moments(&[(0.0, 50), (4.85, 50)])), [(1, 5000), (52, 50), (53, 4800)]);
        // At the end of the file, half a second has to be enough.
        assert_eq!(heard(&[], &moments(&[(0.0, 50), (5.2, 6)])), [(1, 5000), (0, 200), (51, 600)]);
        assert_eq!(heard(&[], &moments(&[(0.0, 50), (4.8, 2)])), [(1, 5200)]);
        // Each of these is too short, but they add up.
        let clips: Vec<(f64, usize)> = (0..4).map(|clip| (4.996 * f64::from(clip), 50)).collect();
        assert_eq!(heard(&[], &moments(&clips)), [(1, 10_000), (101, 92), (102, 9900)]);
    }

    #[test]
    fn leaves_sound_alone_when_only_the_clock_is_wrong() {
        let all = [(1, 10_000)];
        // Early one time, and late the next.
        let jitter: Vec<f64> =
            even(0.0, 100).enumerate().map(|(index, moment)| moment + [0.0, 0.07, -0.05][index % 3]).collect();
        assert_eq!(heard(&[], &jitter), all);
        // Eight packets with the same time.
        let laces: Vec<f64> = (0..100).map(|index| f64::from(index / 8 * 8) / 10.0).collect();
        assert_eq!(heard(&[], &laces), all);
        // The network stands still for two seconds, and then everything comes at once.
        let burst: Vec<f64> =
            even(0.0, 100).map(|moment| if (4.0..6.0).contains(&moment) { 6.0 } else { moment }).collect();
        assert_eq!(heard(&[], &burst), all);
    }

    #[test]
    fn takes_sound_one_sample_at_a_time() {
        let mut timeline = MediaTimeline::new(48_000, vec![Edit::without_beginning(0.5)]).unwrap();
        let mut length = 0;
        for index in 0..480_000 {
            let pieces = timeline.add(f64::from(index) / 48_000.0, vec![1.0]);
            assert!(timeline.waiting.len() < 1000);
            length += pieces.len();
        }
        timeline.finish();
        assert!((timeline.length() - 9.5).abs() < 1e-3 && length < 5000, "{length}");
    }

    #[test]
    fn follows_cuts() {
        let (first, second) =
            (Edit { from: 0.050, to: 0.150, start: 0.0 }, Edit { from: 0.320, to: 0.450, start: 0.1 });
        let sound = moments(&[(0.0, 5)]);
        assert_eq!(heard(&[first, second], &sound), [(1, 50), (2, 50), (4, 80), (5, 50)]);
        // They touch, except for a rounding error.
        let next = Edit { from: 0.149, to: 0.350, start: 0.1 };
        assert_eq!(heard(&[first, next], &sound), [(1, 50), (2, 50), (2, 51), (3, 100), (4, 50)]);
        // Nobody can hear the end before the beginning.
        assert!(MediaTimeline::new(RATE, vec![second, first]).is_none());
    }

    #[test]
    fn begins_with_whatever_comes_first() {
        let mut timeline = MediaTimeline::new(RATE, Vec::new()).unwrap();
        timeline.notice(10_800.3);
        timeline.notice(10_800.2);
        assert_eq!(timeline.add(10_800.25, vec![1.0; 100]), []);
        assert_eq!(timeline.finish(), [Piece::Silence(50), Piece::Sound(vec![1.0; 100])]);
        assert_eq!(heard(&[], &moments(&[(7.0, 50)])), [(1, 5000)]);
    }

    #[test]
    fn loses_nothing_when_the_times_are_wrong() {
        let all = [(1, 15_000)];
        assert_eq!(heard(&[], &moments(&[(0.0, 50), (1e18, 50), (10.0, 50)])), all);
        // They begin again in the middle, and right at the start.
        assert_eq!(heard(&[], &moments(&[(60.0, 50), (0.0, 100)])), all);
        assert_eq!(heard(&[], &moments(&[(60.0, 1), (0.0, 149)])), all);
        let impossible = Edit { from: 0.0, to: f64::INFINITY, start: 1e18 };
        assert_eq!(heard(&[impossible], &moments(&[(0.0, 150)])), all);
        // The clock runs ten thousand times too fast.
        let fast: Vec<f64> = even(0.0, 1000).map(|moment| 10_000.0 * moment).collect();
        let sound = heard(&[], &fast);
        assert!(sound.iter().filter(|(number, _)| *number == 0).map(|(_, length)| length).sum::<u64>() <= 86_400_000);
        assert_eq!(sound.iter().filter(|(number, _)| *number > 0).map(|(_, length)| length).sum::<u64>(), 100_000);
    }
}
