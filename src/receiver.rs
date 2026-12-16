use crate::settings::Settings;
use gpui::RenderImage;
use image::{Frame, RgbaImage};
use openh264::{decoder::Decoder, formats::YUVSource};
use std::io::{self, Read};
use std::process::{Child, Command, Stdio};
use std::os::windows::process::CommandExt;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq)]
pub enum Phase {
    Starting,
    Waiting,
    Pairing(String),
    Connecting,
    Paused,
    Live,
    Error(&'static str),
}

pub struct Picture {
    pub image: Arc<RenderImage>,
    pub width: u32,
    pub height: u32,
}

pub enum Event {
    Phase(Phase),
    Device(String),
    Port(u16),
    Picture(Picture),
}

pub fn helper(file: &str) -> io::Result<Command> {
    let directory = std::env::current_exe()?.parent().unwrap().join("runtime");
    let mut command = Command::new(directory.join(file));
    command.creation_flags(0x08000000).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    Ok(command)
}

pub fn close_child(mut child: Child) {
    child.stdin.take();
    thread::spawn(move || {
        for _ in 0..50 {
            if let Ok(Some(_)) = child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
        let _ = child.wait();
    });
}

fn packet(reader: &mut impl Read, bytes: &mut Vec<u8>) -> io::Result<u8> {
    let mut header = [0; 5];
    reader.read_exact(&mut header)?;
    let length = u32::from_be_bytes(header[1..].try_into().unwrap()) as usize;
    if length > 16 * 1024 * 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    bytes.resize(length, 0);
    reader.read_exact(bytes)?;
    Ok(header[0])
}

fn decode(decoder: &mut Decoder, bytes: &[u8]) -> Option<Picture> {
    // The pipe contains complete Annex B access units, including parameter sets.
    let yuv = decoder.decode(bytes).ok()??;
    let (width, height) = yuv.dimensions();
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return None;
    }
    let mut pixels = RgbaImage::new(width as u32, height as u32);
    yuv.write_rgba8(&mut pixels);
    // GPUI uploads BGRA pixels.
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let image = Arc::new(RenderImage::new([Frame::new(pixels)]));
    Some(Picture { image, width: width as u32, height: height as u32 })
}

type LatestFrame = Arc<Mutex<Option<Picture>>>;

fn receive(mut pipe: impl Read, events: mpsc::Sender<Event>, latest: LatestFrame) {
    let mut decoder = None;
    let mut bytes = Vec::new();
    while let Ok(kind) = packet(&mut pipe, &mut bytes) {
        let event = match kind {
            b'A' if bytes.len() == 2 => Event::Port(u16::from_be_bytes([bytes[0], bytes[1]])),
            b'P' if bytes.len() == 4 && bytes.iter().all(u8::is_ascii_digit) => Event::Phase(Phase::Pairing(String::from_utf8_lossy(&bytes).into_owned())),
            b'C' => Event::Device(String::from_utf8_lossy(&bytes).chars().filter(|c| !c.is_control()).take(64).collect()),
            b'B' | b'R' => {
                decoder = None;
                latest.lock().unwrap().take();
                Event::Phase(if kind == b'B' { Phase::Paused } else { Phase::Connecting })
            }
            b'V' => {
                if decoder.is_none() {
                    decoder = Decoder::new().ok();
                }
                let Some(decoder) = decoder.as_mut() else {
                    let _ = events.send(Event::Phase(Phase::Error("Unable to start the H.264 decoder.")));
                    return;
                };
                // Decode every delta frame but retain only the newest image for presentation.
                if let Some(frame) = decode(decoder, &bytes) {
                    *latest.lock().unwrap() = Some(frame);
                }
                continue;
            }
            _ => continue,
        };
        if events.send(event).is_err() {
            break;
        }
    }
}

#[derive(Default)]
pub struct Receiver {
    child: Option<Child>,
    events: Option<mpsc::Receiver<Event>>,
    latest: LatestFrame,
    started: Option<Instant>,
    restart_at: Option<Instant>,
    stopping: Option<Instant>,
}

impl Receiver {
    pub fn restart(&mut self) {
        self.events = None;
        self.latest = LatestFrame::default();
        self.restart_at = Some(Instant::now());
        if let Some(child) = &mut self.child {
            child.stdin.take();
            self.stopping = Some(Instant::now());
        }
    }

    fn start(&mut self, settings: &Settings) -> io::Result<()> {
        let mut child = helper("AirPlay.exe")?.args([&settings.name, &settings.id]).args(settings.size.split('x')).spawn()?;
        let pipe = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        let latest = self.latest.clone();
        thread::spawn(move || receive(pipe, tx, latest));
        self.child = Some(child);
        self.events = Some(rx);
        self.started = Some(Instant::now());
        Ok(())
    }

    pub fn poll(&mut self, settings: &Settings) -> Option<Event> {
        if let Some(events) = &self.events {
            match events.try_recv() {
                Ok(event) => return Some(event),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.events = None;
                    self.stopping = Some(Instant::now());
                    self.child.as_mut()?.stdin.take();
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(child) = &mut self.child {
            if self.stopping.is_some_and(|at| at.elapsed() > Duration::from_secs(2)) {
                let _ = child.kill();
            }
            if let Ok(Some(status)) = child.try_wait() {
                self.child = None;
                self.events = None;
                self.stopping = None;
                self.latest = LatestFrame::default();
                if self.restart_at.is_none() && (!status.success() || self.started?.elapsed() < Duration::from_millis(500)) {
                    let error = match status.code() {
                        Some(2) => "Check the receiver settings.",
                        Some(3) => "AirPlay could not initialize.",
                        Some(4) => "Check the network and Windows Firewall.",
                        Some(5) => "The AirPlay port is unavailable.",
                        _ => "The AirPlay receiver stopped.",
                    };
                    return Some(Event::Phase(Phase::Error(error)));
                }
                self.restart_at = Some(Instant::now() + Duration::from_millis(550));
                return Some(Event::Phase(Phase::Starting));
            }
        } else if self.restart_at.is_some_and(|at| Instant::now() >= at) {
            self.restart_at = None;
            if self.start(settings).is_err() {
                return Some(Event::Phase(Phase::Error("Could not start runtime/AirPlay.exe.")));
            }
        }
        self.latest.lock().unwrap().take().map(Event::Picture)
    }
}

impl Drop for Receiver {
    fn drop(&mut self) {
        if let Some(child) = self.child.take() {
            close_child(child);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_consecutive_pipe_packets_and_rejects_oversize() {
        let mut stream = &b"P\0\0\0\x040091B\0\0\0\0V\x01\0\0\x01"[..];
        let mut body = Vec::new();
        assert_eq!(packet(&mut stream, &mut body).unwrap(), b'P');
        assert_eq!(body, b"0091");
        assert_eq!(packet(&mut stream, &mut body).unwrap(), b'B');
        assert!(body.is_empty());
        assert_eq!(packet(&mut stream, &mut body).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }
}
