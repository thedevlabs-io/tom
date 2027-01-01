use std::ffi::c_void;

use tiny_skia::Pixmap;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS, DeleteObject, HBITMAP,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};
use windows::core::Result;

/// A picture that belongs to Windows, until it is dropped.
pub struct Bitmap(pub HBITMAP);

impl Bitmap {
    pub fn new(picture: &Pixmap) -> Result<Self> {
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: picture.width() as i32,
            // The first row is at the top.
            biHeight: -(picture.height() as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..BITMAPINFOHEADER::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..BITMAPINFO::default() };
        let mut place: *mut c_void = std::ptr::null_mut();
        // SAFETY: Windows makes room for four bytes for every pixel.
        unsafe {
            let bitmap = CreateDIBSection(None, &raw const info, DIB_RGB_COLORS, &raw mut place, None, 0)?;
            let pixels = picture.pixels().iter().map(|pixel| [pixel.blue(), pixel.green(), pixel.red(), pixel.alpha()]);
            for (index, pixel) in pixels.enumerate() {
                place.cast::<[u8; 4]>().add(index).write(pixel);
            }
            Ok(Self(bitmap))
        }
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: nothing else frees it.
        let _ = unsafe { DeleteObject(self.0.into()) };
    }
}

pub fn icon(picture: &Pixmap) -> Result<HICON> {
    let colors = Bitmap::new(picture)?;
    // SAFETY: Windows copies both pictures. The second one is ignored, because the first one knows what is see-through.
    unsafe {
        let mask = Bitmap(CreateBitmap(picture.width() as i32, picture.height() as i32, 1, 1, None));
        CreateIconIndirect(&ICONINFO { fIcon: true.into(), hbmMask: mask.0, hbmColor: colors.0, ..ICONINFO::default() })
    }
}
