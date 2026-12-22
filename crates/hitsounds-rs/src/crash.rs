//! Crash reports (D-75). Release builds abort on a panic and have no console, so a
//! panic on any thread used to close the app without a word. The hook appends the
//! panic to `crash.log` in the config folder, then says so before the process ends:
//! in a dialog on Windows, on stderr elsewhere, where the next start also tells the
//! user once where the log is (cross-platform.md §17.9).

use std::{
    backtrace::Backtrace,
    fmt::Write as _,
    fs::{self, OpenOptions},
    io::Write as _,
    panic::PanicHookInfo,
    path::{Path, PathBuf},
    sync::Mutex,
};

const LOG: &str = "crash.log";
const OLD_LOG: &str = "crash.old.log";
/// Past this size `crash.log` becomes `crash.old.log` and a new one starts.
const ROTATE_BYTES: u64 = 256 * 1024;

/// Installs the hook. The default hook still runs after it, so dev builds print the
/// panic to the console as before.
///
/// Release builds unwind too (D-130), so a decoder that panics on a bad file can be
/// caught by [`hs_session::guard`]. Such a panic is logged and left to the guard, which
/// turns it into an error. Any other panic is reported, and in a release build ends the
/// app as `panic = "abort"` did.
pub fn install() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = message(info);
        let report = report(info, &message);
        let saved = save(&report);
        default(info);
        if hs_session::catch_panic::active() {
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

/// Off Windows nobody sees stderr when the app starts from Finder or a launcher, so a
/// crash that ends the app leaves this marker in the config folder. Its text is the
/// path of `crash.log`. The next start reads it, tells the user once where the log is
/// (`app.rs`), and removes it (cross-platform.md §17.9). Windows shows a dialog at the
/// crash instead.
pub(crate) const NOTICE: &str = "crash.notice";

/// A crash that ended an earlier run, which the user has not been told about yet.
pub struct Pending {
    /// Where `crash.log` is.
    pub log: PathBuf,
    marker: PathBuf,
}

impl Pending {
    /// The user has been told, so the next start stays quiet.
    pub fn told(self) {
        let _ = fs::remove_file(self.marker);
    }
}

/// The crash that ended the last run, if the user has not been told about it. Only a
/// crash off Windows leaves one (see [`NOTICE`]).
pub fn pending() -> Option<Pending> {
    pending_in(&crate::worker::config_folder()?)
}

/// [`pending`] for the config folder `dir`.
pub(crate) fn pending_in(dir: &Path) -> Option<Pending> {
    let marker = dir.join(NOTICE);
    let text = fs::read_to_string(&marker).ok()?;
    let log = match text.trim() {
        "" => dir.join(LOG),
        path => PathBuf::from(path),
    };
    Some(Pending { log, marker })
}

/// Leaves the marker in the config folder `dir` for the next start, for a log written
/// at `log`.
#[cfg(not(windows))]
fn leave_notice(dir: &Path, log: &Path) {
    let _ = fs::write(dir.join(NOTICE), log.to_string_lossy().as_bytes());
}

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
    let what = if hs_session::catch_panic::active() {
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

/// Off Windows the report goes to stderr only. A native dialog can't be shown safely
/// from a panic: on macOS AppKit runs it on the main thread, which may be the thread
/// that panicked or one waiting on it, so it could hang; on Linux it needs zenity
/// (cross-platform.md §17.9). `crash.log` is already written, and the recovery copy stays
/// because the worker is never shut down (D-131).
#[cfg(not(windows))]
fn tell_user(message: &str, saved: Option<PathBuf>) {
    let ending = if ENDS_APP {
        say("crash-ending", &[])
    } else {
        say("crash-ending-dev", &[])
    };
    let log = match &saved {
        Some(path) => {
            let shown = path.display().to_string();
            say("crash-details", &[("path", shown.as_str().into())])
        }
        None => say("crash-no-log", &[]),
    };
    // A closed stderr must not panic again, so no `eprintln!`.
    let _ = writeln!(
        std::io::stderr(),
        "{ending}
{message}
{log}"
    );
    // Stderr is gone once the app ends, so the next start says where the log is. A dev
    // build keeps running and has the console.
    if ENDS_APP && let (Some(dir), Some(path)) = (crate::worker::config_folder(), saved.as_deref())
    {
        leave_notice(&dir, path);
    }
}

#[cfg(windows)]
fn tell_user(message: &str, saved: Option<PathBuf>) {
    use std::sync::atomic::{AtomicBool, Ordering};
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
            crate::platform::reveal(&path);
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

/// The time now, as `crash.log` headings write it.
fn local_time() -> String {
    let t = crate::platform::local_time();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

#[cfg(all(test, not(windows)))]
mod tests {
    use std::process::Command;
    use std::time::{Duration, Instant};

    const CHILD: &str = "HITSOUNDS_RS_CRASH_TEST_CHILD";

    /// D-75, cross-platform.md §17.9: a panic on a worker thread is written to
    /// `crash.log` and said on stderr, and the hook returns: no dialog to wait on, no
    /// second panic. Runs in a child process, since the hook is process-wide.
    #[test]
    fn a_panic_on_a_thread_is_logged_without_hanging() {
        if std::env::var_os(CHILD).is_some() {
            super::install();
            let worker = std::thread::Builder::new()
                .name("hitsounds-rs-worker".into())
                .spawn(|| panic!("boom on the worker"))
                .unwrap();
            assert!(worker.join().is_err());
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "crash::tests::a_panic_on_a_thread_is_logged_without_hanging",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .env("HITSOUNDS_RS_CONFIG_DIR", dir.path())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let started = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if started.elapsed() > Duration::from_secs(60) {
                let _ = child.kill();
                panic!("the panic hook hung");
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let mut stderr = String::new();
        std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut stderr).unwrap();
        assert!(
            status.success(),
            "{status:?}
{stderr}"
        );
        let log = std::fs::read_to_string(dir.path().join(super::LOG)).unwrap();
        assert!(log.contains("Panic: boom on the worker"), "{log}");
        assert!(log.contains("Thread: hitsounds-rs-worker"), "{log}");
        assert!(stderr.contains("crash.log"), "{stderr}");
        // A dev build keeps running, so there is nothing to tell the next start.
        assert!(!dir.path().join(super::NOTICE).exists());
    }

    #[test]
    fn a_crash_that_ends_the_app_leaves_a_notice_for_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join(super::LOG);
        assert!(super::pending_in(dir.path()).is_none());
        super::leave_notice(dir.path(), &log);
        let pending = super::pending_in(dir.path()).expect("a notice");
        assert_eq!(pending.log, log);
    }
}

#[cfg(test)]
mod notice_tests {
    use super::*;

    #[test]
    fn no_marker_means_nothing_to_tell() {
        let dir = tempfile::tempdir().unwrap();
        assert!(pending_in(dir.path()).is_none());
        // A log alone is not a crash that ended the app (it also holds caught decoder
        // panics, D-130).
        fs::write(dir.path().join(LOG), "=== caught a decoder panic ===").unwrap();
        assert!(pending_in(dir.path()).is_none());
    }

    #[test]
    fn the_marker_names_the_log_and_goes_once_the_user_was_told() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("elsewhere").join(LOG);
        fs::write(dir.path().join(NOTICE), log.to_string_lossy().as_bytes()).unwrap();
        let pending = pending_in(dir.path()).expect("a marker");
        assert_eq!(pending.log, log);
        // Reading it does not use it up: the app removes it once it has shown it.
        assert!(pending_in(dir.path()).is_some());
        pending.told();
        assert!(pending_in(dir.path()).is_none());
        assert!(!dir.path().join(NOTICE).exists());
    }

    #[test]
    fn a_marker_with_no_path_points_at_the_log_in_the_config_folder() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(NOTICE), " \n").unwrap();
        assert_eq!(pending_in(dir.path()).unwrap().log, dir.path().join(LOG));
    }
}
