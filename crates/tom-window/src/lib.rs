//! Tom's window. It runs in a process of its own, and gives all of its memory back when it closes.

mod agents;
mod app;
mod components;
mod dictations;
mod lazy_list;
mod meetings;
mod models;
mod options;
mod page;
mod pages;
mod painter;
mod pictures;
mod run;
mod shapes;
mod surface;
mod system_fonts;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
mod text_edit;
mod theme;
mod updates;
mod vocabulary;
mod window_look;

pub use pictures::app_icon;
pub use run::run;
