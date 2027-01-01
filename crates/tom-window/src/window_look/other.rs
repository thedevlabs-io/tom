use winit::event_loop::EventLoopBuilder;
use winit::window::WindowAttributes;

pub fn prepare<T>(_: &mut EventLoopBuilder<T>) {
    #[cfg(target_os = "linux")]
    tom_system::keyboard_libraries::load();
}

pub fn with_look(attributes: WindowAttributes) -> WindowAttributes {
    attributes.with_window_icon(crate::pictures::window_icon())
}
