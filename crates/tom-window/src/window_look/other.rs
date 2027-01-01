use winit::event_loop::EventLoopBuilder;
use winit::window::WindowAttributes;

pub fn prepare<T>(_: &mut EventLoopBuilder<T>) {
    #[cfg(target_os = "linux")]
    tom_system::keyboard_libraries::load();
}

/// Elsewhere, the keyboard keeps this key to itself.
pub fn watch_fn_key(_: impl Fn(bool) + 'static) {}

pub fn with_look(attributes: WindowAttributes) -> WindowAttributes {
    let attributes = attributes.with_window_icon(crate::pictures::window_icon());
    #[cfg(target_os = "linux")]
    let attributes = {
        use tom_system::desktop::APP_ID;
        use winit::platform::{wayland, x11};
        // So the desktop finds Tom's icon and groups its windows.
        let attributes = wayland::WindowAttributesExtWayland::with_name(attributes, APP_ID, "tom");
        x11::WindowAttributesExtX11::with_name(attributes, APP_ID, "tom")
    };
    attributes
}
