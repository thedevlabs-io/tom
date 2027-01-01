//! Everything the computer plays, on systems that record each output on its own. An app may use another one than the system
//! has chosen: a call often goes to the headset, while the loudspeakers stay the usual output.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use tom_core::Failure;
use tom_core::piece_cutter::SAMPLE_RATE;

use crate::sound::SoundEvent;
use crate::system::outputs::{Outputs, Recording, record_output};

/// How often Tom looks for apps that play on another output. It misses what they play until then.
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(500);
/// One that plays nothing may deliver nothing. The others don't wait for it any longer.
const LONGEST_DELAY: Duration = Duration::from_millis(200);
/// The clocks of two devices differ a little, so over the hours one falls behind. This is as far as it gets.
const LARGEST_BACKLOG: usize = SAMPLE_RATE / 5;
/// Another app may have a device for itself. Tom doesn't ask for it all the time.
const TIME_BETWEEN_TRIES: Duration = Duration::from_secs(5);

/// Speakers, a headset or anything else that the system can play on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub id: String,
    /// Whether an app plays on it, or would if it hasn't chosen another one.
    pub is_used: bool,
    /// Whether programs that change the sound may pass it on to this one. An equaliser has an output of its own, and plays
    /// what it gets there on a device.
    pub is_device: bool,
}

enum Message {
    Heard { output: String, sound: Vec<f32> },
    Ended { output: String },
    Failed(Failure),
    Stop,
}

/// Everything the computer plays, being recorded as 16 kHz mono sound. Dropping it stops the recording.
pub struct SystemSound {
    messages: Sender<Message>,
}

impl SystemSound {
    /// Reports from another thread.
    pub fn start(on_event: impl Fn(SoundEvent) + Send + 'static) -> Self {
        let (sender, messages) = mpsc::channel();
        let (ended_sender, ended) = mpsc::channel();
        let recordings = sender.clone();
        // It can take seconds to start a recording. What the other outputs play meanwhile must not wait for that.
        thread::spawn(move || {
            if let Err(failure) = follow_outputs(&recordings, &ended) {
                drop(recordings.send(Message::Failed(failure)));
            }
        });
        thread::spawn(move || mix(&messages, &ended_sender, &on_event));
        Self { messages: sender }
    }
}

impl Drop for SystemSound {
    fn drop(&mut self) {
        // After a failure, nobody listens any more.
        drop(self.messages.send(Message::Stop));
    }
}

/// Records every output that is in use, until nobody can say any more which recordings have ended.
fn follow_outputs(sender: &Sender<Message>, ended: &Receiver<String>) -> Result<(), Failure> {
    let mut outputs = Outputs::new()?;
    let mut recordings = Recordings { sender: sender.clone(), running: HashMap::new(), refused: HashMap::new() };
    loop {
        recordings.follow(&outputs.now()?)?;
        let next_look = Instant::now() + TIME_BETWEEN_LOOKS;
        loop {
            match ended.recv_timeout(next_look.saturating_duration_since(Instant::now())) {
                // If it is still there, the next look starts again.
                Ok(output) => drop(recordings.running.remove(&output)),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        }
    }
}

/// Passes on what all outputs play together, until the recording stops.
fn mix(messages: &Receiver<Message>, ended: &Sender<String>, on_event: &impl Fn(SoundEvent)) {
    let mut mixer = Mixer::default();
    loop {
        match messages.recv_timeout(LONGEST_DELAY) {
            Ok(Message::Heard { output, sound }) => mixer.add(output, &sound, Instant::now()),
            Ok(Message::Ended { output }) => drop(ended.send(output)),
            Ok(Message::Failed(failure)) => return on_event(SoundEvent::Failed(failure.0)),
            Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        let sound = mixer.take(Instant::now());
        if !sound.is_empty() {
            on_event(SoundEvent::Sound(sound));
        }
    }
}

struct Recordings {
    sender: Sender<Message>,
    /// By the output that they record.
    running: HashMap<String, Recording>,
    /// Outputs that can't be recorded, and when Tom tried it.
    refused: HashMap<String, Instant>,
}

impl Recordings {
    /// Starts and stops recordings until there is one for each output to hear. Fails only if there is none.
    fn follow(&mut self, outputs: &[Output]) -> Result<(), Failure> {
        let wanted = outputs_to_hear(outputs, |output| self.record(output));
        self.running.retain(|output, _| wanted.contains(&output.as_str()));
        for output in wanted {
            self.record(output);
        }
        if self.running.is_empty() { Err(Failure::new("Tom can’t record the sound of other apps.")) } else { Ok(()) }
    }

    /// Returns whether the output is being recorded.
    fn record(&mut self, output: &str) -> bool {
        if self.running.contains_key(output) {
            return true;
        }
        if self.refused.get(output).is_some_and(|time| time.elapsed() < TIME_BETWEEN_TRIES) {
            return false;
        }
        let (sender, name) = (self.sender.clone(), output.to_owned());
        let recording = record_output(output, move |event| {
            let output = name.clone();
            drop(sender.send(match event {
                SoundEvent::Sound(sound) => Message::Heard { output, sound },
                SoundEvent::Interrupted | SoundEvent::Failed(_) => Message::Ended { output },
            }));
        });
        match recording {
            Ok(recording) => drop(self.running.insert(output.to_owned(), recording)),
            Err(_) => drop(self.refused.insert(output.to_owned(), Instant::now())),
        }
        self.running.contains_key(output)
    }
}

/// What an equaliser gets, it plays on a device, so Tom would hear it twice if it recorded both. Only if a device can't be
/// recorded, all other outputs count too: whatever has the device for itself may have got the sound there.
fn outputs_to_hear(outputs: &[Output], mut record: impl FnMut(&str) -> bool) -> Vec<&str> {
    let used = outputs.iter().filter(|output| output.is_used);
    let (mut devices, others): (Vec<&Output>, Vec<&Output>) = used.partition(|output| output.is_device);
    let are_devices_heard = devices.iter().filter(|device| !record(&device.id)).count() == 0;
    if devices.is_empty() || !are_devices_heard {
        devices.extend(others);
    }
    devices.into_iter().map(|output| output.id.as_str()).collect()
}

/// Adds up what several outputs play at the same time.
#[derive(Default)]
struct Mixer {
    outputs: HashMap<String, Heard>,
}

struct Heard {
    /// Sound that the others may still add something to.
    waiting: Vec<f32>,
    last: Instant,
}

impl Mixer {
    fn add(&mut self, output: String, sound: &[f32], now: Instant) {
        let heard = self.outputs.entry(output).or_insert_with(|| Heard { waiting: Vec::new(), last: now });
        heard.waiting.extend_from_slice(sound);
        heard.last = now;
    }

    /// The sound that is complete now.
    fn take(&mut self, now: Instant) -> Vec<f32> {
        let length = |heard: &Heard| heard.waiting.len();
        let active = self.outputs.values().filter(|heard| now - heard.last < LONGEST_DELAY);
        let longest = self.outputs.values().map(length).max().unwrap_or(0);
        let shortest = active.map(length).min().unwrap_or(longest);
        let complete = if longest - shortest > LARGEST_BACKLOG { longest } else { shortest };
        let mut mixed = vec![0.0; complete];
        for heard in self.outputs.values_mut() {
            let count = complete.min(heard.waiting.len());
            for (sum, sample) in mixed.iter_mut().zip(heard.waiting.drain(..count)) {
                *sum += sample;
            }
        }
        mixed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(id: &str, is_used: bool, is_device: bool) -> Output {
        Output { id: id.to_owned(), is_used, is_device }
    }

    #[test]
    fn hears_everything_once() {
        let heard = |outputs: [&Output; 3], refused: &str| {
            outputs_to_hear(&outputs.map(Clone::clone), |output| output != refused).join(" ")
        };
        let (speakers, headset) = (output("speakers", true, true), output("headset", true, true));
        let (television, equaliser) = (output("television", false, true), output("equaliser", true, false));
        assert_eq!(heard([&speakers, &headset, &television], ""), "speakers headset");
        assert_eq!(heard([&speakers, &equaliser, &television], ""), "speakers");
        assert_eq!(heard([&television, &equaliser, &television], ""), "equaliser");
        // The equaliser has the headset for itself.
        assert_eq!(heard([&speakers, &headset, &equaliser], "headset"), "speakers headset equaliser");
    }

    #[test]
    fn adds_up_what_plays_at_the_same_time() {
        let (mut mixer, now) = (Mixer::default(), Instant::now());
        let mut hear = |output: &str, sound: &[f32], time: Duration| {
            mixer.add(output.to_owned(), sound, now + time);
            mixer.take(now + time)
        };
        assert_eq!(hear("speakers", &[0.25, 0.25], Duration::ZERO), [0.25, 0.25]);
        assert!(hear("headset", &[0.5, 0.25], Duration::ZERO).is_empty());
        assert_eq!(hear("speakers", &[0.25, 0.25, 0.25], Duration::ZERO), [0.75, 0.5]);
        assert_eq!(hear("headset", &[0.25], Duration::ZERO), [0.5]);
        // The headset has fallen silent, so nobody waits for it.
        assert_eq!(hear("speakers", &[0.25, 0.25], LONGEST_DELAY), [0.25, 0.25]);
    }

    #[test]
    fn lets_no_output_fall_behind() {
        let (mut mixer, now) = (Mixer::default(), Instant::now());
        mixer.add("headset".into(), &[0.5; LARGEST_BACKLOG], now);
        mixer.add("speakers".into(), &[], now);
        assert!(mixer.take(now).is_empty());
        mixer.add("headset".into(), &[0.5], now);
        assert_eq!(mixer.take(now).len(), LARGEST_BACKLOG + 1);
    }

    #[test]
    fn passes_on_the_last_sound_when_nothing_plays_any_more() {
        let (mut mixer, now) = (Mixer::default(), Instant::now());
        mixer.add("headset".into(), &[], now);
        mixer.add("speakers".into(), &[0.5], now);
        assert!(mixer.take(now).is_empty());
        assert_eq!(mixer.take(now + LONGEST_DELAY), [0.5]);
        assert!(mixer.take(now + LONGEST_DELAY).is_empty());
    }
}
