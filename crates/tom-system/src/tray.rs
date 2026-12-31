//! Tom's icon in the menu bar or next to the clock, and its menu.

pub use crate::system::tray::Tray;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem {
    /// Only to read.
    Text(String),
    Action {
        id: u32,
        title: String,
        /// A smaller line below it, where the system has one.
        detail: Option<String>,
    },
    Separator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    /// The menu is about to open. What it should show then has to be there when the event is handled.
    Opens,
    Closed,
    Chosen(u32),
    /// The icon itself was clicked, on systems where that doesn't open the menu.
    Clicked,
}
