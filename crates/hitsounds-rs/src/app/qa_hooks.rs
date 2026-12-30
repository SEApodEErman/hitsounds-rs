//! Debug builds only: drive the app and take screenshots from outside, through the files
//! named by `HITSOUNDS_RS_QA_INPUT` and `HITSOUNDS_RS_QA_CAPTURE` (handoff.md).

use eframe::egui::{self, Context, Event, IconData, Key, Modifiers, ViewportCommand};
use std::time::Duration;

thread_local! {
    /// The modifier keys the QA input hook holds down between events.
    static QA_HELD: std::cell::Cell<Modifiers> = const { std::cell::Cell::new(Modifiers::NONE) };
}

/// Adds the events the input file asks for to this frame.
pub(super) fn input(ctx: &Context, input: &mut egui::RawInput) {
    let Some(path) = std::env::var_os("HITSOUNDS_RS_QA_INPUT") else {
        return;
    };
    input.focused = true;
    let mut held = QA_HELD.get();
    if let Ok(line) = std::fs::read_to_string(&path) {
        let _ = std::fs::remove_file(&path);
        let words: Vec<_> = line.split_whitespace().collect();
        match words.as_slice() {
            // Keys held from here on, for a Shift+drag or Ctrl+click: `hold shift`,
            // then `hold` alone to let go.
            ["hold", names @ ..] => {
                held = qa_modifiers(names);
                QA_HELD.set(held);
            }
            [action, x, y] if *action != "key" => {
                if let (Ok(x), Ok(y)) = (x.parse(), y.parse()) {
                    let pos = egui::pos2(x, y);
                    input.events.push(Event::PointerMoved(pos));
                    if *action != "move" {
                        let button = if action.starts_with("right") {
                            egui::PointerButton::Secondary
                        } else {
                            egui::PointerButton::Primary
                        };
                        input.events.push(Event::PointerButton {
                            pos,
                            button,
                            pressed: action.ends_with("down"),
                            modifiers: held,
                        });
                    }
                }
            }
            ["key", name, mods @ ..] => {
                let modifiers = held | qa_modifiers(mods);
                // egui-winit sends these three as clipboard events, not keys.
                match (*name, modifiers.command) {
                    ("C", true) => input.events.push(Event::Copy),
                    ("X", true) => input.events.push(Event::Cut),
                    ("V", true) => ctx.send_viewport_cmd(ViewportCommand::RequestPaste),
                    _ => {
                        if let Some(key) = Key::from_name(name) {
                            held = modifiers;
                            for pressed in [true, false] {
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
            }
            // Text typed into the focused field, such as a search.
            ["type", ..] => {
                let text = line.trim_start().trim_start_matches("type").trim();
                input.events.push(Event::Text(text.to_owned()));
            }
            // A file dropped on the window, such as a .mid for the import
            // (keysounds.md §12.9).
            ["drop", ..] => {
                let path = line.trim_start().trim_start_matches("drop").trim();
                input.dropped_files.push(egui::DroppedFile {
                    path: Some(path.into()),
                    ..Default::default()
                });
            }
            // Ctrl+V's clipboard read (D-124), without a real key press.
            ["pastefiles"] => crate::platform::paste_clipboard_files(),
            ["wheel", x, y, lines, mods @ ..] => {
                if let (Ok(x), Ok(y), Ok(lines)) = (x.parse(), y.parse(), lines.parse()) {
                    let modifiers = held | qa_modifiers(mods);
                    held = modifiers;
                    input.events.push(Event::PointerMoved(egui::pos2(x, y)));
                    input.events.push(Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Line,
                        delta: egui::vec2(0.0, lines),
                        modifiers,
                    });
                }
            }
            _ => {}
        }
    }
    input.modifiers = held;
    ctx.request_repaint_after(Duration::from_millis(16));
}

/// The modifiers a QA input line names, as egui-winit reports them: Ctrl is also the
/// command key, except on macOS.
fn qa_modifiers(names: &[&str]) -> Modifiers {
    names.iter().fold(Modifiers::NONE, |held, name| {
        held | match *name {
            "ctrl" if cfg!(target_os = "macos") => Modifiers::CTRL,
            "ctrl" => Modifiers::CTRL | Modifiers::COMMAND,
            "shift" => Modifiers::SHIFT,
            "alt" => Modifiers::ALT,
            _ => Modifiers::NONE,
        }
    })
}

/// Saves a screenshot to the path the capture file names.
pub(super) fn capture(ctx: &Context) {
    use eframe::icon_data::IconDataExt as _;
    let Some(trigger) = std::env::var_os("HITSOUNDS_RS_QA_CAPTURE") else {
        return;
    };
    if let Ok(target) = std::fs::read_to_string(&trigger) {
        let _ = std::fs::remove_file(&trigger);
        let target = target.trim().to_owned();
        if !target.is_empty() {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::new(target)));
        }
    }
    ctx.input(|input| {
        for event in &input.events {
            if let Event::Screenshot {
                user_data, image, ..
            } = event
                && let Some(target) = user_data
                    .data
                    .as_ref()
                    .and_then(|data| data.downcast_ref::<String>())
            {
                let icon = IconData {
                    rgba: image
                        .pixels
                        .iter()
                        .flat_map(|p| p.to_srgba_unmultiplied())
                        .collect(),
                    width: image.size[0] as u32,
                    height: image.size[1] as u32,
                };
                // A QA hook: a bad capture path is reported, not a crash.
                let written = icon
                    .to_png_bytes()
                    .map_err(|e| e.to_string())
                    .and_then(|png| std::fs::write(target, png).map_err(|e| e.to_string()));
                if let Err(error) = written {
                    eprintln!("QA capture to {target:?} failed: {error}");
                }
            }
        }
    });
}
