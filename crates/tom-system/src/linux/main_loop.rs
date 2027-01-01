use std::os::fd::IntoRawFd;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};
use std::thread;

use super::desktop::was_opened_at_login;
use crate::main_loop::{SystemEvent, deliver};

/// What woke up the first thread.
struct Waiting {
    has_events: bool,
    requests: Vec<SystemEvent>,
}

static WAITING: Mutex<Waiting> = Mutex::new(Waiting { has_events: false, requests: Vec::new() });
static WOKEN: Condvar = Condvar::new();

pub fn wake() {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner).has_events = true;
    WOKEN.notify_one();
}

/// Passes on what the system or another copy of Tom wants, from any thread.
pub(super) fn request(event: SystemEvent) {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner).requests.push(event);
    WOKEN.notify_one();
}

/// No window belongs to this thread, so it only waits for events.
#[expect(clippy::needless_pass_by_value, reason = "the other systems keep it")]
pub fn run(on_event: Box<dyn Fn(SystemEvent)>) -> ! {
    watch_signals();
    on_event(SystemEvent::Launched { is_login: was_opened_at_login() });
    loop {
        let requests = {
            let waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
            let mut waiting = WOKEN
                .wait_while(waiting, |waiting| !waiting.has_events && waiting.requests.is_empty())
                .unwrap_or_else(PoisonError::into_inner);
            waiting.has_events = false;
            std::mem::take(&mut waiting.requests)
        };
        requests.into_iter().for_each(&on_event);
        deliver();
    }
}

static SIGNALS: AtomicI32 = AtomicI32::new(-1);

/// The system asks a process to end with a signal, for example when the user logs out.
fn watch_signals() {
    let Ok((mut reader, writer)) = std::io::pipe() else { return };
    SIGNALS.store(writer.into_raw_fd(), Ordering::Relaxed);
    let handler = note_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
    for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        // SAFETY: the handler only writes to a pipe, which is allowed at any time.
        unsafe { libc::signal(signal, handler) };
    }
    thread::spawn(move || {
        let mut signal = [0];
        while std::io::Read::read_exact(&mut reader, &mut signal).is_ok() {
            request(SystemEvent::Quit);
        }
    });
}

extern "C" fn note_signal(_: libc::c_int) {
    // SAFETY: the pipe stays open for as long as the process lives.
    unsafe { libc::write(SIGNALS.load(Ordering::Relaxed), [1_u8].as_ptr().cast(), 1) };
}
