use std::io::{self, BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// Another copy of Tom that runs a dictation, a meeting or the window.
pub struct HelperProcess {
    child: Arc<Mutex<Child>>,
    input: Option<ChildStdin>,
}

impl HelperProcess {
    /// Calls back from another thread: with every line that the process writes, and with nothing when it has ended.
    pub fn start(arguments: &[&str], on_line: impl Fn(Option<String>) + Send + 'static) -> io::Result<Self> {
        let program = std::env::current_exe()?;
        let mut child = Command::new(program).args(arguments).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let (input, output) = (child.stdin.take(), child.stdout.take());
        let child = Arc::new(Mutex::new(child));
        let process = Self { child: Arc::clone(&child), input };
        thread::spawn(move || {
            for line in output.into_iter().flat_map(|output| BufReader::new(output).lines()).map_while(Result::ok) {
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
    /// ended after a while.
    pub fn finish(&mut self, limit: Duration) {
        self.input = None;
        let child = Arc::clone(&self.child);
        thread::spawn(move || {
            thread::sleep(limit);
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
