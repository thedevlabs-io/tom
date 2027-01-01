use std::ptr::NonNull;

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{NSApplication, NSEvent, NSEventMask, NSEventModifierFlags, NSMenu, NSMenuItem};
use objc2_foundation::NSString;
use winit::event_loop::EventLoopBuilder;
use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS, WindowAttributesExtMacOS};
use winit::window::{Window, WindowAttributes};

const FN_KEY: u16 = 0x3F;

/// The waiting app has no Dock icon. The window has one for as long as it is open.
pub fn prepare<T>(builder: &mut EventLoopBuilder<T>) {
    builder.with_activation_policy(ActivationPolicy::Regular).with_default_menu(false);
    DispatchQueue::main().exec_async(|| {
        if let Some(thread) = MainThreadMarker::new() {
            NSApplication::sharedApplication(thread).setMainMenu(Some(&menu(thread)));
        }
    });
}

/// Calls back when the fn key goes down or up in the window, because the toolkit says nothing about it.
pub fn watch_fn_key(on_change: impl Fn(bool) + 'static) {
    let handler = RcBlock::new(move |event: NonNull<NSEvent>| {
        // SAFETY: the event lives until the block returns.
        let (code, flags) = unsafe { (event.as_ref().keyCode(), event.as_ref().modifierFlags()) };
        if code == FN_KEY {
            on_change(flags.contains(NSEventModifierFlags::Function));
        }
        event.as_ptr()
    });
    // SAFETY: the block returns the event that it got, which is still valid.
    let monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::FlagsChanged, &handler) };
    // It ends with the process.
    std::mem::forget(monitor);
}

/// Brings the window in front of those of other apps.
pub fn focus(window: &Window) {
    if let Some(thread) = MainThreadMarker::new() {
        NSApplication::sharedApplication(thread).activate();
    }
    window.focus_window();
}

/// The page goes up to the top of the window, below the three buttons.
pub fn with_look(attributes: WindowAttributes) -> WindowAttributes {
    attributes.with_titlebar_transparent(true).with_title_hidden(true).with_fullsize_content_view(true)
}

/// Quitting closes the window, which asks first if a download is going on. Tom itself keeps waiting for its keys.
fn menu(thread: MainThreadMarker) -> Retained<NSMenu> {
    let bar = NSMenu::new(thread);
    let sections: [&[(&str, Sel, &str)]; 2] = [
        &[("Hide Tom", sel!(hide:), "h"), ("Close Tom’s Window", sel!(performClose:), "q")],
        &[("Close", sel!(performClose:), "w"), ("Minimise", sel!(performMiniaturize:), "m")],
    ];
    for (title, items) in ["Tom", "Window"].into_iter().zip(sections) {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(thread), &NSString::from_str(title));
        for (name, action, key) in items {
            // SAFETY: the app and its windows have these methods.
            let item = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(thread),
                    &NSString::from_str(name),
                    Some(*action),
                    &NSString::from_str(key),
                )
            };
            menu.addItem(&item);
        }
        let place = NSMenuItem::new(thread);
        place.setSubmenu(Some(&menu));
        bar.addItem(&place);
    }
    bar
}
