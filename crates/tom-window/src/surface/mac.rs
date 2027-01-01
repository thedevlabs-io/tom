use std::ptr;
use std::slice;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::NSView;
use objc2_core_foundation::{CFDictionary, CFRetained};
use objc2_core_graphics::{CGColorSpace, kCGColorSpaceSRGB};
use objc2_foundation::{NSDictionary, NSNumber, NSString};
use objc2_io_surface::{
    IOSurfaceLockOptions, IOSurfacePropertyKeyBytesPerElement, IOSurfacePropertyKeyHeight,
    IOSurfacePropertyKeyPixelFormat, IOSurfacePropertyKeyWidth, IOSurfaceRef, kIOSurfaceColorSpace,
};
use objc2_quartz_core::kCAGravityTopLeft;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use crate::painter::Canvas;

const BYTES_PER_PIXEL: usize = 4;
const BLUE_GREEN_RED_ALPHA: usize = u32::from_be_bytes(*b"BGRA") as usize;
const OPAQUE: u32 = 0xFF00_0000;

/// Every picture gets memory that the Mac's compositor shows without copying it. Anything else needs 30 MB more.
pub struct Surface {
    view: Retained<NSView>,
}

impl Surface {
    pub fn new(window: &Window) -> Self {
        let handle = window.window_handle().map(|handle| handle.as_raw());
        let Ok(RawWindowHandle::AppKit(handle)) = handle else { unreachable!("a window on a Mac is one of AppKit") };
        // SAFETY: the window lives for as long as the app, and its view with it.
        let view = unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) }.expect("a window has a view");
        view.setWantsLayer(true);
        if let Some(layer) = view.layer() {
            // While the user changes the size, the last picture must not be stretched.
            // SAFETY: the name is a constant of the system.
            layer.setContentsGravity(unsafe { kCAGravityTopLeft });
        }
        Self { view }
    }

    pub fn draw(&mut self, width: u32, height: u32, paint: impl FnOnce(&mut Canvas<'_>)) {
        let (width, height) = (width as usize, height as usize);
        let Some(picture) = new_picture(width, height) else { return };
        // SAFETY: the memory is only used between lock and unlock, and is as big as the picture says.
        unsafe {
            picture.lock(IOSurfaceLockOptions(0), ptr::null_mut());
            let stride = picture.bytes_per_row() / BYTES_PER_PIXEL;
            let pixels = slice::from_raw_parts_mut(picture.base_address().as_ptr().cast::<u32>(), stride * height);
            paint(&mut Canvas { pixels, stride, width, height });
            for pixel in pixels.iter_mut() {
                *pixel |= OPAQUE;
            }
            picture.unlock(IOSurfaceLockOptions(0), ptr::null_mut());
        }
        let Some(layer) = self.view.layer() else { return };
        layer.setContentsScale(self.view.window().map_or(1.0, |window| window.backingScaleFactor()));
        // SAFETY: a layer takes such pictures, and keeps the one that it shows.
        unsafe { layer.setContents(Some(&*ptr::from_ref(&*picture).cast::<AnyObject>())) };
    }
}

fn new_picture(width: usize, height: usize) -> Option<CFRetained<IOSurfaceRef>> {
    // SAFETY: the names are constants of the system.
    let names: [&NSString; 4] = unsafe {
        [
            IOSurfacePropertyKeyWidth,
            IOSurfacePropertyKeyHeight,
            IOSurfacePropertyKeyBytesPerElement,
            IOSurfacePropertyKeyPixelFormat,
        ]
    };
    let values = [width, height, BYTES_PER_PIXEL, BLUE_GREEN_RED_ALPHA].map(NSNumber::new_usize);
    let properties = NSDictionary::from_retained_objects(&names, &values);
    // SAFETY: an NSDictionary is a CFDictionary, and this one has the properties that a picture needs. The names are constants.
    unsafe {
        let picture = IOSurfaceRef::new(&*Retained::as_ptr(&properties).cast::<CFDictionary>())?;
        // Without it, a screen with more colours would make all of them stronger.
        let colors = CGColorSpace::with_name(Some(kCGColorSpaceSRGB)).and_then(|space| space.property_list());
        if let Some(colors) = colors {
            picture.set_value(kIOSurfaceColorSpace, &colors);
        }
        Some(picture)
    }
}
