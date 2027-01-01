//! Runs one of the bigger models for Tom, in a process of its own: only its end gives the memory back.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod engine;

use std::io;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use tom_core::engine_pipe::{self, EngineAnswer, EngineStart};
use tom_core::{Failure, process};

use crate::engine::Engine;

fn main() {
    let Ok(Some(start)) = engine_pipe::read(&mut io::stdin()) else {
        eprintln!("Tom starts this program when a model needs it.");
        std::process::exit(64);
    };
    let (sender, sounds) = mpsc::channel();
    thread::spawn(move || read_sounds(&sender));
    if let Err(failure) = answer_all(&start, &sounds) {
        answer(&EngineAnswer::Problem(failure.0));
    }
    process::end_at_once();
}

/// Ends this process together with Tom, even when the model is stuck in the middle of a piece.
fn read_sounds(sounds: &Sender<Vec<f32>>) {
    while let Ok(Some(sound)) = engine_pipe::read_sound(&mut io::stdin()) {
        if sounds.send(sound).is_err() {
            return;
        }
    }
    process::end_at_once();
}

fn answer_all(start: &EngineStart, sounds: &Receiver<Vec<f32>>) -> Result<(), Failure> {
    let mut engine = Engine::new(start, || answer(&EngineAnswer::Working))?;
    answer(&EngineAnswer::Ready);
    for sound in sounds {
        answer(&EngineAnswer::Words(engine.words(&sound)?));
    }
    Ok(())
}

/// If nobody reads the answer any more, this process is about to end anyway.
fn answer(answer: &EngineAnswer) {
    drop(engine_pipe::write(answer, &mut io::stdout()));
}
