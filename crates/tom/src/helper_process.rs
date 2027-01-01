use std::io::{self, BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use tom_core::helper_event::{HelperEvent, Message};
use tom_core::process::own_program;

use crate::helper::LONGEST_STOP;

/// Another copy of Tom that runs a dictation, a meeting or the window.
pub struct HelperProcess {
    child: Arc<Mutex<Child>>,
    input: Option<ChildStdin>,
    signs: Arc<SignsOfLife>,
}

#[derive(Default)]
struct SignsOfLife {
    /// Since the last time that somebody looked.
    has_spoken: AtomicBool,
    /// It has said that its microphone is off.
    has_stopped: AtomicBool,
}

impl HelperProcess {
    /// Calls back from another thread: with every line that the process writes, and with nothing when it has ended.
    pub fn start(arguments: &[&str], on_line: impl Fn(Option<String>) + Send + 'static) -> io::Result<Self> {
        let program = own_program()?;
        let mut child = Command::new(program).args(arguments).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let (input, output) = (child.stdin.take(), child.stdout.take());
        let child = Arc::new(Mutex::new(child));
        let signs = Arc::new(SignsOfLife::default());
        let process = Self { child: Arc::clone(&child), input, signs: Arc::clone(&signs) };
        thread::spawn(move || {
            for line in output.into_iter().flat_map(|output| BufReader::new(output).lines()).map_while(Result::ok) {
                signs.has_spoken.store(true, Ordering::Relaxed);
                if HelperEvent::from_line(&line) == Some(HelperEvent::Writing) {
                    signs.has_stopped.store(true, Ordering::Relaxed);
                }
                on_line(Some(line));
            }
            // It closes its output by ending, so this doesn't take long.
            drop(locked(&child).wait());
            on_line(None);
        });
        Ok(process)
    }

    pub fn send(&mut self, line: &str) {
        if let Some(input) = &mut self.input {
            drop(writeln!(input, "{line}").and_then(|()| input.flush()));
        }
    }

    /// Asks the process to stop recording and write what it heard. It has to say soon that the microphone is off. After that, it
    /// is ended only if it says nothing for a long while.
    pub fn finish(&mut self, longest_silence: Duration) {
        if self.input.take().is_none() {
            return;
        }
        let (child, signs) = (Arc::clone(&self.child), Arc::clone(&self.signs));
        thread::spawn(move || {
            thread::sleep(LONGEST_STOP);
            while signs.has_stopped.load(Ordering::Relaxed) && signs.has_spoken.swap(false, Ordering::Relaxed) {
                thread::sleep(longest_silence);
            }
            drop(locked(&child).kill());
        });
    }

    pub fn cancel(&mut self) {
        drop(locked(&self.child).kill());
    }
}

fn locked(child: &Mutex<Child>) -> std::sync::MutexGuard<'_, Child> {
    child.lock().unwrap_or_else(PoisonError::into_inner)
}
