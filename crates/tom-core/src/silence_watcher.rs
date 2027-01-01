/// In seconds.
const LONGEST_SILENCE: f64 = 600.0;

/// Notices that nobody speaks any more, so that a forgotten meeting ends. All times are in seconds since it started.
#[derive(Default)]
pub struct SilenceWatcher {
    last_sign: f64,
    last_look: f64,
}

impl SilenceWatcher {
    /// To be asked every few seconds. `last_words` is when somebody spoke, as far as the model knows. `is_behind` says that it
    /// hasn't heard the newest sound yet. There may be speech in it, so that never counts as silence.
    pub fn is_quiet(&mut self, last_words: f64, is_behind: bool, now: f64) -> bool {
        let has_slept = now - self.last_look > LONGEST_SILENCE;
        self.last_look = now;
        self.last_sign = self.last_sign.max(if is_behind { now } else { last_words });
        has_slept || now - self.last_sign > LONGEST_SILENCE
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::*;

    const HOUR: f64 = 3600.0;

    /// When Tom ends a meeting of five hours. It looks every five seconds, unless the computer sleeps. The model needs `effort`
    /// seconds for each second of speech, and almost nothing for silence.
    fn end(effort: f64, speech: &[Range<f64>], sleep: &Range<f64>) -> Option<f64> {
        let (mut watcher, mut heard, mut last_words, mut is_busy_until) = (SilenceWatcher::default(), 0.0, 0.0, 0.0);
        let looks = (1..3600).map(|look| f64::from(look) * 5.0).filter(|now| !sleep.contains(now));
        for now in looks {
            while heard < now && is_busy_until < now {
                let is_speech = speech.iter().any(|speech| speech.contains(&heard)) && !sleep.contains(&heard);
                heard += 1.0;
                if is_speech {
                    last_words = heard;
                    is_busy_until = f64::max(is_busy_until, now - 5.0) + effort;
                }
            }
            if watcher.is_quiet(last_words, now - heard > 15.0, now) {
                return Some(now);
            }
        }
        None
    }

    #[test]
    fn ends_a_forgotten_meeting() {
        let never = 0.0..0.0;
        assert_eq!(end(0.1, &[], &never), Some(605.0));
        assert_eq!(end(0.1, &[0.0..HOUR], &never), Some(HOUR + 605.0));
        // The model still needs hours for what was said. Only then, the ten minutes begin.
        let late = end(3.0, &[0.0..HOUR], &never).unwrap();
        assert!((3.0 * HOUR + 590.0..3.0 * HOUR + 620.0).contains(&late), "{late}");
    }

    #[test]
    fn never_ends_while_somebody_speaks() {
        let never = 0.0..0.0;
        for effort in [0.1, 0.9, 1.5, 3.0, 20.0, 300.0] {
            assert_eq!(end(effort, &[0.0..5.0 * HOUR], &never), None, "{effort}");
            // A break, which a slow model hears about much later.
            assert_eq!(end(effort, &[0.0..HOUR, HOUR + 590.0..5.0 * HOUR], &never), None, "{effort}");
        }
        // These are still busy when the long break is over.
        for effort in [3.0, 20.0, 300.0] {
            assert_eq!(end(effort, &[0.0..HOUR, HOUR + 900.0..5.0 * HOUR], &never), None, "{effort}");
        }
    }

    #[test]
    fn ends_after_the_computer_slept() {
        for effort in [0.1, 20.0] {
            assert_eq!(end(effort, &[0.0..100.0], &(200.0..4.0 * HOUR)), Some(4.0 * HOUR));
            assert_eq!(end(effort, &[0.0..5.0 * HOUR], &(200.0..500.0)), None, "{effort}");
        }
    }
}
