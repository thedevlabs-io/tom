use std::rc::Rc;
use std::time::Instant;

use egui::{Context, ViewportId};
use egui_winit::accesskit_winit;
use tom_core::keys::Key;
use tom_core::process;
use tom_core::settings::Appearance;
use tom_system::desktop;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::PhysicalKey;
use winit::window::{Theme, Window, WindowAttributes, WindowId};

use crate::app::{App, Stores, WindowAction};
use crate::painter::Painter;
use crate::surface::Surface;
use crate::theme::install_fonts;
use crate::window_look;

const USUAL_SIZE: LogicalSize<f64> = LogicalSize::new(960.0, 660.0);
const SMALLEST_SIZE: LogicalSize<f64> = LogicalSize::new(780.0, 540.0);
/// The letters that are on the screen are kept in one picture, which is this wide.
const LARGEST_TEXTURE: usize = 2048;

enum Event {
    /// Something wants to be drawn, now or then.
    Repaint(Instant),
    Accessibility(accesskit_winit::Event),
    /// The fn key of a Mac went down or up.
    FnKey(bool),
}

impl From<accesskit_winit::Event> for Event {
    fn from(event: accesskit_winit::Event) -> Self {
        Self::Accessibility(event)
    }
}

/// Shows Tom's window until the user closes it.
pub fn run() -> ! {
    let mut builder = EventLoop::with_user_event();
    window_look::prepare(&mut builder);
    let event_loop = builder.build().expect("this computer has a screen");
    let context = Context::default();
    install_fonts(&context);
    let proxy = event_loop.create_proxy();
    let repaint = proxy.clone();
    context.set_request_repaint_callback(move |info| {
        // Without a loop there is nothing left to draw on.
        drop(repaint.send_event(Event::Repaint(Instant::now() + info.delay)));
    });
    let keys = proxy.clone();
    window_look::watch_fn_key(move |is_down| drop(keys.send_event(Event::FnKey(is_down))));
    let (app, updater) = App::new(&context, Stores::standard());
    updater.listen_to_waiting_app();
    let mut runner = Runner {
        context,
        app,
        proxy,
        painter: Painter::default(),
        open: None,
        modifiers: Vec::new(),
        next_repaint: None,
    };
    drop(event_loop.run_app(&mut runner));
    process::end_at_once()
}

struct Runner {
    context: Context,
    app: App,
    proxy: EventLoopProxy<Event>,
    painter: Painter,
    open: Option<OpenWindow>,
    /// The modifier keys that are down, for picking a shortcut.
    modifiers: Vec<Key>,
    next_repaint: Option<Instant>,
}

struct OpenWindow {
    window: Rc<Window>,
    surface: Surface,
    state: egui_winit::State,
    /// What the system knows about the look of the window, and whether that is dark.
    look: Option<(Appearance, bool)>,
}

impl ApplicationHandler<Event> for Runner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title("Tom")
            .with_inner_size(USUAL_SIZE)
            .with_min_inner_size(SMALLEST_SIZE);
        self.open(event_loop, window_look::with_look(attributes));
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        match event {
            Event::Repaint(time) => self.repaint_at(event_loop, time),
            Event::Accessibility(event) => self.handle_accessibility(event),
            Event::FnKey(is_down) if self.app.options.picking.is_some() => {
                self.take_key("Fn", is_down);
                self.request_redraw();
            }
            Event::FnKey(_) => {}
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match &event {
            WindowEvent::RedrawRequested => return self.draw(event_loop),
            WindowEvent::CloseRequested => {
                if self.app.may_close() {
                    event_loop.exit();
                }
            }
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } if self.app.options.picking.is_some() => {
                if let PhysicalKey::Code(code) = event.physical_key
                    && !event.repeat
                {
                    // Both use the names of the web standard.
                    self.take_key(&format!("{code:?}"), event.state == ElementState::Pressed);
                }
                return self.request_redraw();
            }
            WindowEvent::Focused(is_focused) => self.notice_focus(*is_focused),
            _ => {}
        }
        if let Some(open) = &mut self.open
            && open.state.on_window_event(&open.window, &event).repaint
        {
            open.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.next_repaint.is_some_and(|time| time <= Instant::now()) {
            self.next_repaint = None;
            event_loop.set_control_flow(ControlFlow::Wait);
            self.request_redraw();
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.app.save_drafts();
    }
}

impl Runner {
    fn open(&mut self, event_loop: &ActiveEventLoop, attributes: WindowAttributes) {
        // Screen readers have to know about the window before it appears.
        let window = event_loop.create_window(attributes.with_visible(false)).expect("the system can open a window");
        let window = Rc::new(window);
        let scale = Some(window.scale_factor() as f32);
        let theme = window.theme();
        let mut state = egui_winit::State::new(
            self.context.clone(),
            ViewportId::ROOT,
            &window,
            scale,
            theme,
            Some(LARGEST_TEXTURE),
        );
        state.init_accesskit(event_loop, &window, self.proxy.clone());
        self.open = Some(OpenWindow { surface: Surface::new(&window), state, look: None, window });
        self.draw(event_loop);
        if let Some(open) = &self.open {
            open.window.set_visible(true);
            open.window.focus_window();
        }
    }

    fn draw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(open) = &mut self.open else { return };
        let size = open.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let app = &mut self.app;
        let (mut actions, mut is_over) = (Vec::new(), false);
        let mut output = self.context.run_ui(open.state.take_egui_input(&open.window), |ui| {
            actions.extend(app.take_updates(ui.input(|input| input.time)));
            is_over |= app.show(ui);
        });
        open.use_look(app.options.settings.appearance, app.is_dark(&self.context));
        let scale = output.pixels_per_point;
        let shapes = self.context.tessellate(std::mem::take(&mut output.shapes), scale);
        self.painter.update(&mut output.textures_delta);
        let painter = &self.painter;
        open.surface.draw(size.width, size.height, |canvas| painter.paint(canvas, &shapes, scale));
        self.painter.forget(&mut output.textures_delta);
        open.state.handle_platform_output(&open.window, output.platform_output);
        if actions.contains(&WindowAction::ComeToFront) {
            open.come_to_front();
        }
        if is_over || actions.contains(&WindowAction::Close) {
            event_loop.exit();
        }
    }

    fn repaint_at(&mut self, event_loop: &ActiveEventLoop, time: Instant) {
        if time <= Instant::now() {
            self.request_redraw();
        } else if self.next_repaint.is_none_or(|next| time < next) {
            self.next_repaint = Some(time);
            event_loop.set_control_flow(ControlFlow::WaitUntil(time));
        }
    }

    fn request_redraw(&self) {
        if let Some(open) = &self.open {
            open.window.request_redraw();
        }
    }

    fn handle_accessibility(&mut self, event: accesskit_winit::Event) {
        let Some(open) = &mut self.open else { return };
        match event.window_event {
            accesskit_winit::WindowEvent::InitialTreeRequested => self.context.enable_accesskit(),
            accesskit_winit::WindowEvent::ActionRequested(request) => open.state.on_accesskit_action_request(request),
            accesskit_winit::WindowEvent::AccessibilityDeactivated => self.context.disable_accesskit(),
        }
        open.window.request_redraw();
    }

    // MARK: - Keys and focus

    fn take_key(&mut self, code: &str, is_pressed: bool) {
        let Some(key) = Key::with_code(code) else { return };
        self.modifiers.retain(|other| *other != key);
        let others = self.modifiers.clone();
        if is_pressed && key.is_modifier() {
            self.modifiers.push(key);
        }
        let is_down = |modifier| others.iter().any(|other| other.modifier() == Some(modifier));
        self.app.options.take_key(key, is_pressed, is_down);
    }

    fn notice_focus(&mut self, is_focused: bool) {
        self.modifiers.clear();
        if is_focused {
            self.app.options.look_again();
        } else {
            // Otherwise the shortcuts would stay off while the user is in another app.
            self.app.options.stop_picking();
        }
    }
}

impl OpenWindow {
    fn use_look(&mut self, appearance: Appearance, is_dark: bool) {
        if self.look.replace((appearance, is_dark)) == Some((appearance, is_dark)) {
            return;
        }
        // On Linux, the toolkit may have to draw the frame of the window, and doesn't know what the desktop prefers.
        let follows_system = appearance == Appearance::System && !cfg!(target_os = "linux");
        let theme = if is_dark { Theme::Dark } else { Theme::Light };
        self.window.set_theme((!follows_system).then_some(theme));
        self.window.request_redraw();
    }

    fn come_to_front(&self) {
        self.window.set_minimized(false);
        desktop::come_to_front();
        self.window.focus_window();
    }
}
