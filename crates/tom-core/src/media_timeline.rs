//! Puts the sound of a file where a player has it. Files begin with silence that nobody hears, leave something out, or have been
//! cut and joined without changing the sound itself.

/// Some files round their times, and encoders work in blocks. A shorter gap or overlap than this isn't one. In seconds.
const SHORTEST_GAP: f64 = 0.02;
/// The times of a damaged file can be anything. Beyond these limits, they are wrong. In seconds.
const LONGEST_GAP: f64 = 24.0 * 3600.0;
const LONGEST_OVERLAP: f64 = 1.0;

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
    /// How much later than they should be the times of the file are at the moment.
    mistake: f64,
    /// Until where the track has been read, in seconds after the beginning.
    end: f64,
    /// How many samples came before.
    position: u64,
}

impl MediaTimeline {
    pub fn new(rate: u32, mut edits: Vec<Edit>) -> Self {
        edits.retain(|edit| edit.start < LONGEST_GAP);
        // The sound comes in the order of the track, so it can't follow any others.
        if !edits.is_sorted_by(|edit, next| edit.to <= next.from + SHORTEST_GAP) {
            edits.truncate(1);
        }
        match edits.last_mut() {
            // A file that is still being written doesn't know its length, and a little too much does no harm.
            Some(last) => last.to = f64::INFINITY,
            None => edits.push(Edit::without_beginning(0.0)),
        }
        Self { rate: rate.into(), edits, beginning: f64::INFINITY, mistake: 0.0, end: 0.0, position: 0 }
    }

    /// How long it is until now, in seconds.
    pub fn length(&self) -> f64 {
        self.position as f64 / self.rate
    }

    /// The file has something at this moment, maybe a picture. Players begin with whatever comes first.
    pub fn notice(&mut self, moment: f64) {
        if self.position == 0 {
            self.beginning = self.beginning.min(moment.max(0.0));
        }
    }

    /// Takes the samples that begin at this moment of the file. Returns what is heard of them, after the silence that is missing
    /// before. What overlaps with the sound before is left out.
    pub fn add(&mut self, moment: f64, samples: &[f32]) -> Vec<Piece> {
        let begin = self.place(moment);
        self.end = begin + samples.len() as f64 / self.rate;
        let sample_at = |time: f64| ((time * self.rate).round() as usize).min(samples.len());
        let mut pieces = Vec::new();
        for edit in &self.edits {
            let (from, to) = (edit.from.max(begin), edit.to.min(self.end));
            if from >= to {
                continue;
            }
            let heard = &samples[sample_at(from - begin)..sample_at(to - begin)];
            let position = ((edit.start + from - edit.from) * self.rate).round() as i64;
            let gap = position - self.position as i64;
            // At the beginning, nothing has been rounded yet.
            let is_exact = self.position == 0 || gap.unsigned_abs() as f64 > SHORTEST_GAP * self.rate;
            let (silence, overlap) = if is_exact { (gap.max(0), gap.min(0)) } else { (0, 0) };
            if silence > 0 {
                pieces.push(Piece::Silence(silence as u64));
            }
            let heard = heard.get(overlap.unsigned_abs() as usize..).unwrap_or_default();
            if !heard.is_empty() {
                pieces.push(Piece::Sound(heard.to_vec()));
            }
            self.position += silence as u64 + heard.len() as u64;
        }
        pieces
    }

    /// How long after the beginning this moment is. With a wrong time, nobody knows that. So it comes right after what was read
    /// before, and so does everything that follows, until the times are right again.
    fn place(&mut self, moment: f64) -> f64 {
        self.notice(moment);
        let time = moment - self.beginning;
        let is_possible = |time: f64| (-LONGEST_OVERLAP..LONGEST_GAP).contains(&(time - self.end));
        if is_possible(time) {
            self.mistake = 0.0;
            time
        } else if is_possible(time - self.mistake) {
            time - self.mistake
        } else {
            self.mistake = time - self.end;
            self.end
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1000;

    /// Adds parts of 100 samples that begin at these moments. Each sample is the number of its part. Returns how often every
    /// number comes, and 0 for silence.
    fn heard(edits: &[Edit], moments: &[f64]) -> Vec<(usize, u64)> {
        let mut timeline = MediaTimeline::new(RATE, edits.to_vec());
        let mut heard = Vec::new();
        for (index, &moment) in moments.iter().enumerate() {
            for piece in timeline.add(moment, &[(index + 1) as f32; 100]) {
                heard.push(match piece {
                    Piece::Silence(length) => (0, length),
                    Piece::Sound(samples) => (samples[0] as usize, samples.len() as u64),
                });
            }
        }
        let length = heard.iter().map(|(_, length)| length).sum::<u64>() as f64 / f64::from(RATE);
        assert!((length - timeline.length()).abs() < 1e-9, "{length}");
        heard
    }

    #[test]
    fn leaves_out_the_beginning_that_players_leave_out() {
        assert_eq!(heard(&[Edit::without_beginning(0.130)], &[0.0, 0.1, 0.2]), [(2, 70), (3, 100)]);
        // Some files say it with a time before the start.
        assert_eq!(heard(&[], &[-0.130, -0.030, 0.070]), [(2, 70), (3, 100)]);
        // Sound that comes later than the picture.
        let late = Edit { from: 0.050, to: f64::INFINITY, start: 0.5 };
        assert_eq!(heard(&[late], &[0.0, 0.1]), [(0, 500), (1, 50), (2, 100)]);
    }

    #[test]
    fn fills_gaps_and_leaves_out_overlaps() {
        // A part is missing, and another one comes 60 ms too early.
        assert_eq!(heard(&[], &[0.0, 0.3, 0.34]), [(1, 100), (0, 200), (2, 100), (3, 40)]);
        // Rounded times change nothing, as long as they don't add up.
        assert_eq!(heard(&[], &[0.0, 0.11, 0.19, 0.3]), [(1, 100), (2, 100), (3, 100), (4, 100)]);
        assert_eq!(heard(&[], &[0.0, 0.085, 0.17]), [(1, 100), (2, 100), (3, 70)]);
    }

    #[test]
    fn follows_cuts() {
        let (first, second) =
            (Edit { from: 0.050, to: 0.150, start: 0.0 }, Edit { from: 0.320, to: 0.450, start: 0.1 });
        let moments = [0.0, 0.1, 0.2, 0.3, 0.4];
        assert_eq!(heard(&[first, second], &moments), [(1, 50), (2, 50), (4, 80), (5, 100)]);
        // They touch, except for a rounding error.
        let next = Edit { from: 0.149, to: 0.450, start: 0.1 };
        let sound = heard(&[first, next], &moments);
        assert_eq!(sound, [(1, 50), (2, 50), (2, 51), (3, 100), (4, 100), (5, 100)]);
        // Nobody can hear the end before the beginning.
        let swapped = [Edit { start: 0.0, ..second }, Edit { start: 0.130, ..first }];
        assert_eq!(heard(&swapped, &moments), [(4, 80), (5, 100)]);
    }

    #[test]
    fn begins_with_whatever_comes_first() {
        let mut timeline = MediaTimeline::new(RATE, Vec::new());
        timeline.notice(10_800.3);
        timeline.notice(10_800.2);
        assert_eq!(timeline.add(10_800.25, &[1.0; 100]), [Piece::Silence(50), Piece::Sound(vec![1.0; 100])]);
        assert_eq!(heard(&[], &[7.0, 7.1]), [(1, 100), (2, 100)]);
    }

    #[test]
    fn loses_nothing_when_the_times_are_wrong() {
        let all = [(1, 100), (2, 100), (3, 100), (4, 100)];
        assert_eq!(heard(&[], &[0.0, 1e18, 0.2, 0.3]), all);
        // They begin again in the middle.
        assert_eq!(heard(&[], &[60.0, 60.1, 0.0, 0.1]), all);
        // Two of them are wrong.
        let gap = [(1, 100), (0, 1900), (2, 100), (3, 100), (4, 100), (5, 100)];
        assert_eq!(heard(&[], &[0.0, 2.0, 0.5, 0.6, 2.3]), gap);
        let impossible = Edit { from: 0.0, to: f64::INFINITY, start: 1e18 };
        assert_eq!(heard(&[impossible], &[0.0, 0.1, 0.2, 0.3]), all);
    }
}
