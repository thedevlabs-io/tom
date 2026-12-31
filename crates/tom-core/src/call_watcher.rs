use std::collections::{HashMap, HashSet};

/// What an app does with sound right now.
#[derive(Clone, Copy, Debug)]
pub struct Activity {
    pub app: u32,
    pub uses_microphone: bool,
    pub plays_sound: bool,
}

/// Dictation apps also do both at once, but not for this long.
const SHORTEST_CALL: f64 = 30.0;
const LONGEST_BREAK: f64 = 30.0;

/// Notices the end of a call, from which apps use the microphone and play sound.
#[derive(Default)]
pub struct CallWatcher {
    doing_both_since: HashMap<u32, f64>,
    call_apps: HashSet<u32>,
    quiet_since: Option<f64>,
}

impl CallWatcher {
    /// Whether every app that was in a call has been quiet for a while. Someone on mute still hears the others, so muting
    /// doesn't count.
    pub fn has_call_ended(&mut self, activities: &[Activity], time: f64) -> bool {
        for activity in activities {
            if !(activity.uses_microphone && activity.plays_sound) {
                self.doing_both_since.remove(&activity.app);
                continue;
            }
            let start = *self.doing_both_since.entry(activity.app).or_insert(time);
            if time - start >= SHORTEST_CALL {
                self.call_apps.insert(activity.app);
            }
        }
        if self.call_apps.is_empty() || activities.iter().any(|&activity| self.is_in_call(activity)) {
            self.quiet_since = None;
            return false;
        }
        time - *self.quiet_since.get_or_insert(time) >= LONGEST_BREAK
    }

    /// The call may have moved to another app, which counts from its first moment.
    fn is_in_call(&self, activity: Activity) -> bool {
        let (listens, plays) = (activity.uses_microphone, activity.plays_sound);
        listens && plays || self.call_apps.contains(&activity.app) && (listens || plays)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALL: Activity = Activity { app: 1, uses_microphone: true, plays_sound: true };
    const MUTED: Activity = Activity { app: 1, uses_microphone: false, plays_sound: true };
    const MUSIC: Activity = Activity { app: 2, uses_microphone: false, plays_sound: true };
    const OTHER_CALL: Activity = Activity { app: 3, uses_microphone: true, plays_sound: true };

    /// Asks every five seconds.
    fn has_ended(watcher: &mut CallWatcher, activities: &[Activity], from: u32, to: u32) -> bool {
        (from..to).step_by(5).any(|time| watcher.has_call_ended(activities, f64::from(time)))
    }

    #[test]
    fn notices_when_the_call_ends() {
        let mut watcher = CallWatcher::default();
        assert!(!has_ended(&mut watcher, &[CALL, MUSIC], 0, 60));
        assert!(!has_ended(&mut watcher, &[MUTED, MUSIC], 60, 200));
        assert_eq!([200.0, 225.0, 230.0].map(|time| watcher.has_call_ended(&[MUSIC], time)), [false, false, true]);
    }

    #[test]
    fn follows_a_call_to_another_app() {
        let mut watcher = CallWatcher::default();
        assert!(!has_ended(&mut watcher, &[CALL], 0, 60));
        assert!(!has_ended(&mut watcher, &[], 60, 80));
        assert!(!has_ended(&mut watcher, &[OTHER_CALL], 80, 200));
    }

    #[test]
    fn does_not_take_a_dictation_for_a_call() {
        let mut watcher = CallWatcher::default();
        assert!(!has_ended(&mut watcher, &[CALL], 0, 20));
        assert!(!has_ended(&mut watcher, &[], 20, 200));
    }
}
