use std::cell::RefCell;

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::StandardItem;
use tom_core::accent_color::Rgb;

use crate::icon::Icon;
use crate::main_loop::on_first_thread;
use crate::tray::{MenuItem, TrayEvent};

/// Desktops choose the size that suits their bar.
const SIZES: [f32; 4] = [18.0, 22.0, 36.0, 48.0];

pub struct Tray {
    /// Nothing on a desktop without a place for such icons.
    handle: Option<Handle<Item>>,
}

thread_local! {
    static ON_EVENT: RefCell<Option<Box<dyn Fn(TrayEvent)>>> = const { RefCell::new(None) };
}

/// Tells the first thread what the user does with the menu.
fn report(event: TrayEvent) {
    on_first_thread(move || {
        ON_EVENT.with_borrow(|on_event| {
            if let Some(on_event) = on_event {
                on_event(event);
            }
        });
    });
}

struct Item {
    icon: Option<Icon>,
    menu: Vec<MenuItem>,
}

impl Tray {
    pub fn new(on_event: impl Fn(TrayEvent) + 'static) -> Self {
        ON_EVENT.set(Some(Box::new(on_event)));
        let item = Item { icon: None, menu: Vec::new() };
        // The bar of the desktop may start after Tom.
        Self { handle: item.assume_sni_available(true).spawn().ok() }
    }

    pub fn show(&self, icon: &Icon) {
        let icon = *icon;
        self.change(move |item| item.icon = Some(icon));
    }

    pub fn set_menu(&self, items: &[MenuItem]) {
        let items = items.to_vec();
        self.change(move |item| item.menu = items);
    }

    fn change(&self, change: impl FnOnce(&mut Item)) {
        if let Some(handle) = &self.handle {
            handle.update(change);
        }
    }
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        "tom".to_owned()
    }

    fn title(&self) -> String {
        self.icon.map_or("Tom", |icon| icon.name()).to_owned()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let Some(icon) = self.icon else { return Vec::new() };
        SIZES.iter().map(|&size| picture(&icon, size)).collect()
    }

    fn activate(&mut self, _: i32, _: i32, _: Option<String>) {
        report(TrayEvent::Clicked);
    }

    fn menu_about_to_show(&mut self) {
        report(TrayEvent::Opens);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        self.menu.iter().map(menu_item).collect()
    }
}

fn picture(icon: &Icon, size: f32) -> ksni::Icon {
    // Almost all desktops have a dark bar at the edge of the screen.
    let picture = icon.draw(Rgb::hex(0xF4_F3F1), size);
    let colors = picture.pixels().iter().map(tiny_skia::PremultipliedColorU8::demultiply);
    let data = colors.flat_map(|color| [color.alpha(), color.red(), color.green(), color.blue()]).collect();
    ksni::Icon { width: picture.width() as i32, height: picture.height() as i32, data }
}

fn menu_item(item: &MenuItem) -> ksni::MenuItem<Item> {
    match item {
        MenuItem::Separator => ksni::MenuItem::Separator,
        MenuItem::Text(text) => StandardItem { label: label(text), enabled: false, ..StandardItem::default() }.into(),
        MenuItem::Action { id, title, .. } => {
            let id = *id;
            let activate = Box::new(move |_: &mut Item, _| report(TrayEvent::Chosen(id)));
            StandardItem { label: label(title), activate, ..StandardItem::default() }.into()
        }
    }
}

/// An underscore marks the letter that chooses an item.
fn label(text: &str) -> String {
    text.replace('_', "__")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icon::{DictationState, Mark};

    #[test]
    fn gives_every_pixel_its_own_colour() {
        let icon = Icon { dictation: DictationState::None, mark: Mark::Recording, accent: Rgb::hex(0xF4_7C20) };
        let picture = picture(&icon, 36.0);
        assert_eq!(picture.data.len(), 36 * 36 * 4);
        assert!(picture.data.as_chunks::<4>().0.contains(&[0xFF, 0xF4, 0x7C, 0x20]));
        assert!(picture.data.as_chunks::<4>().0.iter().any(|pixel| pixel[0] == 0));
    }
}
