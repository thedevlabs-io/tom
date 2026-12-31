use std::cell::OnceCell;

use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSApplicationTerminateReply};
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSNotification, NSObject, NSObjectProtocol};
use tom_core::process;

use crate::main_loop::{SystemEvent, deliver};

type OnEvent = Box<dyn Fn(SystemEvent)>;

/// How the system names an app that it opened because the user logged in, and where it says so.
const LAUNCHED_AS_LOGIN_ITEM: u32 = u32::from_be_bytes(*b"lgit");
const EVENT_DATA: u32 = u32::from_be_bytes(*b"prdt");

pub fn wake() {
    DispatchQueue::main().exec_async(deliver);
}

pub fn run(on_event: OnEvent) -> ! {
    let thread = first_thread();
    let app = NSApplication::sharedApplication(thread);
    // Tom has no Dock icon, except for its window.
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let delegate = Delegate::new(thread, on_event);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    app.run();
    process::end_at_once()
}

pub(super) fn first_thread() -> MainThreadMarker {
    MainThreadMarker::new().expect("only the first thread of a process may use windows, menus and keys")
}

define_class!(
    // SAFETY: NSObject has no rules for its subclasses, and this one has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = OnceCell<OnEvent>]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _: &NSNotification) {
            self.report(SystemEvent::Launched { is_login: was_opened_at_login() });
        }

        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn should_handle_reopen(&self, _: &NSApplication, _: bool) -> bool {
            self.report(SystemEvent::OpenedAgain);
            false
        }

        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _: &NSApplication) -> NSApplicationTerminateReply {
            self.report(SystemEvent::Quit);
            NSApplicationTerminateReply::TerminateLater
        }
    }
);

impl Delegate {
    fn new(thread: MainThreadMarker, on_event: OnEvent) -> Retained<Self> {
        let delegate = Self::alloc(thread).set_ivars(OnceCell::from(on_event));
        // SAFETY: NSObject's init takes no arguments.
        unsafe { msg_send![super(delegate), init] }
    }

    fn report(&self, event: SystemEvent) {
        if let Some(on_event) = self.ivars().get() {
            on_event(event);
        }
    }
}

fn was_opened_at_login() -> bool {
    let Some(event) = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent() else { return false };
    // SAFETY: the method takes a four-letter code, and may return nothing.
    let data: Option<Retained<NSAppleEventDescriptor>> =
        unsafe { msg_send![&event, paramDescriptorForKeyword: EVENT_DATA] };
    data.is_some_and(|data| data.enumCodeValue() == LAUNCHED_AS_LOGIN_ITEM)
}
