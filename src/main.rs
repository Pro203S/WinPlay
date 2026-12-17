#![windows_subsystem = "windows"]

mod name_field;
mod receiver;
mod settings;
mod startup;
mod tray;
mod ui;

use gpui::{prelude::*, *};
use name_field::NameField;
use receiver::{Event, Phase, Picture, Receiver};
use settings::Settings;
use std::borrow::Cow;
use std::time::{Duration, Instant};
use windows_sys::Win32::{Foundation::*, System::Threading::CreateMutexW, UI::WindowsAndMessaging::*};
use windows_sys::w;

struct Form {
    field: Entity<NameField>,
    size: String,
    expanded: bool,
    startup: bool,
    initial_startup: bool,
    tray: bool,
    error: &'static str,
}

struct WinPlay {
    focus: FocusHandle,
    settings: Settings,
    form: Option<Form>,
    help: Option<String>,
    receiver: Receiver,
    phase: Phase,
    deadline: Option<Instant>,
    port: u16,
    device: String,
    picture: Option<Picture>,
    fullscreen_on_connect: bool,
    fullscreen_exit_visible: bool,
    menu: bool,
    frames: u32,
    fps: u32,
    last_sample: Instant,
}

impl WinPlay {
    fn new(window: &mut Window, login: bool, cx: &mut Context<Self>) -> Self {
        ui::titlebar::install(window);
        let focus = cx.focus_handle();
        focus.focus(window);
        let mut settings = Settings::load();
        if settings.tray {
            settings.tray = tray::enable(window);
            if settings.tray && login {
                unsafe { ShowWindowAsync(ui::titlebar::hwnd(window), SW_HIDE); }
            }
        }
        let mut receiver = Receiver::default();
        receiver.restart();
        cx.spawn_in(window, async move |view, cx| {
            let mut delay = 0;
            loop {
                cx.background_executor().timer(Duration::from_millis(delay)).await;
                let Ok(live) = view.update_in(cx, Self::tick) else { break };
                delay = if live { 8 } else { 50 };
            }
        }).detach();
        Self {
            focus,
            settings,
            form: None,
            help: None,
            receiver,
            phase: Phase::Starting,
            deadline: None,
            port: 0,
            device: String::new(),
            picture: None,
            fullscreen_on_connect: true,
            fullscreen_exit_visible: false,
            menu: false,
            frames: 0,
            fps: 0,
            last_sample: Instant::now(),
        }
    }

    fn transition(&mut self, phase: Phase, window: &mut Window) {
        self.deadline = match phase {
            Phase::Pairing(_) => Some(Instant::now() + Duration::from_secs(90)),
            Phase::Connecting => Some(Instant::now() + Duration::from_secs(30)),
            _ => None,
        };
        if phase != Phase::Live {
            self.menu = false;
            if let Some(previous) = self.picture.take() {
                let _ = window.drop_image(previous.image);
            }
        }
        if phase == Phase::Starting {
            self.fullscreen_on_connect = true;
            self.port = 0;
            self.device.clear();
        }
        if phase != Phase::Waiting {
            self.form = None;
            self.help = None;
            self.focus.focus(window);
        }
        if matches!(phase, Phase::Pairing(_) | Phase::Error(_)) || (phase == Phase::Live && self.phase != Phase::Paused) {
            tray::show_if_hidden(window);
        }
        self.phase = phase;
    }

    fn restart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.transition(Phase::Starting, window);
        self.receiver.restart();
        cx.notify();
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            self.restart(window, cx);
        }
        if let Some(event) = self.receiver.poll(&self.settings) {
            match event {
                Event::Port(port) => {
                    self.port = port;
                    if self.phase == Phase::Starting {
                        self.transition(Phase::Waiting, window);
                    }
                }
                Event::Device(name) => {
                    self.device = name;
                    self.transition(Phase::Connecting, window);
                }
                Event::Phase(phase) => self.transition(phase, window),
                Event::Picture(frame) => {
                    if self.phase != Phase::Live {
                        self.transition(Phase::Live, window);
                        if std::mem::take(&mut self.fullscreen_on_connect) && !window.is_fullscreen() {
                            window.toggle_fullscreen();
                        }
                        self.last_sample = Instant::now();
                        self.frames = 0;
                        self.fps = 0;
                    }
                    if let Some(previous) = self.picture.replace(frame) {
                        let _ = window.drop_image(previous.image);
                    }
                    self.frames += 1;
                    let seconds = self.last_sample.elapsed().as_secs_f32();
                    if seconds >= 1. {
                        self.fps = (self.frames as f32 / seconds).round() as u32;
                        self.last_sample = Instant::now();
                        self.frames = 0;
                    }
                }
            }
            cx.notify();
        }
        // GPUI can only leave fullscreen once the tray window is visible again.
        if self.phase != Phase::Live && window.is_fullscreen() && tray::is_visible(window) {
            window.toggle_fullscreen();
        }
        let exit_visible = self.phase == Phase::Live && window.is_fullscreen() && tray::is_visible(window) && ui::cursor_near_fullscreen_exit(window);
        if self.fullscreen_exit_visible != exit_visible {
            self.fullscreen_exit_visible = exit_visible;
            cx.notify();
        }
        self.phase == Phase::Live
    }

    fn edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = cx.new(|cx| NameField::new(self.settings.name.clone(), cx));
        let startup = startup::enabled().unwrap_or(false);
        self.form = Some(Form { field, size: self.settings.size.clone(), expanded: false, startup, initial_startup: startup, tray: self.settings.tray, error: "" });
        self.focus.focus(window);
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &mut self.form else { return };
        let name = form.field.read(cx).text.trim().to_owned();
        cx.notify();
        if !settings::valid_name(&name) {
            form.error = "Use letters, numbers, spaces or _()- within 48 bytes.";
            return;
        }
        let restart = self.settings.name != name || self.settings.size != form.size;
        let next = Settings { name, size: form.size.clone(), tray: form.tray, ..self.settings.clone() };
        let enabling_tray = next.tray && !self.settings.tray;
        if enabling_tray && !tray::enable(window) {
            form.error = "Could not add the system tray icon.";
            return;
        }
        let changed = restart || next.tray != self.settings.tray;
        if changed && next.save().is_err() {
            if enabling_tray {
                tray::disable(ui::titlebar::hwnd(window));
            }
            form.error = "Could not save settings.";
            return;
        }
        if form.initial_startup != form.startup && startup::set(form.startup).is_err() {
            if enabling_tray {
                tray::disable(ui::titlebar::hwnd(window));
            }
            if changed {
                let _ = self.settings.save();
            }
            form.error = "Could not update Windows startup.";
            return;
        }
        if self.settings.tray && !next.tray {
            tray::disable(ui::titlebar::hwnd(window));
        }
        self.settings = next;
        self.form = None;
        self.focus.focus(window);
        if restart {
            self.restart(window, cx);
        }
    }

    fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.tray && matches!(self.phase, Phase::Connecting | Phase::Pairing(_) | Phase::Live | Phase::Paused) {
            self.restart(window, cx);
        }
        unsafe { PostMessageW(ui::titlebar::hwnd(window), WM_CLOSE, 0, 0); }
    }

    fn toggle_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = false;
        window.toggle_fullscreen();
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if event.is_held {
            return;
        }
        if let Some(form) = &mut self.form {
            match key {
                "escape" if form.expanded => form.expanded = false,
                "escape" => {
                    self.form = None;
                    self.focus.focus(window);
                }
                "tab" => form.field.read(cx).focus.focus(window),
                "enter" => self.save(window, cx),
                _ => return,
            }
        } else if key == "escape" {
            if self.help.is_some() {
                self.help = None;
            } else if self.menu {
                self.menu = false;
            } else if window.is_fullscreen() {
                window.toggle_fullscreen();
            } else if matches!(self.phase, Phase::Pairing(_) | Phase::Connecting | Phase::Paused) {
                self.restart(window, cx);
            }
        } else if key == "f11" && self.phase == Phase::Live {
            self.toggle_fullscreen(window, cx);
        } else if self.help.is_none() && self.phase == Phase::Live && (key == "menu" || (event.keystroke.modifiers.shift && key == "f10")) {
            self.menu = true;
        } else if key == "f1" && !self.menu {
            if self.help.take().is_none() {
                let interfaces = if_addrs::get_if_addrs().unwrap_or_default();
                let addresses = interfaces.iter().map(|interface| interface.ip()).filter(|ip| ip.is_ipv4() && !ip.is_loopback()).map(|ip| ip.to_string()).collect::<Vec<_>>();
                self.help = Some(addresses.join(" · "));
            }
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }
}

fn main() {
    let login = std::env::args_os().skip(1).any(|arg| arg == "--startup");
    // Keep the named handle open for the life of this process.
    unsafe {
        let lock = CreateMutexW(std::ptr::null(), 0, w!("Local\\WinPlay.Receiver"));
        if !lock.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            let window = FindWindowW(w!("Zed::Window"), w!("WinPlay"));
            if !login && !window.is_null() {
                tray::activate_existing(window);
            }
            return;
        }
    }

    Application::new().with_assets(ui::Icons).run(move |cx| {
        cx.text_system().add_fonts(vec![Cow::Borrowed(include_bytes!("../PretendardVariable.ttf"))]).expect("Could not load Pretendard Variable");
        cx.on_window_closed(|cx| cx.quit()).detach();
        let dimensions = size(ui::scaled(446.).round(), ui::scaled(288.).round());
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, dimensions, cx))),
            window_min_size: Some(dimensions),
            focus: !login,
            titlebar: Some(TitlebarOptions { title: Some("WinPlay".into()), appears_transparent: true, ..Default::default() }),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| cx.new(|cx| WinPlay::new(window, login, cx))).expect("Could not open WinPlay");
        if !login {
            cx.activate(true);
        }
    });
}
