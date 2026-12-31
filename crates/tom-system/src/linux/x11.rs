//! The X server, for desktops that have one.

use std::os::fd::AsRawFd;
use std::time::Instant;

use tom_core::badge_position::Area;
use x11rb::connection::Connection;
use x11rb::errors::{ConnectionError, ReplyError};
use x11rb::protocol::Event;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, Screen, Window};
use x11rb::rust_connection::RustConnection;

use super::session;

/// X numbers its keys like Linux does, but starts at 8.
pub const FIRST_KEY: u16 = 8;

pub struct Display {
    pub connection: RustConnection,
    screen: usize,
}

impl Display {
    pub fn open() -> Option<Self> {
        if !session::has_x11() {
            return None;
        }
        let (connection, screen) = x11rb::connect(None).ok()?;
        Some(Self { connection, screen })
    }

    pub fn screen(&self) -> &Screen {
        &self.connection.setup().roots[self.screen]
    }

    pub fn root(&self) -> Window {
        self.screen().root
    }

    pub fn atom(&self, name: &str) -> Result<u32, ReplyError> {
        Ok(self.connection.intern_atom(false, name.as_bytes())?.reply()?.atom)
    }

    /// The window that keys go to.
    pub fn active_window(&self) -> Option<Window> {
        let property = self.atom("_NET_ACTIVE_WINDOW").ok()?;
        let question = self.connection.get_property(false, self.root(), property, AtomEnum::WINDOW, 0, 1).ok()?;
        let known =
            question.reply().ok()?.value32().and_then(|mut windows| windows.next()).filter(|&window| window != 0);
        known.or_else(|| Some(self.connection.get_input_focus().ok()?.reply().ok()?.focus))
    }

    /// How many pixels a point has. Desktops write it down as dots per inch.
    pub fn scale(&self) -> f32 {
        let known = x11rb::resource_manager::new_from_default(&self.connection).ok();
        let dots: Option<f32> = known.and_then(|settings| settings.get_value("Xft.dpi", "").ok().flatten());
        dots.map_or(1.0, |dots| (dots / 96.0).clamp(1.0, 4.0))
    }

    /// The screen with the pointer, without the bars of the desktop if there is only one.
    pub fn area_with_pointer(&self) -> Option<Area> {
        let pointer = self.connection.query_pointer(self.root()).ok()?.reply().ok()?;
        let (x, y) = (i32::from(pointer.root_x), i32::from(pointer.root_y));
        let monitors = self
            .connection
            .randr_get_monitors(self.root(), true)
            .ok()?
            .reply()
            .map_or(Vec::new(), |found| found.monitors);
        let has_pointer = |monitor: &&x11rb::protocol::randr::MonitorInfo| {
            let (left, top) = (i32::from(monitor.x), i32::from(monitor.y));
            (left..left + i32::from(monitor.width)).contains(&x) && (top..top + i32::from(monitor.height)).contains(&y)
        };
        if monitors.len() > 1
            && let Some(monitor) = monitors.iter().find(has_pointer)
        {
            let size = (f64::from(monitor.width), f64::from(monitor.height));
            return Some(Area { x: f64::from(monitor.x), y: f64::from(monitor.y), width: size.0, height: size.1 });
        }
        Some(self.work_area().unwrap_or(Area {
            x: 0.0,
            y: 0.0,
            width: f64::from(self.screen().width_in_pixels),
            height: f64::from(self.screen().height_in_pixels),
        }))
    }

    fn work_area(&self) -> Option<Area> {
        let property = self.atom("_NET_WORKAREA").ok()?;
        let question = self.connection.get_property(false, self.root(), property, AtomEnum::CARDINAL, 0, 4).ok()?;
        let numbers: Vec<u32> = question.reply().ok()?.value32()?.collect();
        let [x, y, width, height] = numbers[..] else { return None };
        (width > 0 && height > 0).then(|| Area { x: x.into(), y: y.into(), width: width.into(), height: height.into() })
    }

    /// Waits for the next event, but not longer than until `deadline`.
    pub fn next_event(&self, deadline: Option<Instant>) -> Result<Option<Event>, ConnectionError> {
        self.connection.flush()?;
        loop {
            if let Some(event) = self.connection.poll_for_event()? {
                return Ok(Some(event));
            }
            let wait = deadline.map_or(-1, |deadline| {
                let left = deadline.saturating_duration_since(Instant::now());
                i32::try_from(left.as_millis() + 1).unwrap_or(i32::MAX)
            });
            let mut socket =
                libc::pollfd { fd: self.connection.stream().as_raw_fd(), events: libc::POLLIN, revents: 0 };
            // SAFETY: there is one descriptor, and it stays open during the call.
            let ready = unsafe { libc::poll(&raw mut socket, 1, wait) };
            if ready == 0 && deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                return Ok(None);
            }
            if socket.revents & (libc::POLLERR | libc::POLLHUP) != 0 {
                return Err(ConnectionError::UnknownError);
            }
        }
    }
}
