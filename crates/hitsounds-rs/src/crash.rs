//! Crash reports (D-75). Release builds abort on a panic and have no console, so a
//! panic on any thread used to close the app without a word. The hook appends the
//! panic to `crash.log` in the config folder, then says so in a dialog before the
//! process ends.

use std::{
    backtrace::Backtrace,
    fmt::Write as _,
    fs::{self, OpenOptions},
    io::Write as _,
    os::windows::process::CommandExt,
    panic::PanicHookInfo,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

const LOG: &str = "crash.log";
const OLD_LOG: &str = "crash.old.log";
/// Past this size `crash.log` becomes `crash.old.log` and a new one starts.
const ROTATE_BYTES: u64 = 256 * 1024;

/// Installs the hook. The default hook still runs after it, so dev builds print the
/// panic to the console as before.
///
/// D-130: release builds unwind, so a decoder that panics on a bad file can be caught
/// by [`hs_session::guard`]. Such a panic is logged and left to the guard, which turns
/// it into an error. Any other panic is reported, and in a release build ends the
/// app as `panic = "abort"` did.
pub fn install() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = message(info);
        let report = report(info, &message);
        let saved = save(&report);
        default(info);
        if hs_session::guard::active() {
            return;
        }
        tell_user(&message, saved);
        if ENDS_APP {
            std::process::abort();
        }
    }));
}

/// Release builds close on an unexpected panic; dev builds keep running (D-75).
const ENDS_APP: bool = !cfg!(debug_assertions);

fn message(info: &PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "(no message)".to_owned())
}

fn report(info: &PanicHookInfo<'_>, message: &str) -> String {
    let thread = std::thread::current();
    let mut text = String::new();
    // D-130: a panic a guard catches is only a failed file read.
    let what = if hs_session::guard::active() {
        "caught a decoder panic and kept running"
    } else {
        "crashed"
    };
    let _ = writeln!(
        text,
        "=== hitsounds-rs {} {what}, {} ===",
        env!("CARGO_PKG_VERSION"),
        local_time()
    );
    let _ = writeln!(text, "Thread: {}", thread.name().unwrap_or("(unnamed)"));
    let _ = writeln!(text, "Panic: {message}");
    if let Some(at) = info.location() {
        let _ = writeln!(text, "At: {}:{}:{}", at.file(), at.line(), at.column());
    }
    let _ = writeln!(text, "Backtrace:\n{}", Backtrace::force_capture());
    text
}

/// Appends `report` to the log and returns its path, or `None` if it could not be
/// written anywhere.
fn save(report: &str) -> Option<PathBuf> {
    static LOG_LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let folders = crate::worker::config_folder()
        .into_iter()
        .chain(std::iter::once(std::env::temp_dir()));
    for dir in folders {
        if fs::create_dir_all(&dir).is_err() {
            continue;
        }
        let path = dir.join(LOG);
        if fs::metadata(&path).is_ok_and(|m| m.len() > ROTATE_BYTES) {
            let _ = fs::rename(&path, dir.join(OLD_LOG));
        }
        let written = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut file| writeln!(file, "{report}"));
        if written.is_ok() {
            return Some(path);
        }
    }
    None
}

fn tell_user(message: &str, saved: Option<PathBuf>) {
    // Two threads panicking together would otherwise stack two dialogs, or in a release
    // build the second thread would abort while the user is still reading the first.
    static DIALOG_LOCK: Mutex<()> = Mutex::new(());
    static SHOWN: AtomicBool = AtomicBool::new(false);
    if SHOWN.swap(true, Ordering::SeqCst) {
        if ENDS_APP {
            // Wait for the first thread's dialog to close before returning to abort.
            drop(DIALOG_LOCK.lock());
        }
        return;
    }
    let _guard = DIALOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let ending = if ENDS_APP {
        say("crash-ending", &[])
    } else {
        say("crash-ending-dev", &[])
    };
    // The panic message itself stays as the code wrote it, as in crash.log.
    let mut text = format!("{ending}\n\n{message}\n\n");
    let dialog = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(say("crash-title", &[]));
    if let Some(path) = saved {
        let shown = path.display().to_string();
        let _ = write!(
            text,
            "{}\n\n{}",
            say("crash-details", &[("path", shown.as_str().into())]),
            say("crash-show-in-explorer", &[])
        );
        let answer = dialog
            .set_description(text)
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if answer == rfd::MessageDialogResult::Yes {
            // Explorer is its own process, so it stays open after this one aborts.
            reveal_in_explorer(&path);
        }
    } else {
        text.push_str(&say("crash-no-log", &[]));
        dialog.set_description(text).show();
    }
    if !ENDS_APP {
        SHOWN.store(false, Ordering::SeqCst);
    }
}

/// The crash dialog's text in the active language (D-150), looked up with no chance
/// of a second panic (D-75). When the catalog can't be had safely, English: the same
/// words as `en.ftl`, so the dialog always says something.
fn say(key: &str, args: &[(&str, fluent_bundle::FluentValue<'_>)]) -> String {
    if let Some(text) = crate::i18n::tf_in_panic(key, args) {
        return text;
    }
    let path = args
        .iter()
        .find_map(|(name, value)| match value {
            fluent_bundle::FluentValue::String(s) if *name == "path" => Some(s.as_ref()),
            _ => None,
        })
        .unwrap_or_default();
    match key {
        "crash-title" => "hitsounds-rs crashed".into(),
        "crash-ending" => "hitsounds-rs ran into a bug and has to close.".into(),
        "crash-ending-dev" => {
            "hitsounds-rs ran into a bug. This dev build keeps running, but may misbehave.".into()
        }
        "crash-details" => {
            format!("The details are in {path}. Include that file when you report this.")
        }
        "crash-show-in-explorer" => "Show it in File Explorer?".into(),
        "crash-no-log" => "The crash log could not be written.".into(),
        _ => key.into(),
    }
}

/// Opens File Explorer with `path` selected, resolving `explorer.exe` from `%SystemRoot%`
/// and quoting the `/select,` argument safely for paths containing spaces or commas.
pub fn reveal_in_explorer(path: &std::path::Path) {
    let explorer = std::env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join("explorer.exe"))
        .unwrap_or_else(|| PathBuf::from("explorer.exe"));
    let escaped = path.display().to_string().replace('"', "");
    let _ = std::process::Command::new(explorer)
        .raw_arg(format!("/select,\"{escaped}\""))
        .spawn();
}

/// Opens `path` as a folder in File Explorer (D-160), resolving `explorer.exe` from
/// `%SystemRoot%` and quoting the path like [`reveal_in_explorer`] (D-75), so spaces
/// and commas in it are safe. Returns `false` when the folder doesn't exist.
pub fn open_folder_in_explorer(path: &std::path::Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    let explorer = std::env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join("explorer.exe"))
        .unwrap_or_else(|| PathBuf::from("explorer.exe"));
    let escaped = path.display().to_string().replace('"', "");
    std::process::Command::new(explorer)
        .raw_arg(format!("\"{escaped}\""))
        .spawn()
        .is_ok()
}

fn local_time() -> String {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: `GetLocalTime` only writes the SYSTEMTIME it is given.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}
