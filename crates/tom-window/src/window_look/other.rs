use tom_system::desktop;
use winit::event_loop::EventLoopBuilder;
use winit::window::{Theme, Window, WindowAttributes};

pub fn prepare<T>(_: &mut EventLoopBuilder<T>) {}

pub fn with_look(attributes: WindowAttributes) -> WindowAttributes {
    attributes.with_window_icon(crate::pictures::window_icon())
}

/// Many desktops on Linux only say it when they are asked.
pub fn system_theme(window: &Window) -> Option<Theme> {
    let known = window.theme();
    known.or_else(|| desktop::prefers_dark().map(|is_dark| if is_dark { Theme::Dark } else { Theme::Light }))
}
