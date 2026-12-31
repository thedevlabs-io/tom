//! What dictations and meetings have in common. Each runs in a process of its own, reports on standard output, and stops
//! when its standard input closes.

use std::io::{self, Write};
use std::thread;

use tom_core::helper_event::{HelperEvent, HelperRequest, Message};
use tom_core::process;
use tom_system::desktop;
use tom_system::main_loop::Mailbox;
use tom_system::microphone;
use tom_system::permissions::Permission;

pub fn report(event: &HelperEvent) {
    // The waiting app may have quit. The text or meeting still has to be saved.
    let mut output = io::stdout();
    drop(writeln!(output, "{}", event.line()).and_then(|()| output.flush()));
}

pub fn end(event: &HelperEvent) -> ! {
    report(event);
    process::end_at_once()
}

pub fn require_started_by_tom() {
    if !desktop::was_started_by_tom() {
        report(&HelperEvent::Problem("Tom was moved or updated while it was open. Quit it and open it again.".into()));
        std::process::exit(77);
    }
}

/// Returns whether the work can start now. Otherwise the answer to the question comes as an event.
pub fn may_use_microphone<Event: Send + 'static>(
    mailbox: &Mailbox<Event>,
    answer: impl Fn(bool) -> Event + Send + 'static,
) -> bool {
    match microphone::permission() {
        Permission::Allowed => true,
        Permission::NotAsked => {
            report(&HelperEvent::AskingForMicrophone);
            let mailbox = mailbox.clone();
            microphone::ask(move |is_allowed| mailbox.send(answer(is_allowed)));
            false
        }
        Permission::Refused => end(&HelperEvent::MicrophoneOff),
    }
}

/// Passes on what the waiting app wants. Nothing means that this process should stop.
pub fn listen<Event: Send + 'static>(
    mailbox: &Mailbox<Event>,
    event: impl Fn(Option<HelperRequest>) -> Event + Send + 'static,
) {
    let mailbox = mailbox.clone();
    thread::spawn(move || {
        for line in io::stdin().lines().map_while(Result::ok) {
            if let Some(request) = HelperRequest::from_line(&line) {
                mailbox.send(event(Some(request)));
            }
        }
        mailbox.send(event(None));
    });
}
