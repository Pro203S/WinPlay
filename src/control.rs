use crate::receiver::{close_child, helper};
use crate::settings::Mapping;
use gpui::{Modifiers, MouseButton, ScrollDelta};
use serde::Deserialize;
use std::io::{self, BufRead, BufReader, Write};
use std::process::Child;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Deserialize)]
pub struct Host {
    id: String,
    pub name: String,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Notice {
    Bluetooth { pc: String },
    Hosts { hosts: Vec<Host> },
    Selected,
    InputError,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Mode {
    #[default]
    Off,
    Menu,
    Pairing,
    Preview,
    Calibrating,
    Direct,
    Error,
}

struct Link {
    child: Option<Child>,
    commands: mpsc::SyncSender<String>,
    events: mpsc::Receiver<Notice>,
    poll_at: Instant,
}

impl Link {
    fn open() -> io::Result<Self> {
        let mut child = helper("WinPlay.Input.exe")?.spawn()?;
        let mut writer = child.stdin.take().unwrap();
        let reader = BufReader::new(child.stdout.take().unwrap());
        let (events_tx, events) = mpsc::channel();
        let (commands, commands_rx) = mpsc::sync_channel::<String>(128);
        thread::spawn(move || {
            for line in reader.lines().map_while(Result::ok) {
                let event = serde_json::from_str(&line).unwrap_or(Notice::InputError);
                if events_tx.send(event).is_err() {
                    break;
                }
            }
        });
        thread::spawn(move || {
            while let Ok(command) = commands_rx.recv() {
                if writeln!(writer, "{command}").is_err() {
                    break;
                }
            }
        });
        Ok(Self { child: Some(child), commands, events, poll_at: Instant::now() })
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        if let Some(child) = self.child.take() {
            close_child(child);
        }
    }
}

#[derive(Default)]
pub struct Control {
    link: Option<Link>,
    pub mode: Mode,
    pub pc: String,
    pub hosts: Vec<Host>,
    pub selected: Option<Host>,
    pub mapping: Mapping,
    pub first: Option<[f32; 2]>,
    pub cursor: [f32; 2],
    pub message: &'static str,
    buttons: u8,
    held: Vec<u8>,
    scroll: f32,
    pending: Option<[f32; 2]>,
}

impl Control {
    pub fn stop(&mut self) {
        *self = Self::default();
    }

    fn fail(&mut self) {
        self.stop();
        self.mode = Mode::Error;
    }

    pub fn pair(&mut self) {
        self.stop();
        match Link::open() {
            Ok(link) => {
                self.link = Some(link);
                self.mode = Mode::Pairing;
            }
            Err(_) => self.fail(),
        }
    }

    fn send(&mut self, command: String) {
        if let Some(link) = &self.link && link.commands.try_send(command).is_err() {
            self.fail();
        }
    }

    pub fn select(&mut self, host: Host) {
        if self.selected.is_some() || host.id.contains(['\r', '\n']) || !self.hosts.iter().any(|item| item.id == host.id) {
            return;
        }
        let command = format!("select {}", host.id);
        self.selected = Some(host);
        self.send(command);
    }

    pub fn poll(&mut self) -> bool {
        let Some(link) = self.link.as_mut() else {
            return false;
        };
        if !self.pc.is_empty() && Instant::now() >= link.poll_at {
            link.poll_at = Instant::now() + Duration::from_millis(1200);
            self.send(if self.selected.is_some() { "check".into() } else { "list".into() });
        }
        if let Some(position) = self.pending.take() {
            self.pointer(position, 0);
        }
        let Some(link) = self.link.as_ref() else {
            return true;
        };
        match link.events.try_recv() {
            Ok(Notice::Bluetooth { pc }) => self.pc = pc,
            Ok(Notice::Hosts { hosts }) => self.hosts = hosts,
            Ok(Notice::Selected) if self.selected.is_some() => self.mode = Mode::Preview,
            Err(mpsc::TryRecvError::Empty) => return false,
            _ => self.fail(),
        }
        true
    }

    pub fn move_to(&mut self, position: [f32; 2]) {
        if matches!(self.mode, Mode::Direct | Mode::Preview) {
            self.pending = Some(position);
        }
    }

    fn pointer(&mut self, position: [f32; 2], wheel: i32) {
        self.pending = None;
        let mapping = if self.mode == Mode::Calibrating { Mapping::default() } else { self.mapping };
        let [x, y] = mapping.map(position);
        self.send(format!("M {} {x} {y} {wheel}", self.buttons));
    }

    pub fn button(&mut self, position: [f32; 2], button: MouseButton, down: bool) {
        if self.mode != Mode::Direct {
            return;
        }
        let bit = match button {
            MouseButton::Left => 1,
            MouseButton::Right => 2,
            MouseButton::Middle => 4,
            _ => return,
        };
        if down {
            self.pointer(position, 0);
            self.buttons |= bit;
        } else if self.buttons & bit != 0 {
            self.buttons &= !bit;
        } else {
            return;
        }
        self.pointer(position, 0);
    }

    pub fn dragging(&self) -> bool {
        self.buttons != 0
    }

    pub fn wheel(&mut self, position: [f32; 2], delta: ScrollDelta) {
        if self.mode != Mode::Direct {
            return;
        }
        self.scroll += match delta {
            ScrollDelta::Pixels(p) => f32::from(p.y) / 70.,
            ScrollDelta::Lines(p) => p.y,
        };
        let lines = self.scroll.trunc() as i32;
        self.scroll -= lines as f32;
        if lines != 0 {
            self.pointer(position, lines.clamp(-12, 12));
        }
    }

    pub fn calibrate(&mut self) {
        self.mode = Mode::Calibrating;
        self.first = None;
        self.adjust([0.12; 2]);
    }

    pub fn adjust(&mut self, position: [f32; 2]) {
        self.message = "";
        self.cursor = position.map(|n| n.clamp(0., 1.));
        self.pointer(self.cursor, 0);
    }

    pub fn key(&mut self, key: &str, modifiers: Modifiers, down: bool) {
        if self.mode != Mode::Direct || matches!(key, "escape" | "f11") {
            return;
        }
        if let Some(usage) = usage(key) {
            self.held.retain(|item| *item != usage);
            if down {
                self.held.push(usage);
            }
        }
        let mask = modifiers.control as u8 | (modifiers.shift as u8) << 1 | (modifiers.alt as u8) << 2 | (modifiers.platform as u8) << 3;
        let mut command = format!("K {mask}");
        for code in self.held.iter().take(6) {
            command.push_str(&format!(" {code}"));
        }
        self.send(command);
    }
}

fn usage(key: &str) -> Option<u8> {
    let key = key.to_ascii_lowercase();
    if key.len() == 1 && key.as_bytes()[0].is_ascii_lowercase() {
        return Some(key.as_bytes()[0] - b'a' + 4);
    }
    for row in ["1234567890", "!@#$%^&*()"] {
        if key.len() == 1 && let Some(index) = row.find(&key) {
            return Some(30 + index as u8);
        }
    }
    if let Some(number) = key.strip_prefix('f').and_then(|s| s.parse::<u8>().ok()).filter(|n| (1..=12).contains(n)) {
        return Some(57 + number);
    }
    let keys = ["enter", "escape", "backspace", "tab", "space", "-", "=", "[", "]", "\\", "intlhash", ";", "'", "\x60", ",", ".", "/", "capslock"];
    let navigation = ["printscreen", "scrolllock", "pause", "insert", "home", "pageup", "delete", "end", "pagedown", "right", "left", "down", "up", "numlock"];
    if let Some(index) = keys.iter().position(|&k| k == key) {
        return Some(40 + index as u8);
    }
    if let Some(index) = navigation.iter().position(|&k| k == key) {
        return Some(70 + index as u8);
    }
    let shifted = ["_", "+", "{", "}", "|", "intlhash", ":", "\"", "~", "<", ">", "?"];
    shifted.iter().position(|&k| k == key).map(|i| 45 + i as u8)
}
