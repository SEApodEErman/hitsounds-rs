//! Off-by-default deterministic capture driver (`--features film-capture`): runs the UI
//! in lockstep with a TCP controller on a virtual clock, recording every frame and the
//! app's own audio in exact sync.
//!
//! One frame is exactly 1/60 s for egui, the playhead, and the audio mixer regardless of
//! draw time, producing a steady 60 fps recording without touching real user settings or
//! an audio device.

use eframe::egui::{
    self, Context, Event, Key, Modifiers, PointerButton, RawInput, ViewportCommand, pos2, vec2,
};
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;

pub const ENV: &str = "HITSOUNDS_RS_FILM";
const BLOCK: usize = 800; // 48 kHz / 60

/// Timeline geometry exported while the editor draws.
static GEOMETRY: Mutex<String> = Mutex::new(String::new());
/// Path returned by the next file dialog instead of opening an OS picker.
static PICK: Mutex<Option<PathBuf>> = Mutex::new(None);
static NODES: Mutex<Vec<String>> = Mutex::new(Vec::new());
static CURSOR: Mutex<String> = Mutex::new(String::new());

pub fn on() -> bool {
    std::env::var_os(ENV).is_some()
}

pub fn set_geometry(text: String) {
    *GEOMETRY.lock().unwrap_or_else(|e| e.into_inner()) = text;
}

pub fn take_pick() -> Option<PathBuf> {
    PICK.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Masks deep sandbox workspace paths (`...\ws\<take>\...`) into clean viewer-facing
/// paths (`D:\hitsounding\...` or `C:\osu!\...`) on screen during capture runs.
pub fn shown(path: &str) -> String {
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    let marker = path
        .find(r"\ws\")
        .map(|at| (at, '\\'))
        .or_else(|| path.find("/ws/").map(|at| (at, '/')));
    match marker {
        Some((at, sep)) => {
            let rest = &path[at + 4..];
            let rest = rest.split_once(sep).map_or("", |(_, tail)| tail);
            if let Some(tail) = rest.strip_prefix("Projects") {
                format!(r"D:\hitsounding{}", tail.replace('/', r"\"))
            } else {
                format!(r"C:\osu!\{}", rest.replace('/', r"\"))
            }
        }
        None => path.to_owned(),
    }
}

struct Watch;

impl egui::Plugin for Watch {
    fn debug_name(&self) -> &'static str {
        "film watch"
    }

    fn output_hook(&mut self, output: &mut egui::FullOutput) {
        *CURSOR.lock().unwrap_or_else(|e| e.into_inner()) =
            format!("{:?}", output.platform_output.cursor_icon);
        if let Some(update) = &output.platform_output.accesskit_update {
            let mut out = Vec::new();
            for (_, node) in &update.nodes {
                let Some(b) = node.bounds() else { continue };
                let label = node.label().unwrap_or_default();
                let value = node.value().unwrap_or_default();
                if label.is_empty() && value.is_empty() {
                    continue;
                }
                out.push(format!(
                    "{:?}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}\t{}\t{}",
                    node.role(),
                    b.x0,
                    b.y0,
                    b.x1,
                    b.y1,
                    u8::from(node.is_disabled()),
                    label.replace(['\n', '\t'], " "),
                    value.replace(['\n', '\t'], " "),
                ));
            }
            *NODES.lock().unwrap_or_else(|e| e.into_inner()) = out;
        }
    }
}

struct Rec {
    ffmpeg: Child,
    video: Option<ChildStdin>,
    path: PathBuf,
    args: Vec<String>,
    size: Option<[usize; 2]>,
    audio: BufWriter<File>,
    frames: u64,
}

pub struct Film {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    frame: u64,
    left: u64,
    held: Modifiers,
    pointer: egui::Pos2,
    rec: Option<Rec>,
    want: bool,
}

pub struct Status {
    pub busy: bool,
    pub playing: bool,
    pub position_ms: f64,
}

impl Film {
    pub fn start(ctx: &Context) -> Option<Self> {
        let port: u16 = std::env::var(ENV).ok()?.parse().ok()?;
        let stream = TcpStream::connect(("127.0.0.1", port)).expect("the film driver listens");
        stream.set_nodelay(true).ok();
        ctx.enable_accesskit();
        ctx.add_plugin(Watch);
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        Some(Self {
            reader: BufReader::new(stream.try_clone().expect("clone film socket")),
            writer: stream,
            frame: 0,
            left: 0,
            held: Modifiers::NONE,
            pointer: pos2(-10.0, -10.0),
            rec: None,
            want: false,
        })
    }

    fn say(&mut self, line: &str) {
        let _ = self.writer.write_all(line.as_bytes());
        let _ = self.writer.write_all(b"\n");
        let _ = self.writer.flush();
    }

    /// Runs before each frame: stores the frame just drawn, pumps one 1/60 s audio block,
    /// then reads controller commands up to the next `frame`.
    pub fn before(&mut self, ctx: &Context, input: &mut RawInput, status: &Status) {
        for event in std::mem::take(&mut input.events) {
            if let Event::Screenshot { image, .. } = event
                && let Some(rec) = &mut self.rec
            {
                rec.picture(&image);
            }
        }
        if self.frame > 0 {
            let block = hs_session::film_pump(BLOCK);
            if self.want
                && let Some(rec) = &mut self.rec
            {
                for s in &block {
                    let _ = rec.audio.write_all(&s.to_le_bytes());
                }
            }
        }
        self.frame += 1;
        if self.left == 0 {
            let cursor = CURSOR.lock().unwrap_or_else(|e| e.into_inner()).clone();
            self.say(&format!(
                "ok\t{}\t{}\t{}\t{:.3}\t{}",
                self.frame,
                u8::from(status.busy),
                u8::from(status.playing),
                status.position_ms,
                cursor,
            ));
            self.commands(ctx, input);
        }
        self.left -= 1;
        // The worker answers on its own thread. Give a quick edit a few ms to settle so
        // it doesn't flash as a busy frame in virtual time.
        std::thread::sleep(std::time::Duration::from_millis(if status.busy {
            45
        } else {
            5
        }));
        input.time = Some(self.frame as f64 / 60.0);
        input.predicted_dt = 1.0 / 60.0;
        input.focused = true;
        input.modifiers = self.held;
        if self.want {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::default()));
        }
        ctx.request_repaint();
    }

    fn commands(&mut self, ctx: &Context, input: &mut RawInput) {
        loop {
            let mut line = String::new();
            if self.reader.read_line(&mut line).unwrap_or(0) == 0 {
                std::process::exit(0);
            }
            let line = line.trim_end_matches(['\r', '\n']).to_owned();
            let (word, rest) = line.split_once(' ').unwrap_or((&line, ""));
            let n: Vec<f32> = rest.split(' ').filter_map(|v| v.parse().ok()).collect();
            match word {
                "frame" => {
                    self.left = rest.parse().unwrap_or(1).max(1);
                    return;
                }
                "move" => {
                    self.pointer = pos2(n[0], n[1]);
                    input.events.push(Event::PointerMoved(self.pointer));
                }
                "down" | "up" | "rdown" | "rup" => {
                    input.events.push(Event::PointerButton {
                        pos: self.pointer,
                        button: if word.starts_with('r') {
                            PointerButton::Secondary
                        } else {
                            PointerButton::Primary
                        },
                        pressed: word.ends_with("down"),
                        modifiers: self.held,
                    });
                }
                "wheel" => input.events.push(Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: vec2(0.0, n[0]),
                    modifiers: self.held,
                }),
                "hold" => self.held = modifiers(rest),
                "key" | "keydown" | "keyup" => {
                    let (name, mods) = rest.split_once(' ').unwrap_or((rest, ""));
                    let modifiers = self.held | modifiers(mods);
                    match (name, modifiers.command) {
                        ("C", true) => input.events.push(Event::Copy),
                        ("X", true) => input.events.push(Event::Cut),
                        ("V", true) => ctx.send_viewport_cmd(ViewportCommand::RequestPaste),
                        _ => {
                            let key = Key::from_name(name).expect("a key name");
                            for pressed in [true, false] {
                                if (word == "keydown" && !pressed) || (word == "keyup" && pressed) {
                                    continue;
                                }
                                input.events.push(Event::Key {
                                    key,
                                    physical_key: Some(key),
                                    pressed,
                                    repeat: false,
                                    modifiers,
                                });
                            }
                        }
                    }
                }
                "type" => input.events.push(Event::Text(rest.to_owned())),
                "drop" => input.dropped_files.push(egui::DroppedFile {
                    path: Some(rest.into()),
                    ..Default::default()
                }),
                "pick" => *PICK.lock().unwrap_or_else(|e| e.into_inner()) = Some(rest.into()),
                "nodes" => {
                    let needle = rest.to_lowercase();
                    let found: Vec<String> = NODES
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .iter()
                        .filter(|l| needle.is_empty() || l.to_lowercase().contains(&needle))
                        .cloned()
                        .collect();
                    self.say(&format!("{}", found.len()));
                    for l in found {
                        self.say(&l);
                    }
                }
                "geometry" => {
                    let text = GEOMETRY.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    self.say(&format!("{}", text.lines().count()));
                    self.say(text.trim_end());
                }
                // rec <path without extension>|<ffmpeg output arguments, | separated>
                "rec" => {
                    let mut parts = rest.split('|').map(str::to_owned);
                    let path = PathBuf::from(parts.next().expect("rec path"));
                    self.rec = Some(Rec::new(path, parts.collect()));
                    self.want = true;
                }
                "cut" => {
                    self.want = false;
                    let frames = self.rec.take().map_or(0, Rec::finish);
                    self.say(&format!("recorded {frames}"));
                }
                "quit" => std::process::exit(0),
                other => panic!("film command {other:?}"),
            }
        }
    }
}

impl Rec {
    fn new(path: PathBuf, args: Vec<String>) -> Self {
        // ffmpeg starts at the first frame, once the viewport pixel size is known.
        let audio = BufWriter::new(File::create(path.with_extension("f32")).expect("audio file"));
        let ffmpeg = Command::new("ffmpeg")
            .arg("-version")
            .stdout(Stdio::null())
            .spawn()
            .expect("ffmpeg runs");
        Self {
            ffmpeg,
            video: None,
            path,
            args,
            size: None,
            audio,
            frames: 0,
        }
    }

    fn picture(&mut self, image: &egui::ColorImage) {
        if self.size.is_none() {
            self.size = Some(image.size);
            let _ = self.ffmpeg.wait();
            self.ffmpeg = Command::new("ffmpeg")
                .args([
                    "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s",
                ])
                .arg(format!("{}x{}", image.size[0], image.size[1]))
                .args(["-r", "60", "-i", "-"])
                .args(&self.args)
                .arg(&self.path)
                .stdin(Stdio::piped())
                .spawn()
                .expect("ffmpeg runs");
            self.video = self.ffmpeg.stdin.take();
        }
        assert_eq!(self.size, Some(image.size), "the window kept its size");
        let bytes: &[u8] = image.as_raw();
        self.video
            .as_mut()
            .expect("ffmpeg stdin")
            .write_all(bytes)
            .expect("ffmpeg takes the frame");
        self.frames += 1;
    }

    fn finish(mut self) -> u64 {
        let _ = self.audio.flush();
        drop(self.video.take());
        let _ = self.ffmpeg.wait();
        self.frames
    }
}

fn modifiers(names: &str) -> Modifiers {
    names
        .split_whitespace()
        .fold(Modifiers::NONE, |held, name| {
            held | match name {
                "ctrl" => Modifiers::CTRL | Modifiers::COMMAND,
                "shift" => Modifiers::SHIFT,
                "alt" => Modifiers::ALT,
                _ => Modifiers::NONE,
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shown_masks_sandbox_workspace_paths() {
        assert_eq!(
            shown(r"\\?\D:\Repos\hitsounds-rs\sandbox\film\app\ws\e1\Projects\Demo.hsproj"),
            r"D:\hitsounding\Demo.hsproj"
        );
        assert_eq!(
            shown(r"D:\Repos\hitsounds-rs\sandbox\film\app\ws\e1\Songs\123 Song"),
            r"C:\osu!\Songs\123 Song"
        );
        assert_eq!(shown(r"D:\plain\path.wav"), r"D:\plain\path.wav");
    }
}
