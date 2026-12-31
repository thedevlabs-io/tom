//! The clipboard, and pressing the keys that paste from it.
//!
//! On Linux, the text of a clipboard belongs to the program that copied it, and is gone when that ends. So a small copy of
//! Tom (`--clipboard`) keeps each text until something else is copied.

use std::io::{self, Read, Write};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use tom_core::{Failure, process};
use wl_clipboard_rs::copy::{ClipboardType, MimeType, Options, Source};
use x11rb::connection::Connection;
use x11rb::errors::ReplyOrIdError;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, KeyButMask, PropMode,
    SelectionNotifyEvent, SelectionRequestEvent, WindowClass,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::wrapper::ConnectionExt as _;

use super::portal;
use super::session;
use super::x11::{Display, FIRST_KEY};

/// In the numbers of Linux.
const SHIFT: u16 = 42;
const INSERT: u16 = 110;

pub fn copy(text: &str) -> Result<(), Failure> {
    let refused = || Failure::new("The desktop didn’t take the text for the clipboard.");
    let program = std::env::current_exe()?;
    let mut keeper = Command::new(program)
        .arg("--clipboard")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    keeper.stdin.take().ok_or_else(refused)?.write_all(text.as_bytes())?;
    // It says when the text can be pasted.
    let mut answer = [0];
    keeper.stdout.take().ok_or_else(refused)?.read_exact(&mut answer).map_err(|_| refused())?;
    thread::spawn(move || drop(keeper.wait()));
    Ok(())
}

/// What `--clipboard` does: takes a text from standard input, and keeps it until something else is copied.
pub fn keep() -> ! {
    let mut text = String::new();
    if io::stdin().read_to_string(&mut text).is_ok() && !(session::is_wayland() && keep_on_wayland(&text)) {
        drop(keep_on_x11(&text));
    }
    process::end_at_once()
}

fn say_ready() {
    let mut output = io::stdout();
    drop(output.write_all(b"!").and_then(|()| output.flush()));
}

/// Returns false on desktops that don't let programs without a window use the clipboard, such as GNOME.
fn keep_on_wayland(text: &str) -> bool {
    let mut options = Options::new();
    // Terminals paste the text that was selected last.
    options.clipboard(ClipboardType::Both).foreground(true);
    let source = Source::Bytes(text.as_bytes().into());
    let Ok(prepared) = options.prepare_copy(source, MimeType::Text) else { return false };
    say_ready();
    prepared.serve().is_ok()
}

fn keep_on_x11(text: &str) -> Result<(), ReplyOrIdError> {
    let Some(display) = Display::open() else { return Ok(()) };
    let connection = &display.connection;
    let window = connection.generate_id()?;
    connection.create_window(
        0,
        window,
        display.root(),
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_ONLY,
        0,
        &CreateWindowAux::new(),
    )?;
    let (clipboard, primary) = (display.atom("CLIPBOARD")?, u32::from(AtomEnum::PRIMARY));
    for selection in [primary, clipboard] {
        connection.set_selection_owner(window, selection, x11rb::CURRENT_TIME)?;
    }
    if connection.get_selection_owner(clipboard)?.reply()?.owner != window {
        return Ok(());
    }
    say_ready();
    let kinds = TextKinds::new(&display)?;
    loop {
        match display.next_event(None)? {
            Some(Event::SelectionRequest(request)) => kinds.answer(&display, &request, text)?,
            Some(Event::SelectionClear(lost)) if lost.selection == clipboard => return Ok(()),
            _ => {}
        }
    }
}

/// The names under which programs ask for a text.
struct TextKinds {
    targets: u32,
    text: Vec<u32>,
}

impl TextKinds {
    fn new(display: &Display) -> Result<Self, ReplyOrIdError> {
        let names = ["UTF8_STRING", "text/plain;charset=utf-8", "text/plain", "TEXT"];
        let mut text = names.iter().map(|name| display.atom(name)).collect::<Result<Vec<u32>, _>>()?;
        text.push(AtomEnum::STRING.into());
        Ok(Self { targets: display.atom("TARGETS")?, text })
    }

    fn answer(&self, display: &Display, request: &SelectionRequestEvent, text: &str) -> Result<(), ReplyOrIdError> {
        let connection = &display.connection;
        // Old programs leave the property out, and expect it to be named like the kind.
        let property = if request.property == x11rb::NONE { request.target } else { request.property };
        let is_known = request.target == self.targets || self.text.contains(&request.target);
        if request.target == self.targets {
            let all: Vec<u32> = std::iter::once(self.targets).chain(self.text.iter().copied()).collect();
            connection.change_property32(PropMode::REPLACE, request.requestor, property, AtomEnum::ATOM, &all)?;
        } else if is_known {
            connection.change_property8(
                PropMode::REPLACE,
                request.requestor,
                property,
                request.target,
                text.as_bytes(),
            )?;
        }
        let answer = SelectionNotifyEvent {
            response_type: x11rb::protocol::xproto::SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: request.time,
            requestor: request.requestor,
            selection: request.selection,
            target: request.target,
            property: if is_known { property } else { x11rb::NONE },
        };
        connection.send_event(false, request.requestor, EventMask::NO_EVENT, answer)?;
        Ok(connection.flush()?)
    }
}

/// Changes whenever something is copied. Wayland doesn't tell.
pub fn version() -> Option<u64> {
    if session::is_wayland() {
        return None;
    }
    let display = Display::open()?;
    let clipboard = display.atom("CLIPBOARD").ok()?;
    Some(display.connection.get_selection_owner(clipboard).ok()?.reply().ok()?.owner.into())
}

pub fn may_paste() -> bool {
    if session::is_wayland() { portal::may_press_keys() } else { session::has_x11() }
}

/// Whether a key that would turn the ones that paste into another shortcut is down.
pub fn are_modifiers_down() -> bool {
    if session::is_wayland() {
        return false;
    }
    let modifiers = KeyButMask::SHIFT | KeyButMask::CONTROL | KeyButMask::MOD1 | KeyButMask::MOD4;
    let Some(display) = Display::open() else { return false };
    let pointer = display.connection.query_pointer(display.root()).ok().and_then(|question| question.reply().ok());
    pointer.is_some_and(|pointer| u16::from(pointer.mask) & u16::from(modifiers) != 0)
}

/// The window that keys go to. Wayland keeps it secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target(u32);

pub fn target() -> Option<Target> {
    if session::is_wayland() {
        return None;
    }
    Display::open()?.active_window().map(Target)
}

/// Shift and Insert paste everywhere, also in terminals, where Ctrl and V do something else.
pub fn press_paste() {
    if session::is_wayland() {
        return portal::press(&[SHIFT, INSERT]);
    }
    let Some(display) = Display::open() else { return };
    let connection = &display.connection;
    let strokes =
        [(SHIFT, KEY_PRESS_EVENT), (INSERT, KEY_PRESS_EVENT), (INSERT, KEY_RELEASE_EVENT), (SHIFT, KEY_RELEASE_EVENT)];
    for (key, kind) in strokes {
        let code = (key + FIRST_KEY) as u8;
        drop(connection.xtest_fake_input(kind, code, x11rb::CURRENT_TIME, display.root(), 0, 0, 0));
    }
    // The answer comes once the server has seen all of them. This process ends right after.
    drop(connection.sync());
    thread::sleep(Duration::from_millis(50));
}
