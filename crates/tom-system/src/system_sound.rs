//! Everything the computer plays, on systems that record each output on its own. An app may use another one than the system
//! has chosen: a call often goes to the headset, while the loudspeakers stay the usual output.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use tom_core::Failure;

use crate::sound::SoundEvent;
use crate::system::outputs::{Outputs, Recording, record_output};

/// How often Tom looks for apps that play on another output. It misses what they play until then.
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(500);
/// One that plays nothing may deliver nothing. The others don't wait for it any longer.
const LONGEST_DELAY: Duration = Duration::from_millis(200);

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
        let recordings = sender.clone();
        thread::spawn(move || {
            if let Err(failure) = record(&recordings, &messages, &on_event) {
                on_event(SoundEvent::Failed(failure.0));
            }
        });
        Self { messages: sender }
    }
}

impl Drop for SystemSound {
    fn drop(&mut self) {
        // After a failure, nobody listens any more.
        drop(self.messages.send(Message::Stop));
    }
}

fn record(
    sender: &Sender<Message>,
    messages: &Receiver<Message>,
    on_event: &impl Fn(SoundEvent),
) -> Result<(), Failure> {
    let mut outputs = Outputs::new()?;
    let mut recordings = HashMap::new();
    let mut mixer = Mixer::default();
    let mut next_look = Instant::now();
    loop {
        if Instant::now() >= next_look {
            record_used_outputs(&mut outputs, &mut recordings, sender)?;
            next_look = Instant::now() + TIME_BETWEEN_LOOKS;
        }
        match messages.recv_timeout(LONGEST_DELAY) {
            Ok(Message::Heard { output, sound }) => mixer.add(output, &sound, Instant::now()),
            // If it is still there, the next look starts again.
            Ok(Message::Ended { output }) => drop(recordings.remove(&output)),
            Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
        }
        let sound = mixer.take(Instant::now());
        if !sound.is_empty() {
            on_event(SoundEvent::Sound(sound));
        }
    }
}

/// Starts and stops recordings until there is one for each output that is in use. Fails only if there is none.
fn record_used_outputs(
    outputs: &mut Outputs,
    recordings: &mut HashMap<String, Recording>,
    sender: &Sender<Message>,
) -> Result<(), Failure> {
    let used = used(outputs.now()?);
    recordings.retain(|output, _| used.contains(output));
    let mut result = Err(Failure::new("Tom can’t find the speakers of this computer."));
    for output in used.into_iter().filter(|output| !recordings.contains_key(output)).collect::<Vec<_>>() {
        let (sender, name) = (sender.clone(), output.clone());
        let recording = record_output(&output, move |event| {
            let output = name.clone();
            drop(sender.send(match event {
                SoundEvent::Sound(sound) => Message::Heard { output, sound },
                SoundEvent::Interrupted | SoundEvent::Failed(_) => Message::Ended { output },
            }));
        });
        result = recording.map(|recording| drop(recordings.insert(output, recording)));
    }
    if recordings.is_empty() { result } else { Ok(()) }
}

/// The ones to record. Tom would hear everything twice if it recorded an equaliser as well as its device.
fn used(mut outputs: Vec<Output>) -> HashSet<String> {
    outputs.retain(|output| output.is_used);
    let has_device = outputs.iter().any(|output| output.is_device);
    outputs.into_iter().filter(|output| output.is_device || !has_device).map(|output| output.id).collect()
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
        let complete = active.map(length).min().unwrap_or(longest);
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
    fn records_every_output_that_an_app_plays_on() {
        let used = |outputs: &[Output]| {
            let mut used: Vec<String> = used(outputs.to_vec()).into_iter().collect();
            used.sort();
            used.join(" ")
        };
        let (speakers, headset) = (output("speakers", true, true), output("headset", true, true));
        let (television, equaliser) = (output("television", false, true), output("equaliser", true, false));
        assert_eq!(used(&[speakers.clone(), headset, television.clone()]), "headset speakers");
        assert_eq!(used(&[speakers, equaliser.clone()]), "speakers");
        assert_eq!(used(&[television, equaliser]), "equaliser");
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
    fn passes_on_the_last_sound_when_nothing_plays_any_more() {
        let (mut mixer, now) = (Mixer::default(), Instant::now());
        mixer.add("headset".into(), &[], now);
        mixer.add("speakers".into(), &[0.5], now);
        assert!(mixer.take(now).is_empty());
        assert_eq!(mixer.take(now + LONGEST_DELAY), [0.5]);
        assert!(mixer.take(now + LONGEST_DELAY).is_empty());
    }
}
