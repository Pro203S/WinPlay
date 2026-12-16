#![windows_subsystem = "windows"]

mod control;
mod name_field;
mod receiver;
mod settings;
mod ui;

use control::{Control, Mode};
use gpui::{prelude::*, *};
use name_field::NameField;
use receiver::{Event, Phase, Picture, Receiver};
use settings::{Mapping, Settings};
use std::borrow::Cow;
use std::time::{Duration, Instant};
use windows_sys::Win32::{Foundation::*, System::Threading::CreateMutexW, UI::WindowsAndMessaging::*};
use windows_sys::w;

struct Form {
    field: Entity<NameField>,
    size: String,
    expanded: bool,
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
    control: Control,
    frames: u32,
    fps: u32,
    last_sample: Instant,
}

impl WinPlay {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        ui::titlebar::install(window);
        let focus = cx.focus_handle();
        focus.focus(window);
        cx.observe_window_activation(window, |app, window, cx| {
            if !window.is_window_active() && app.control.selected.is_some() {
                app.control.stop();
                cx.notify();
            }
        }).detach();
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
            settings: Settings::load(),
            form: None,
            help: None,
            receiver,
            phase: Phase::Starting,
            deadline: None,
            port: 0,
            device: String::new(),
            picture: None,
            control: Control::default(),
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
            self.control.stop();
            if let Some(previous) = self.picture.take() {
                let _ = window.drop_image(previous.image);
            }
            if window.is_fullscreen() {
                window.toggle_fullscreen();
            }
        }
        if phase == Phase::Starting {
            self.port = 0;
            self.device.clear();
        }
        if phase != Phase::Waiting {
            self.form = None;
            self.help = None;
            self.focus.focus(window);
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
                        self.last_sample = Instant::now();
                        self.frames = 0;
                        self.fps = 0;
                    }
                    if let Some(previous) = self.picture.replace(frame) {
                        let current = self.picture.as_ref().unwrap();
                        if (previous.width, previous.height) != (current.width, current.height) && self.control.selected.is_some() {
                            self.control.stop();
                        }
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
        if self.control.poll() {
            if self.control.mode == Mode::Preview {
                self.control.mapping = self.settings.calibration.get(&self.calibration_key()).copied().unwrap_or_default();
            }
            cx.notify();
        }
        self.phase == Phase::Live
    }

    fn edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = cx.new(|cx| NameField::new(self.settings.name.clone(), cx));
        self.form = Some(Form { field, size: self.settings.size.clone(), expanded: false, error: "" });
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
        if self.settings.name == name && self.settings.size == form.size {
            self.form = None;
            self.focus.focus(window);
            return;
        }
        let next = Settings { name, size: form.size.clone(), ..self.settings.clone() };
        if next.save().is_err() {
            form.error = "Could not save settings.";
            return;
        }
        self.settings = next;
        self.restart(window, cx);
    }

    fn calibration_key(&self) -> String {
        let host = self.control.selected.as_ref().map(|host| &host.name);
        let dimensions = self.picture.as_ref().map(|picture| (picture.width, picture.height));
        serde_json::to_string(&(&self.device, host, dimensions)).unwrap()
    }

    fn calibrate_next(&mut self) {
        if let Some(first) = self.control.first {
            if let Some(mapping) = Mapping::fit(first, self.control.cursor) {
                self.save_mapping(mapping);
            } else {
                self.control.calibrate();
                self.control.message = "Invalid points. Align the first target again.";
            }
        } else {
            self.control.first = Some(self.control.cursor);
            self.control.adjust([0.88; 2]);
        }
    }

    fn save_mapping(&mut self, mapping: Mapping) {
        self.control.mapping = mapping;
        self.control.mode = Mode::Preview;
        self.settings.calibration.insert(self.calibration_key(), mapping);
        self.control.message = if self.settings.save().is_ok() { "" } else { "Calibration applies to this session only." };
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if event.is_held && self.control.mode != Mode::Calibrating {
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
            } else if self.control.mode == Mode::Calibrating {
                self.control.mode = Mode::Preview;
                self.control.message = "";
            } else if self.control.mode != Mode::Off {
                self.control.stop();
            } else if window.is_fullscreen() {
                window.toggle_fullscreen();
            } else if matches!(self.phase, Phase::Pairing(_) | Phase::Connecting | Phase::Paused) {
                self.restart(window, cx);
            }
        } else if key == "f11" && self.phase == Phase::Live {
            window.toggle_fullscreen();
        } else if self.control.mode == Mode::Direct {
            self.control.key(key, modifiers, true);
            cx.stop_propagation();
            return;
        } else if self.control.mode == Mode::Calibrating {
            let [x, y] = self.control.cursor;
            let step = if modifiers.shift { 0.01 } else { 0.0005 };
            match key {
                "left" => self.control.adjust([x - step, y]),
                "right" => self.control.adjust([x + step, y]),
                "up" => self.control.adjust([x, y - step]),
                "down" => self.control.adjust([x, y + step]),
                "enter" if !event.is_held => self.calibrate_next(),
                _ => return,
            }
        } else if self.help.is_none() && self.phase == Phase::Live && self.control.mode == Mode::Off && (key == "menu" || (modifiers.shift && key == "f10")) {
            self.control.mode = Mode::Menu;
        } else if key == "f1" && self.control.mode == Mode::Off {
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
    // Keep the named handle open for the life of this process.
    unsafe {
        let lock = CreateMutexW(std::ptr::null(), 0, w!("Local\\WinPlay.Receiver"));
        if !lock.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            let window = FindWindowW(w!("Zed::Window"), w!("WinPlay"));
            if !window.is_null() {
                if IsIconic(window) != 0 {
                    ShowWindow(window, SW_RESTORE);
                }
                SetForegroundWindow(window);
            }
            return;
        }
    }

    Application::new().with_assets(ui::Icons).run(|cx| {
        cx.text_system().add_fonts(vec![Cow::Borrowed(include_bytes!("../PretendardVariable.ttf"))]).expect("Could not load Pretendard Variable");
        cx.on_window_closed(|cx| cx.quit()).detach();
        let dimensions = size(ui::scaled(446.).round(), ui::scaled(288.).round());
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, dimensions, cx))),
            window_min_size: Some(dimensions),
            titlebar: Some(TitlebarOptions { title: Some("WinPlay".into()), appears_transparent: true, ..Default::default() }),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| cx.new(|cx| WinPlay::new(window, cx))).expect("Could not open WinPlay");
        cx.activate(true);
    });
}
