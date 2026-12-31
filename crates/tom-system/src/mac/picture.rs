use objc2_core_foundation::{CFData, CFRetained};
use objc2_core_graphics::{
    CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo, kCGColorSpaceSRGB,
};
use tiny_skia::Pixmap;

/// Copies the pixels into an image of the system.
pub fn image(picture: &Pixmap) -> Option<CFRetained<CGImage>> {
    let provider = CGDataProvider::with_cf_data(Some(&CFData::from_bytes(picture.data())))?;
    // SAFETY: the name is a constant of the system.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    // SAFETY: the provider holds four bytes for every pixel, and there is no table for decoding.
    unsafe {
        CGImage::new(
            width,
            height,
            8,
            32,
            4 * width,
            Some(&space),
            CGBitmapInfo(CGImageAlphaInfo::PremultipliedLast.0),
            Some(&provider),
            std::ptr::null(),
            false,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
}
