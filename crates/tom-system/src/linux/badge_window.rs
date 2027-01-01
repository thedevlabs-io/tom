use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use tiny_skia::Pixmap;
use tom_core::badge_position::BadgePosition;
use x11rb::connection::Connection;
use x11rb::errors::ReplyOrIdError;
use x11rb::protocol::Event;
use x11rb::protocol::randr::{ConnectionExt as _, NotifyMask};
use x11rb::protocol::xproto::{
    AtomEnum, ButtonPressEvent, ColormapAlloc, ConfigureWindowAux, ConnectionExt as _, CreateGCAux, CreateWindowAux,
    EventMask, Gcontext, ImageFormat, PropMode, StackMode, VisualClass, Window, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use super::x11::Display;
use crate::drawing::Shape;

const HEIGHT: f64 = BadgePosition::BADGE_HEIGHT;
const LEFT_BUTTON: u8 = 1;

/// The floating window around a badge. No window manager touches it, so it stays above the others and never takes the focus.
/// On Wayland, it goes through the X server that most desktops keep for older apps.
pub struct BadgeWindow {
    shared: Arc<Shared>,
}

struct Shared {
    display: Display,
    window: Window,
    pen: Gcontext,
    depth: u8,
    scale: AtomicU32,
    row: u8,
    place: Mutex<Place>,
    on_stop: Mutex<Box<dyn Fn() + Send>>,
}

struct Place {
    position: BadgePosition,
    /// In pixels.
    x: i32,
    y: i32,
    width: u32,
    button: Option<Shape>,
    picture: Option<Pixmap>,
    is_visible: bool,
    /// Where on the badge the user holds it.
    held_at: Option<(i32, i32)>,
}

impl BadgeWindow {
    /// Appears with its first picture. `row` 1 leaves room for another badge at the edge. Without a screen, there is none.
    pub fn open(position: BadgePosition, row: u8, on_stop: Box<dyn Fn() + Send>) -> Option<Self> {
        let display = Display::open()?;
        let scale = display.scale();
        let (window, pen, depth) = create_window(&display, scale).ok()?;
        let place =
            Place { position, x: 0, y: 0, width: 1, button: None, picture: None, is_visible: false, held_at: None };
        let shared = Arc::new(Shared {
            display,
            window,
            pen,
            depth,
            scale: AtomicU32::new(scale.to_bits()),
            row,
            place: Mutex::new(place),
            on_stop: Mutex::new(on_stop),
        });
        let listener = Arc::clone(&shared);
        thread::spawn(move || drop(listener.listen()));
        Some(Self { shared })
    }

    /// How many pixels a point has on the screen that the badge is on.
    pub fn scale(&self) -> f32 {
        self.shared.scale()
    }

    pub fn show(&self, picture: &Pixmap, width: f64, button: Option<Shape>) {
        drop(self.shared.show(picture, width, button));
    }

    pub fn move_to(&self, position: BadgePosition) {
        let mut place = self.shared.lock();
        place.position = position;
        drop(self.shared.put_in_place(&mut place));
    }
}

impl Drop for BadgeWindow {
    fn drop(&mut self) {
        drop(self.shared.display.connection.destroy_window(self.shared.window));
        drop(self.shared.display.connection.flush());
    }
}

/// With see-through corners, if the desktop can mix windows.
fn create_window(display: &Display, scale: f32) -> Result<(Window, Gcontext, u8), ReplyOrIdError> {
    let (connection, screen) = (&display.connection, display.screen());
    let depths = screen.allowed_depths.iter().filter(|depth| depth.depth == 32);
    let mixing = depths.flat_map(|depth| &depth.visuals).find(|visual| visual.class == VisualClass::TRUE_COLOR);
    let (depth, visual) = mixing.map_or((screen.root_depth, screen.root_visual), |visual| (32, visual.visual_id));
    let (colors, window, pen) = (connection.generate_id()?, connection.generate_id()?, connection.generate_id()?);
    connection.create_colormap(ColormapAlloc::NONE, colors, screen.root, visual)?;
    let events = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::BUTTON1_MOTION | EventMask::EXPOSURE;
    let look = CreateWindowAux::new()
        .override_redirect(1)
        .background_pixel(0)
        .border_pixel(0)
        .colormap(colors)
        .event_mask(events | EventMask::VISIBILITY_CHANGE);
    let size = (HEIGHT * f64::from(scale)).ceil() as u16;
    connection.create_window(
        depth,
        window,
        screen.root,
        0,
        0,
        size,
        size,
        0,
        WindowClass::INPUT_OUTPUT,
        visual,
        &look,
    )?;
    connection.create_gc(pen, window, &CreateGCAux::new())?;
    let kind = [display.atom("_NET_WM_WINDOW_TYPE_NOTIFICATION")?];
    let kinds = display.atom("_NET_WM_WINDOW_TYPE")?;
    connection.change_property32(PropMode::REPLACE, window, kinds, AtomEnum::ATOM, &kind)?;
    connection.change_property8(PropMode::REPLACE, window, AtomEnum::WM_NAME, AtomEnum::STRING, b"Tom")?;
    connection.randr_select_input(screen.root, NotifyMask::SCREEN_CHANGE)?;
    connection.flush()?;
    Ok((window, pen, depth))
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Place> {
        self.place.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn scale(&self) -> f32 {
        f32::from_bits(self.scale.load(Ordering::Relaxed))
    }

    fn show(&self, picture: &Pixmap, width: f64, button: Option<Shape>) -> Result<(), ReplyOrIdError> {
        let mut place = self.lock();
        let new_width = (width * f64::from(self.scale())).ceil() as u32;
        // It changes away from the edge of the screen that the badge is at.
        place.x += (place.position.alignment() * (f64::from(place.width) - f64::from(new_width))).round() as i32;
        place.width = new_width;
        place.button = button;
        place.picture = Some(picture.clone());
        if place.is_visible {
            self.configure(&place)?;
        } else {
            self.put_in_place(&mut place)?;
            self.display.connection.map_window(self.window)?;
            place.is_visible = true;
        }
        self.paint(&place)
    }

    fn put_in_place(&self, place: &mut Place) -> Result<(), ReplyOrIdError> {
        let scale = f64::from(self.scale());
        if let Some(area) = self.display.area_with_pointer() {
            // The positions are in points, and the screen is in pixels.
            let area = tom_core::badge_position::Area {
                x: area.x / scale,
                y: area.y / scale,
                width: area.width / scale,
                height: area.height / scale,
            };
            let (x, y) = place.position.origin(f64::from(place.width) / scale, area, self.row);
            (place.x, place.y) = ((x * scale).round() as i32, (y * scale).round() as i32);
        }
        self.configure(place)
    }

    fn configure(&self, place: &Place) -> Result<(), ReplyOrIdError> {
        let height = (HEIGHT * f64::from(self.scale())).ceil() as u32;
        let look = ConfigureWindowAux::new()
            .x(place.x)
            .y(place.y)
            .width(place.width)
            .height(height)
            .stack_mode(StackMode::ABOVE);
        self.display.connection.configure_window(self.window, &look)?;
        Ok(self.display.connection.flush()?)
    }

    fn paint(&self, place: &Place) -> Result<(), ReplyOrIdError> {
        let Some(picture) = &place.picture else { return Ok(()) };
        let pixels: Vec<u8> = picture
            .pixels()
            .iter()
            .flat_map(|pixel| [pixel.blue(), pixel.green(), pixel.red(), pixel.alpha()])
            .collect();
        let size = (picture.width() as u16, picture.height() as u16);
        let connection = &self.display.connection;
        connection.put_image(
            ImageFormat::Z_PIXMAP,
            self.window,
            self.pen,
            size.0,
            size.1,
            0,
            0,
            0,
            self.depth,
            &pixels,
        )?;
        Ok(connection.flush()?)
    }

    fn listen(&self) -> Result<(), ReplyOrIdError> {
        while let Some(event) = self.display.next_event(None)? {
            let mut place = self.lock();
            match event {
                Event::Expose(_) => self.paint(&place)?,
                // The wheel counts as buttons too.
                Event::ButtonPress(press) if press.detail == LEFT_BUTTON => self.press(&press, &mut place),
                Event::ButtonRelease(_) => place.held_at = None,
                Event::MotionNotify(motion) => {
                    if let Some((x, y)) = place.held_at {
                        (place.x, place.y) = (i32::from(motion.root_x) - x, i32::from(motion.root_y) - y);
                        self.configure(&place)?;
                    }
                }
                // Another window came in front of it.
                Event::VisibilityNotify(change) if change.state != x11rb::protocol::xproto::Visibility::UNOBSCURED => {
                    self.configure(&place)?;
                }
                Event::RandrScreenChangeNotify(_) => self.put_in_place(&mut place)?,
                Event::DestroyNotify(_) => return Ok(()),
                _ => {}
            }
        }
        Ok(())
    }

    fn press(&self, press: &ButtonPressEvent, place: &mut Place) {
        let (x, y) = (f32::from(press.event_x) / self.scale(), f32::from(press.event_y) / self.scale());
        if place.button.is_some_and(|button| button.contains(x, y)) {
            (self.on_stop.lock().unwrap_or_else(PoisonError::into_inner))();
        } else {
            place.held_at = Some((press.event_x.into(), press.event_y.into()));
        }
    }
}
