use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;

use tiny_skia::Pixmap;
use tom_core::badge_position::{Area, BadgePosition};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, CreateCompatibleDC, DeleteDC, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromPoint, SelectObject,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GetCursorPos, GetWindowRect, HTCAPTION, HTCLIENT, HWND_TOPMOST, MA_NOACTIVATE, PostMessageW,
    PostQuitMessage, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, ShowWindow, ULW_ALPHA,
    UpdateLayeredWindow, WM_APP, WM_DISPLAYCHANGE, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_NCHITTEST, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use super::picture::Bitmap;
use super::window::{self, Message};
use crate::drawing::Shape;

const PAINT: u32 = WM_APP;
const PLACE: u32 = WM_APP + 1;
const CLOSE: u32 = WM_APP + 2;
const USUAL_DOTS: f32 = 96.0;

/// The floating window around a badge. It stays above other windows, and never takes the focus. It has a thread of its own.
pub struct BadgeWindow {
    window: SharedWindow,
    shared: Arc<Shared>,
}

/// A window that other threads only send messages to.
#[derive(Clone, Copy)]
struct SharedWindow(HWND);

// SAFETY: Windows takes messages for a window from every thread.
unsafe impl Send for SharedWindow {}

struct Shared {
    /// What the next picture looks like.
    next: Mutex<Next>,
    scale: AtomicU32,
}

struct Next {
    picture: Option<Pixmap>,
    position: BadgePosition,
    button: Option<Shape>,
}

impl BadgeWindow {
    /// Appears with its first picture. `row` 1 leaves room for another badge at the edge.
    pub fn open(position: BadgePosition, row: u8, on_stop: Box<dyn Fn() + Send>) -> Option<Self> {
        let next = Next { picture: None, position, button: None };
        let shared = Arc::new(Shared { next: Mutex::new(next), scale: AtomicU32::new(1.0_f32.to_bits()) });
        let (sender, created) = mpsc::channel();
        let mut badge = Badge { shared: Arc::clone(&shared), row, on_stop, corner: POINT::default(), width: 0 };
        thread::spawn(move || {
            // SAFETY: it only concerns this thread, and lets it work with real pixels.
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
            badge.choose_place();
            let look = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            let window =
                window::create("io.thedevlabs.tom.badge", WS_POPUP, look, move |message| badge.handle(message));
            let _ = sender.send(window.ok().map(SharedWindow));
            window::run();
        });
        Some(Self { window: created.recv().ok()??, shared })
    }

    /// How many pixels a point has on the screen that the badge is on.
    pub fn scale(&self) -> f32 {
        f32::from_bits(self.shared.scale.load(Ordering::Relaxed))
    }

    pub fn show(&self, picture: &Pixmap, _: f64, button: Option<Shape>) {
        {
            let mut next = self.shared.lock();
            next.picture = Some(picture.clone());
            next.button = button;
        }
        self.send(PAINT);
    }

    pub fn move_to(&self, position: BadgePosition) {
        self.shared.lock().position = position;
        self.send(PLACE);
    }

    fn send(&self, message: u32) {
        // SAFETY: the message carries nothing. If the window has gone, nobody needs it.
        drop(unsafe { PostMessageW(Some(self.window.0), message, WPARAM(0), LPARAM(0)) });
    }
}

impl Drop for BadgeWindow {
    fn drop(&mut self) {
        self.send(CLOSE);
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Next> {
        self.next.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Lives on the thread of the window.
struct Badge {
    shared: Arc<Shared>,
    row: u8,
    on_stop: Box<dyn Fn() + Send>,
    /// The upper left corner, in pixels.
    corner: POINT,
    width: i32,
}

impl Badge {
    fn handle(&mut self, message: Message) -> Option<LRESULT> {
        let window = message.window;
        match message.id {
            PAINT => {
                // The user may have moved it.
                self.look_up_corner(window);
                self.paint(window);
            }
            PLACE | WM_DISPLAYCHANGE => {
                self.choose_place();
                self.paint(window);
            }
            CLOSE => {
                // SAFETY: the window belongs to this thread.
                drop(unsafe { DestroyWindow(window) });
                // SAFETY: the call has no preconditions.
                unsafe { PostQuitMessage(0) };
            }
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            // Windows moves a window that is held at its title.
            WM_NCHITTEST => {
                let is_on_button = self.is_on_button(window, message.second);
                return Some(LRESULT(if is_on_button { HTCLIENT } else { HTCAPTION } as isize));
            }
            WM_LBUTTONUP => (self.on_stop)(),
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn scale(&self) -> f32 {
        f32::from_bits(self.shared.scale.load(Ordering::Relaxed))
    }

    fn is_on_button(&self, window: HWND, place: LPARAM) -> bool {
        let Some(button) = self.shared.lock().button else { return false };
        let mut area = RECT::default();
        // SAFETY: the pointer is valid.
        if unsafe { GetWindowRect(window, &raw mut area) }.is_err() {
            return false;
        }
        // The place on the screen: x in the lower half, and y in the upper one.
        let (x, y) = (place.0 as i16, (place.0 >> 16) as i16);
        let inside = |place: i16, start: i32| (i32::from(place) - start) as f32 / self.scale();
        button.contains(inside(x, area.left), inside(y, area.top))
    }

    /// Goes to the screen with the pointer.
    fn choose_place(&mut self) {
        let mut pointer = POINT::default();
        let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..MONITORINFO::default() };
        let (mut dots, mut same_dots) = (0, 0);
        // SAFETY: the pointers are valid, and the structure knows its size.
        unsafe {
            drop(GetCursorPos(&raw mut pointer));
            let monitor = MonitorFromPoint(pointer, MONITOR_DEFAULTTONEAREST);
            if !GetMonitorInfoW(monitor, &raw mut screen).as_bool() {
                return;
            }
            drop(GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut dots, &raw mut same_dots));
        }
        let scale = if dots == 0 { 1.0 } else { dots as f32 / USUAL_DOTS };
        self.shared.scale.store(scale.to_bits(), Ordering::Relaxed);
        let (scale, free) = (f64::from(scale), screen.rcWork);
        // The positions are in points, and the screen is in pixels.
        let area = Area {
            x: f64::from(free.left) / scale,
            y: f64::from(free.top) / scale,
            width: f64::from(free.right - free.left) / scale,
            height: f64::from(free.bottom - free.top) / scale,
        };
        let position = self.shared.lock().position;
        let (x, y) = position.origin(f64::from(self.width) / scale, area, self.row);
        self.corner = POINT { x: (x * scale).round() as i32, y: (y * scale).round() as i32 };
    }

    fn look_up_corner(&mut self, window: HWND) {
        let mut area = RECT::default();
        // SAFETY: the pointer is valid.
        if self.width != 0 && unsafe { GetWindowRect(window, &raw mut area) }.is_ok() {
            self.corner = POINT { x: area.left, y: area.top };
        }
    }

    fn paint(&mut self, window: HWND) {
        let (picture, position) = {
            let next = self.shared.lock();
            (next.picture.clone(), next.position)
        };
        let Some(picture) = picture else { return };
        let is_first = self.width == 0;
        // It changes away from the edge of the screen that the badge is at.
        let width = picture.width() as i32;
        self.corner.x += (position.alignment() * f64::from(self.width - width)).round() as i32;
        self.width = width;
        // SAFETY: the window belongs to this thread.
        unsafe {
            drop(update(window, &picture, self.corner));
            if is_first {
                let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            }
            // Another window may have come in front of it.
            drop(SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE));
        }
    }
}

/// Shows a picture with see-through corners. The window gets its size.
unsafe fn update(window: HWND, picture: &Pixmap, corner: POINT) -> windows::core::Result<()> {
    let bitmap = Bitmap::new(picture)?;
    let size = SIZE { cx: picture.width() as i32, cy: picture.height() as i32 };
    let mixing = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let start = POINT::default();
    // SAFETY: all pointers are valid, and everything that is made here is freed again.
    unsafe {
        let memory = CreateCompatibleDC(None);
        let before = SelectObject(memory, bitmap.0.into());
        let result = UpdateLayeredWindow(
            window,
            None,
            Some(&raw const corner),
            Some(&raw const size),
            Some(memory),
            Some(&raw const start),
            COLORREF(0),
            Some(&raw const mixing),
            ULW_ALPHA,
        );
        SelectObject(memory, before);
        let _ = DeleteDC(memory);
        result
    }
}
