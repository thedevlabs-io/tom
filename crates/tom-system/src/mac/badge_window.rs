use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use dispatch2::{DispatchQueue, MainThreadBound, run_on_main};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplicationDidChangeScreenParametersNotification, NSBackingStoreType, NSButton, NSColor, NSEvent,
    NSFloatingWindowLevel, NSPanel, NSScreen, NSView, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSNotificationCenter, NSPoint, NSRect, NSSize, NSString};
use tiny_skia::Pixmap;
use tom_core::badge_position::{Area, BadgePosition};

use super::main_loop::first_thread;
use super::picture;
use crate::drawing::Shape;

/// The floating window around a badge. It stays above other windows, also in full screen, and never takes the focus.
pub struct BadgeWindow {
    panel: Arc<MainThreadBound<Retained<Panel>>>,
    scale: Arc<AtomicU32>,
}

impl BadgeWindow {
    /// Appears with its first picture. `row` 1 leaves room for another badge at the edge.
    #[expect(clippy::unnecessary_wraps, reason = "other systems may not have a screen")]
    pub fn open(position: BadgePosition, row: u8, on_stop: Box<dyn Fn() + Send>) -> Option<Self> {
        let scale = Arc::new(AtomicU32::new(0));
        let known_scale = Arc::clone(&scale);
        let panel = run_on_main(move |thread| {
            let panel = Panel::new(
                thread,
                State { position: Cell::new(position), row, button: RefCell::default(), on_stop, scale: known_scale },
            );
            MainThreadBound::new(panel, thread)
        });
        Some(Self { panel: Arc::new(panel), scale })
    }

    /// How many pixels a point has on the screen that the badge is on.
    pub fn scale(&self) -> f32 {
        f32::from_bits(self.scale.load(Ordering::Relaxed))
    }

    pub fn show(&self, picture: &Pixmap, width: f64, button: Option<Shape>) {
        let picture = picture.clone();
        self.on_first_thread(move |panel| panel.show(&picture, width, button));
    }

    pub fn move_to(&self, position: BadgePosition) {
        self.on_first_thread(move |panel| {
            panel.ivars().position.set(position);
            panel.place();
        });
    }

    fn on_first_thread(&self, work: impl FnOnce(&Panel) + Send + 'static) {
        let panel = Arc::clone(&self.panel);
        DispatchQueue::main().exec_async(move || work(panel.get(first_thread())));
    }
}

impl Drop for BadgeWindow {
    fn drop(&mut self) {
        self.on_first_thread(|panel| panel.close());
    }
}

struct State {
    position: Cell<BadgePosition>,
    row: u8,
    button: RefCell<Option<Retained<StopButton>>>,
    on_stop: Box<dyn Fn() + Send>,
    scale: Arc<AtomicU32>,
}

define_class!(
    // SAFETY: NSPanel has no rules that this breaks, and it has no Drop.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[ivars = State]
    struct Panel;

    impl Panel {
        #[unsafe(method(stopRecording:))]
        fn stop_recording(&self, _: Option<&AnyObject>) {
            (self.ivars().on_stop)();
        }

        /// The screen that it was on may have been unplugged.
        #[unsafe(method(stayOnScreen:))]
        fn stay_on_screen(&self, _: Option<&AnyObject>) {
            if self.screen().is_none() {
                self.place();
            }
        }
    }
);

impl Panel {
    fn new(thread: MainThreadMarker, state: State) -> Retained<Self> {
        let frame = NSRect::new(NSPoint::ZERO, NSSize::new(BadgePosition::BADGE_HEIGHT, BadgePosition::BADGE_HEIGHT));
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        // SAFETY: this is the initialiser that NSPanel wants to be called.
        let panel: Retained<Self> = unsafe {
            msg_send![
                super(Self::alloc(thread).set_ivars(state)),
                initWithContentRect: frame, styleMask: style, backing: NSBackingStoreType::Buffered, defer: false
            ]
        };
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(true);
        // Notifications appear above it, so it never hides one.
        panel.setLevel(NSFloatingWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary,
        );
        panel.setHidesOnDeactivate(false);
        // SAFETY: Rust releases it.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setMovableByWindowBackground(true);
        let view = NSView::initWithFrame(NSView::alloc(thread), frame);
        view.setWantsLayer(true);
        panel.setContentView(Some(&view));
        panel.follow_screens();
        panel.place();
        panel
    }

    fn follow_screens(&self) {
        // SAFETY: the method takes one object, and the notification centre forgets a panel that is gone.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                self,
                sel!(stayOnScreen:),
                Some(NSApplicationDidChangeScreenParametersNotification),
                None,
            );
        }
    }

    /// Goes to the screen with the pointer.
    fn place(&self) {
        let thread = first_thread();
        let (pointer, screens) = (NSEvent::mouseLocation(), NSScreen::screens(thread));
        let with_pointer = screens.iter().find(|screen| contains(screen.frame(), pointer));
        let Some(screen) = with_pointer.or_else(|| NSScreen::mainScreen(thread)) else { return };
        let area = screen.visibleFrame();
        // macOS counts from the bottom.
        let from_top = Area { x: area.origin.x, y: 0.0, width: area.size.width, height: area.size.height };
        let width = self.frame().size.width;
        let (x, y) = self.ivars().position.get().origin(width, from_top, self.ivars().row);
        let bottom = area.origin.y + area.size.height - y - BadgePosition::BADGE_HEIGHT;
        self.setFrameOrigin(NSPoint::new(x, bottom));
        self.note_scale(&screen);
    }

    fn note_scale(&self, screen: &NSScreen) {
        self.ivars().scale.store((screen.backingScaleFactor() as f32).to_bits(), Ordering::Relaxed);
    }

    fn show(&self, picture: &Pixmap, width: f64, button: Option<Shape>) {
        self.set_width(width);
        if let Some(layer) = self.contentView().and_then(|view| view.layer()) {
            // SAFETY: a layer takes images.
            unsafe { layer.setContents(picture::image(picture).as_deref().map(AsRef::as_ref)) };
        }
        self.show_button(button);
        if !self.isVisible() {
            self.orderFrontRegardless();
        }
        // The shadow follows what is drawn, but only when it is told to.
        self.invalidateShadow();
        if let Some(screen) = self.screen() {
            self.note_scale(&screen);
        }
    }

    /// Changes away from the edge of the screen that the badge is at.
    fn set_width(&self, width: f64) {
        let mut frame = self.frame();
        if (frame.size.width - width).abs() < f64::EPSILON {
            return;
        }
        // Before its first picture, it isn't at an edge yet.
        let is_placed = self.isVisible();
        frame.origin.x += self.ivars().position.get().alignment() * (frame.size.width - width);
        frame.size.width = width;
        self.setFrame_display(frame, true);
        if !is_placed {
            self.place();
        }
    }

    /// The picture shows the button. This one takes the clicks, and tells people who can't see the picture about it.
    fn show_button(&self, shape: Option<Shape>) {
        let mut button = self.ivars().button.borrow_mut();
        let Some(shape) = shape else {
            if let Some(button) = button.take() {
                button.removeFromSuperview();
            }
            return;
        };
        let button = button.get_or_insert_with(|| self.add_button());
        let bottom = BadgePosition::BADGE_HEIGHT - f64::from(shape.y + shape.height);
        let size = NSSize::new(f64::from(shape.width), f64::from(shape.height));
        button.setFrame(NSRect::new(NSPoint::new(f64::from(shape.x), bottom), size));
    }

    fn add_button(&self) -> Retained<StopButton> {
        let button = StopButton::new(first_thread());
        button.setTransparent(true);
        button.setToolTip(Some(&NSString::from_str("Stop recording and save the meeting")));
        // SAFETY: the panel owns the button, and has this method.
        unsafe {
            button.setTarget(Some(self));
            button.setAction(Some(sel!(stopRecording:)));
            let () = msg_send![&button, setAccessibilityLabel: &*NSString::from_str("Stop recording")];
        }
        if let Some(view) = self.contentView() {
            view.addSubview(&button);
        }
        button
    }
}

fn contains(area: NSRect, point: NSPoint) -> bool {
    (area.origin.x..area.origin.x + area.size.width).contains(&point.x)
        && (area.origin.y..area.origin.y + area.size.height).contains(&point.y)
}

define_class!(
    /// Works with the first click, although Tom isn't the active app.
    // SAFETY: NSButton has no rules that this breaks, and it has no Drop.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    struct StopButton;

    impl StopButton {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _: Option<&NSEvent>) -> bool {
            true
        }
    }
);

impl StopButton {
    fn new(thread: MainThreadMarker) -> Retained<Self> {
        let empty = NSRect::new(NSPoint::ZERO, NSSize::ZERO);
        // SAFETY: this is the initialiser that NSButton wants to be called.
        unsafe { msg_send![super(Self::alloc(thread).set_ivars(())), initWithFrame: empty] }
    }
}
