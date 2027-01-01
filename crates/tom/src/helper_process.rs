use std::io::{self, BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use tom_core::process::own_program;

/// Another copy of Tom that runs a dictation, a meeting or the window.
pub struct HelperProcess {
    child: Arc<Mutex<Child>>,
    input: Option<ChildStdin>,
    /// Since the last time that somebody looked.
    has_spoken: Arc<AtomicBool>,
}

impl HelperProcess {
    /// Calls back from another thread: with every line that the process writes, and with nothing when it has ended.
    pub fn start(arguments: &[&str], on_line: impl Fn(Option<String>) + Send + 'static) -> io::Result<Self> {
        let program = own_program()?;
        let mut child = Command::new(program).args(arguments).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let (input, output) = (child.stdin.take(), child.stdout.take());
        let child = Arc::new(Mutex::new(child));
        let has_spoken = Arc::new(AtomicBool::new(false));
        let process = Self { child: Arc::clone(&child), input, has_spoken: Arc::clone(&has_spoken) };
        thread::spawn(move || {
            for line in output.into_iter().flat_map(|output| BufReader::new(output).lines()).map_while(Result::ok) {
                has_spoken.store(true, Ordering::Relaxed);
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

    /// Asks the process to stop recording and write what it heard. A stuck process could keep the microphone on, so it is
    /// ended if it says nothing for a while. Returns false if it was asked before.
    pub fn finish(&mut self, longest_silence: Duration) -> bool {
        if self.input.take().is_none() {
            return false;
        }
        let (child, has_spoken) = (Arc::clone(&self.child), Arc::clone(&self.has_spoken));
        has_spoken.store(false, Ordering::Relaxed);
        thread::spawn(move || {
            thread::sleep(longest_silence);
            while has_spoken.swap(false, Ordering::Relaxed) {
                thread::sleep(longest_silence);
            }
            drop(locked(&child).kill());
        });
        true
    }

    pub fn cancel(&mut self) {
        drop(locked(&self.child).kill());
    }
}

fn locked(child: &Mutex<Child>) -> std::sync::MutexGuard<'_, Child> {
    child.lock().unwrap_or_else(PoisonError::into_inner)
}
