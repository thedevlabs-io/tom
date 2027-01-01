//! Windows, menus and keys belong to the first thread of a process. Whatever happens on another one goes there as an event.

use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use crate::system;

/// Takes events from every thread.
pub struct Mailbox<Event>(Arc<Mutex<VecDeque<Event>>>);

impl<Event> Clone for Mailbox<Event> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

/// What the system asks of a process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemEvent {
    Launched {
        is_login: bool,
    },
    /// The user opened Tom while it was running.
    OpenedAgain,
    /// The user has chosen the keys for Tom in the desktop's settings.
    KeysChosen,
    /// The user quits Tom or logs out. The system waits until the process has ended.
    Quit,
}

impl<Event: Send + 'static> Mailbox<Event> {
    #[expect(clippy::new_without_default, reason = "a process has one mailbox, and makes it on purpose")]
    pub fn new() -> Self {
        Self(Arc::default())
    }

    pub fn send(&self, event: Event) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).push_back(event);
        system::main_loop::wake();
    }

    /// Returns when the event has been handled, unless another one is being handled right now. Only for the first thread.
    pub fn send_now(&self, event: Event) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).push_back(event);
        deliver();
    }

    pub fn send_after(&self, delay: Duration, event: Event) {
        let mailbox = self.clone();
        thread::spawn(move || {
            thread::sleep(delay);
            mailbox.send(event);
        });
    }

    /// For as long as the process lives.
    pub fn send_every(&self, interval: Duration, event: impl Fn() -> Event + Send + 'static) {
        let mailbox = self.clone();
        thread::spawn(move || {
            loop {
                thread::sleep(interval);
                mailbox.send(event());
            }
        });
    }

    fn next(&self) -> Option<Event> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).pop_front()
    }
}

thread_local! {
    static DELIVERY: Cell<Option<Box<dyn FnMut()>>> = const { Cell::new(None) };
}

/// Handles one event after the other until the process ends. To be called on the first thread.
pub fn run<Event: Send + 'static>(
    mailbox: &Mailbox<Event>,
    from_system: impl Fn(SystemEvent) -> Event + 'static,
    mut handle: impl FnMut(Event) + 'static,
) -> ! {
    let events = mailbox.clone();
    DELIVERY.set(Some(Box::new(move || {
        while let Some(event) = events.next() {
            handle(event);
        }
    })));
    let mailbox = mailbox.clone();
    system::main_loop::run(Box::new(move |event| {
        mailbox.send_now(from_system(event));
    }))
}

#[cfg(target_os = "linux")]
type Task = Box<dyn FnOnce() + Send>;
#[cfg(target_os = "linux")]
static TASKS: Mutex<VecDeque<Task>> = Mutex::new(VecDeque::new());

/// Runs something on the first thread, where the parts of the system layer that belong to it can be reached.
#[cfg(target_os = "linux")]
pub(crate) fn on_first_thread(task: impl FnOnce() + Send + 'static) {
    TASKS.lock().unwrap_or_else(PoisonError::into_inner).push_back(Box::new(task));
    system::main_loop::wake();
}

/// Called by the system on the first thread, after `wake`.
pub(crate) fn deliver() {
    #[cfg(target_os = "linux")]
    while let Some(task) = { TASKS.lock().unwrap_or_else(PoisonError::into_inner).pop_front() } {
        task();
    }
    // The system may call this in the middle of an event, such as while a menu is open. That event's loop then goes on
    // with what is new.
    let Some(mut work) = DELIVERY.take() else { return };
    work();
    DELIVERY.set(Some(work));
}
