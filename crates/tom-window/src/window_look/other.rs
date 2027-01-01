use winit::event_loop::EventLoopBuilder;
#[cfg(windows)]
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes};

pub fn prepare<T>(_: &mut EventLoopBuilder<T>) {
    #[cfg(target_os = "linux")]
    tom_system::keyboard_libraries::load();
}

/// Elsewhere, the keyboard keeps this key to itself.
pub fn watch_fn_key(_: impl Fn(bool) + 'static) {}

/// Brings the window in front of those of other apps.
pub fn focus(window: &Window) {
    #[cfg(windows)]
    if let Ok(handle) = window.window_handle()
        && let RawWindowHandle::Win32(handle) = handle.as_raw()
    {
        // The toolkit would press the right Alt key for that, which may be one of Tom's own.
        return tom_system::desktop::bring_to_front(handle.hwnd.get());
    }
    window.focus_window();
}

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
