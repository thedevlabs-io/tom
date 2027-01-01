use winit::event_loop::EventLoopBuilder;
use winit::window::WindowAttributes;

pub fn prepare<T>(_: &mut EventLoopBuilder<T>) {}

pub fn with_look(attributes: WindowAttributes) -> WindowAttributes {
    attributes.with_window_icon(crate::pictures::window_icon())
}
