use std::rc::Rc;
use std::time::Instant;

use egui::{Context, OutputCommand, ViewportId};
use egui_winit::accesskit_winit;
use tom_core::keys::Key;
use tom_core::process;
use tom_core::settings::{Appearance, WindowPlace};
use tom_system::clipboard;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, Position};
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{NativeKeyCode, PhysicalKey};
use winit::window::{Theme, Window, WindowAttributes, WindowId};

use crate::app::{App, Stores, WindowAction};
use crate::painter::Painter;
use crate::surface::Surface;
use crate::theme::install_fonts;
use crate::window_look;

const USUAL_SIZE: LogicalSize<f64> = LogicalSize::new(960.0, 660.0);
const SMALLEST_SIZE: LogicalSize<f64> = LogicalSize::new(780.0, 540.0);
/// In pixels, or in points on a Mac. The user has to be able to take hold of the window.
const SMALLEST_VISIBLE_PART: i32 = 100;
/// The letters that are on the screen are kept in one picture, which is this wide.
const LARGEST_TEXTURE: usize = 2048;

enum Event {
    /// Something wants to be drawn, now or then.
    Repaint(Instant),
    /// Something happened outside the window. This doesn't come with `Repaint`, because Windows draws nothing of a minimised
    /// window, and the toolkit asks only once until something is drawn.
    Updated,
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
    let window = proxy.clone();
    let (app, updater) = App::new(move || drop(window.send_event(Event::Updated)), Stores::standard());
    updater.listen_to_waiting_app();
    let mut runner = Runner {
        context,
        app,
        proxy,
        painter: Painter::default(),
        open: None,
        modifiers: Vec::new(),
        next_repaint: None,
        start: Instant::now(),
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
    start: Instant,
}

/// How many pixels are one unit of the places that count for all screens together. Those of a Mac may have different densities,
/// so macOS counts in points.
fn unit(screen_scale: f64) -> f64 {
    if cfg!(target_os = "macos") { screen_scale } else { 1.0 }
}

fn is_on_a_screen(event_loop: &ActiveEventLoop, (x, y): (i32, i32)) -> bool {
    event_loop.available_monitors().any(|screen| {
        let unit = unit(screen.scale_factor());
        let corner: LogicalPosition<i32> = screen.position().to_logical(unit);
        let size: LogicalSize<i32> = screen.size().to_logical(unit);
        (corner.x..corner.x + size.width - SMALLEST_VISIBLE_PART).contains(&x)
            && (corner.y..corner.y + size.height - SMALLEST_VISIBLE_PART).contains(&y)
    })
}

/// The name of a key in the web standard. The toolkit uses the same ones, but has none for the key with the § of a Mac.
fn key_code(key: PhysicalKey) -> String {
    match key {
        PhysicalKey::Code(code) => format!("{code:?}"),
        PhysicalKey::Unidentified(NativeKeyCode::MacOS(0x0A)) => "IntlBackslash".to_owned(),
        PhysicalKey::Unidentified(_) => String::new(),
    }
}

/// On Linux, a copied text goes away with its window. This leaves it to the program that also keeps the texts of dictations.
fn keep_copied_text(output: &mut egui::PlatformOutput) {
    if cfg!(target_os = "linux") {
        output.commands.retain(|command| match command {
            OutputCommand::CopyText(text) => clipboard::copy(text).is_err(),
            _ => true,
        });
    }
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
        let mut attributes = Window::default_attributes()
            .with_title("Tom")
            .with_inner_size(USUAL_SIZE)
            .with_min_inner_size(SMALLEST_SIZE);
        if let Some(place) = self.app.options.settings.window_place {
            attributes = attributes.with_inner_size(LogicalSize::new(place.width, place.height));
            // A screen that isn't there any more must not take the window with it.
            if let Some((x, y)) = place.corner.filter(|corner| is_on_a_screen(event_loop, *corner)) {
                attributes = attributes.with_position(if cfg!(target_os = "macos") {
                    Position::from(LogicalPosition::new(x, y))
                } else {
                    Position::from(PhysicalPosition::new(x, y))
                });
            }
        }
        self.open(event_loop, window_look::with_look(attributes));
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        match event {
            Event::Repaint(time) => self.repaint_at(event_loop, time),
            Event::Updated => {
                let actions = self.app.take_updates(self.now());
                self.request_redraw();
                self.perform(event_loop, &actions);
            }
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
                if !event.repeat {
                    self.take_key(&key_code(event.physical_key), event.state == ElementState::Pressed);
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
        if let Some(place) = self.open.as_ref().and_then(OpenWindow::place) {
            self.app.options.change(|settings| settings.window_place = Some(place));
        }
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
            window_look::focus(&open.window);
        }
    }

    fn draw(&mut self, event_loop: &ActiveEventLoop) {
        let now = self.now();
        let Some(open) = &mut self.open else { return };
        let size = open.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let app = &mut self.app;
        let mut is_over = false;
        let mut input = open.state.take_egui_input(&open.window);
        input.time = Some(now);
        let mut output = self.context.run_ui(input, |ui| is_over |= app.show(ui));
        open.use_look(app.options.settings.appearance, app.is_dark(&self.context));
        let scale = output.pixels_per_point;
        let shapes = self.context.tessellate(std::mem::take(&mut output.shapes), scale);
        self.painter.update(&mut output.textures_delta);
        let painter = &self.painter;
        open.surface.draw(size.width, size.height, |canvas| painter.paint(canvas, &shapes, scale));
        self.painter.forget(&mut output.textures_delta);
        keep_copied_text(&mut output.platform_output);
        open.state.handle_platform_output(&open.window, output.platform_output);
        if is_over {
            event_loop.exit();
        }
    }

    fn perform(&self, event_loop: &ActiveEventLoop, actions: &[WindowAction]) {
        if let Some(open) = &self.open
            && actions.contains(&WindowAction::ComeToFront)
        {
            open.window.set_minimized(false);
            window_look::focus(&open.window);
        }
        if actions.contains(&WindowAction::Close) {
            event_loop.exit();
        }
    }

    /// In seconds, as the pages count.
    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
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

    /// Not of a window that fills the screen or is minimised.
    fn place(&self) -> Option<WindowPlace> {
        let size = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        let is_usual = !self.window.is_maximized()
            && self.window.fullscreen().is_none()
            && self.window.is_minimized() != Some(true)
            && size.width >= SMALLEST_SIZE.width;
        let corner = self.window.outer_position().ok().map(|corner| {
            let corner: LogicalPosition<i32> = corner.to_logical(unit(self.window.scale_factor()));
            (corner.x, corner.y)
        });
        is_usual.then_some(WindowPlace { corner, width: size.width, height: size.height })
    }
}
