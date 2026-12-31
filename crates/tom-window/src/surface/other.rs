use std::num::NonZeroU32;
use std::rc::Rc;

use winit::window::Window;

use crate::painter::Canvas;

/// The memory that the system copies to the screen.
pub struct Surface {
    inner: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}

impl Surface {
    pub fn new(window: &Rc<Window>) -> Self {
        let context = softbuffer::Context::new(Rc::clone(window)).expect("the system shows pixels");
        let inner = softbuffer::Surface::new(&context, Rc::clone(window)).expect("the system shows pixels");
        Self { inner }
    }

    pub fn draw(&mut self, width: u32, height: u32, paint: impl FnOnce(&mut Canvas<'_>)) {
        let Some((columns, rows)) = NonZeroU32::new(width).zip(NonZeroU32::new(height)) else { return };
        // A window that is about to close may refuse this, and then nobody sees it anyway.
        if self.inner.resize(columns, rows).is_err() {
            return;
        }
        let Ok(mut pixels) = self.inner.buffer_mut() else { return };
        let (width, height) = (width as usize, height as usize);
        paint(&mut Canvas { pixels: &mut pixels, stride: width, width, height });
        drop(pixels.present());
    }
}
