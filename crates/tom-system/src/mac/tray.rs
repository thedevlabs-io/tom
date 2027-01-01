use std::cell::RefCell;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSGraphicsContext, NSImage, NSMenu, NSMenuDelegate,
    NSMenuItem, NSSquareStatusItemLength, NSStatusBar, NSStatusItem,
};
use objc2_core_graphics::CGContext;
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSRect, NSSize, NSString};
use tom_core::accent_color::Rgb;

use super::main_loop::first_thread;
use super::picture;
use crate::icon::{Icon, SIZE};
use crate::tray::{MenuItem, TrayEvent};

/// How many pixels a point has on the sharpest screens. macOS makes the icon smaller for the others.
const SHARPEST: f32 = 2.0;

pub struct Tray {
    item: Retained<NSStatusItem>,
    menu: Retained<NSMenu>,
    listener: Retained<Listener>,
}

impl Tray {
    pub fn new(on_event: impl Fn(TrayEvent) + 'static) -> Self {
        let thread = first_thread();
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSSquareStatusItemLength);
        let menu = NSMenu::new(thread);
        let listener = Listener::new(thread, Box::new(on_event));
        menu.setDelegate(Some(ProtocolObject::from_ref(&*listener)));
        item.setMenu(Some(&menu));
        Self { item, menu, listener }
    }

    pub fn show(&self, icon: &Icon) {
        let Some(button) = self.item.button(first_thread()) else { return };
        let size = NSSize::new(f64::from(SIZE), f64::from(SIZE));
        let drawn = *icon;
        // macOS asks for it again when the menu bar turns dark or light.
        let draw = RcBlock::new(move |area: NSRect| Bool::new(draw(&drawn, area).is_some()));
        let image = NSImage::imageWithSize_flipped_drawingHandler(size, false, &draw);
        image.setTemplate(icon.is_plain());
        button.setImage(Some(&image));
        // SAFETY: the method takes a text.
        let () = unsafe { msg_send![&button, setAccessibilityLabel: &*NSString::from_str(icon.name())] };
    }

    pub fn set_menu(&self, items: &[MenuItem]) {
        let thread = first_thread();
        self.menu.removeAllItems();
        for item in items {
            self.menu.addItem(&self.menu_item(item, thread));
        }
    }

    fn menu_item(&self, item: &MenuItem, thread: MainThreadMarker) -> Retained<NSMenuItem> {
        let (title, detail, id) = match item {
            MenuItem::Separator => return NSMenuItem::separatorItem(thread),
            MenuItem::Text(title) => (title, None, None),
            MenuItem::Action { id, title, detail } => (title, detail.as_ref(), Some(*id)),
        };
        let item = NSMenuItem::new(thread);
        item.setTitle(&NSString::from_str(title));
        item.setSubtitle(detail.map(|detail| NSString::from_str(detail)).as_deref());
        if let Some(id) = id {
            item.setTag(id as isize);
            // SAFETY: the listener lives as long as the menu, and has this method.
            unsafe {
                item.setTarget(Some(&self.listener));
                item.setAction(Some(sel!(choose:)));
            }
        }
        item
    }
}

fn draw(icon: &Icon, area: NSRect) -> Option<()> {
    // macOS colours a plain icon to suit the menu bar. It has to be black for that.
    let ink = if icon.is_plain() || !is_dark() { Rgb::BLACK } else { Rgb::WHITE };
    let picture = picture::image(&icon.draw(ink, SIZE * SHARPEST))?;
    let context = NSGraphicsContext::currentContext()?.CGContext();
    CGContext::draw_image(Some(&context), area, Some(&picture));
    Some(())
}

/// Whether what is being drawn right now is on a dark background.
fn is_dark() -> bool {
    // SAFETY: the names are constants of the system.
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    let appearance = NSAppearance::currentDrawingAppearance();
    appearance
        .bestMatchFromAppearancesWithNames(&NSArray::from_slice(&[light, dark]))
        .is_some_and(|name| &*name == dark)
}

type OnEvent = Box<dyn Fn(TrayEvent)>;

define_class!(
    // SAFETY: NSObject has no rules for its subclasses, and this one has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = RefCell<OnEvent>]
    struct Listener;

    impl Listener {
        #[unsafe(method(choose:))]
        fn choose(&self, item: &NSMenuItem) {
            self.report(TrayEvent::Chosen(item.tag() as u32));
        }
    }

    unsafe impl NSObjectProtocol for Listener {}

    unsafe impl NSMenuDelegate for Listener {
        #[unsafe(method(menuNeedsUpdate:))]
        fn needs_update(&self, _: &NSMenu) {
            self.report(TrayEvent::Opens);
        }

        #[unsafe(method(menuDidClose:))]
        fn did_close(&self, _: &NSMenu) {
            self.report(TrayEvent::Closed);
        }
    }
);

impl Listener {
    fn new(thread: MainThreadMarker, on_event: OnEvent) -> Retained<Self> {
        let listener = Self::alloc(thread).set_ivars(RefCell::new(on_event));
        // SAFETY: NSObject's init takes no arguments.
        unsafe { msg_send![super(listener), init] }
    }

    fn report(&self, event: TrayEvent) {
        (self.ivars().borrow())(event);
    }
}
