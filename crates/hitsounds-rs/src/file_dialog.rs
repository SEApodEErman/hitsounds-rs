//! Native file dialogs, asked for by the worker (cross-platform.md §17.9).
//!
//! On Windows the worker opens each dialog itself, owned by the main window, as it
//! always has. On macOS AppKit dialogs must run on the main thread, and `Worker::drop`
//! joins the worker from that thread, so a worker waiting on a dialog there could
//! deadlock. Off Windows the worker therefore hands each dialog to the UI thread
//! through a [`Client`], and waits for the answer. The UI thread's [`Host`] starts it
//! as an `rfd` async dialog (a sheet on the window on macOS, the XDG portal on Linux)
//! and polls it once per frame, so the window keeps drawing. Dropping the host, as
//! `Worker::drop` does before it joins, answers every waiting request with "cancelled",
//! so quitting with a dialog open never hangs.

use std::path::PathBuf;

/// What a file dialog asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    PickFile,
    PickFolder,
    SaveFile,
}

/// One file dialog: everything the worker sets on it, in the order it set it.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub kind: Kind,
    pub title: String,
    pub filters: Vec<(String, Vec<String>)>,
    pub directory: Option<PathBuf>,
    pub file_name: Option<String>,
}

impl Spec {
    pub fn new(kind: Kind, title: &str) -> Self {
        Self {
            kind,
            title: title.to_owned(),
            filters: Vec::new(),
            directory: None,
            file_name: None,
        }
    }

    /// The blocking dialog, owned by the main window (Windows, as before
    /// cross-platform.md §17.9).
    #[cfg(windows)]
    pub fn run_blocking(self, owner: &crate::platform::Owner) -> Option<PathBuf> {
        #[cfg(feature = "film-capture")]
        if let Some(path) = crate::film_mode::take_pick() {
            return Some(path);
        }
        let mut dialog = rfd::FileDialog::new()
            .set_title(&self.title)
            .set_parent(owner);
        for (name, extensions) in &self.filters {
            dialog = dialog.add_filter(name, extensions.as_slice());
        }
        if let Some(directory) = &self.directory {
            dialog = dialog.set_directory(directory);
        }
        if let Some(name) = self.file_name {
            dialog = dialog.set_file_name(name);
        }
        match self.kind {
            Kind::PickFile => dialog.pick_file(),
            Kind::PickFolder => dialog.pick_folder(),
            Kind::SaveFile => dialog.save_file(),
        }
    }
}

#[cfg(not(windows))]
pub use bridge::{Client, Host, channel, start_rfd};

#[cfg(any(not(windows), test))]
mod bridge {
    use super::Spec;
    use eframe::egui::Context;
    use std::future::Future;
    use std::path::PathBuf;
    use std::pin::Pin;
    use std::sync::{Arc, mpsc};
    use std::task::{Poll, Wake, Waker};

    /// A dialog the UI thread has started, finishing with the path chosen.
    pub type DialogFuture = Pin<Box<dyn Future<Output = Option<PathBuf>> + Send>>;

    struct Request {
        spec: Spec,
        answer: mpsc::Sender<Option<PathBuf>>,
    }

    /// The worker's end: asks the UI thread for a dialog and waits for it.
    pub struct Client {
        requests: mpsc::Sender<Request>,
        ctx: Context,
    }

    /// The UI thread's end: opens the dialogs the worker asks for, one at a time.
    pub struct Host {
        requests: mpsc::Receiver<Request>,
        open: Option<(DialogFuture, mpsc::Sender<Option<PathBuf>>)>,
        waker: Waker,
    }

    /// A connected pair. `ctx` is repainted when a request comes in or a dialog
    /// finishes, so the host is polled.
    pub fn channel(ctx: &Context) -> (Client, Host) {
        let (send, receive) = mpsc::channel();
        let client = Client {
            requests: send,
            ctx: ctx.clone(),
        };
        let host = Host {
            requests: receive,
            open: None,
            waker: Waker::from(Arc::new(Repaint(ctx.clone()))),
        };
        (client, host)
    }

    struct Repaint(Context);

    impl Wake for Repaint {
        fn wake(self: Arc<Self>) {
            self.0.request_repaint();
        }
    }

    impl Client {
        /// Opens the dialog on the UI thread and blocks until it closes. `None` when
        /// the user cancelled, or the app is closing and the host is gone.
        pub fn run(&self, spec: Spec) -> Option<PathBuf> {
            #[cfg(feature = "film-capture")]
            if let Some(path) = crate::film_mode::take_pick() {
                return Some(path);
            }
            let (answer, reply) = mpsc::channel();
            self.requests.send(Request { spec, answer }).ok()?;
            self.ctx.request_repaint();
            reply.recv().ok().flatten()
        }
    }

    impl Host {
        /// Starts a waiting request and polls the open dialog. `start` turns a request
        /// into a running dialog; it is called on the UI thread.
        pub fn poll(&mut self, start: impl FnOnce(Spec) -> DialogFuture) {
            if self.open.is_none()
                && let Ok(Request { spec, answer }) = self.requests.try_recv()
            {
                self.open = Some((start(spec), answer));
            }
            let Some((future, _)) = self.open.as_mut() else {
                return;
            };
            let mut context = std::task::Context::from_waker(&self.waker);
            if let Poll::Ready(path) = future.as_mut().poll(&mut context) {
                let (_, answer) = self.open.take().expect("checked above");
                // The worker may have stopped waiting; nothing to tell then.
                let _ = answer.send(path);
                // Another request may be waiting behind this one.
                self.waker.wake_by_ref();
            }
        }

        /// Whether a dialog is open.
        #[cfg(test)]
        pub fn is_open(&self) -> bool {
            self.open.is_some()
        }
    }

    /// The `rfd` async dialog for `spec`, parented to `window` (macOS: a sheet on it;
    /// Linux: the portal's parent). Call on the UI thread: on macOS `rfd` reads the
    /// main window there.
    #[cfg(not(windows))]
    pub fn start_rfd(
        spec: Spec,
        window: &(impl raw_window_handle::HasWindowHandle + raw_window_handle::HasDisplayHandle),
    ) -> DialogFuture {
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_title(&spec.title)
            .set_parent(window);
        for (name, extensions) in &spec.filters {
            dialog = dialog.add_filter(name, extensions.as_slice());
        }
        if let Some(directory) = &spec.directory {
            dialog = dialog.set_directory(directory);
        }
        if let Some(name) = spec.file_name {
            dialog = dialog.set_file_name(name);
        }
        let handle = match spec.kind {
            super::Kind::PickFile => {
                Box::pin(dialog.pick_file()) as Pin<Box<dyn Future<Output = _> + Send>>
            }
            super::Kind::PickFolder => Box::pin(dialog.pick_folder()),
            super::Kind::SaveFile => Box::pin(dialog.save_file()),
        };
        Box::pin(async move { handle.await.map(|file| file.path().to_path_buf()) })
    }
}

#[cfg(test)]
mod tests {
    use super::bridge::{DialogFuture, channel};
    use super::*;
    use eframe::egui::Context;
    use std::time::Duration;

    fn ready(path: Option<&str>) -> DialogFuture {
        let path = path.map(PathBuf::from);
        Box::pin(async move { path })
    }

    #[test]
    fn the_worker_gets_what_the_ui_threads_dialog_chose() {
        let (client, mut host) = channel(&Context::default());
        let worker = std::thread::spawn(move || {
            let mut spec = Spec::new(Kind::SaveFile, "Save");
            spec.file_name = Some("a b.hsproj".into());
            client.run(spec)
        });
        let mut seen = None;
        while !worker.is_finished() {
            host.poll(|spec| {
                seen = Some(spec.clone());
                ready(Some("/projects/a b.hsproj"))
            });
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(
            worker.join().unwrap(),
            Some(PathBuf::from("/projects/a b.hsproj"))
        );
        let seen = seen.unwrap();
        assert_eq!(seen.kind, Kind::SaveFile);
        assert_eq!(seen.file_name.as_deref(), Some("a b.hsproj"));
    }

    #[test]
    fn a_dialog_stays_open_until_it_finishes() {
        let (client, mut host) = channel(&Context::default());
        let (finish, finished) = std::sync::mpsc::channel::<()>();
        let finished = std::sync::Mutex::new(Some(finished));
        let worker = std::thread::spawn(move || client.run(Spec::new(Kind::PickFolder, "Pick")));
        // A dialog that is still open after many frames answers nothing yet.
        let mut started = 0;
        for _ in 0..50 {
            host.poll(|_| {
                started += 1;
                let finished = finished.lock().unwrap().take().unwrap();
                Box::pin(std::future::poll_fn(move |cx| {
                    if finished.try_recv().is_ok() {
                        std::task::Poll::Ready(Some(PathBuf::from("/kit")))
                    } else {
                        cx.waker().wake_by_ref();
                        std::task::Poll::Pending
                    }
                }))
            });
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(started, 1);
        assert!(host.is_open() && !worker.is_finished());
        finish.send(()).unwrap();
        while !worker.is_finished() {
            host.poll(|_| unreachable!("one request"));
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(worker.join().unwrap(), Some(PathBuf::from("/kit")));
        assert!(!host.is_open());
    }

    #[test]
    fn closing_the_app_with_a_dialog_open_cancels_it() {
        let (client, mut host) = channel(&Context::default());
        let worker = std::thread::spawn(move || {
            let first = client.run(Spec::new(Kind::PickFile, "Open"));
            // Any dialog asked for after the host is gone is cancelled at once.
            let second = client.run(Spec::new(Kind::PickFile, "Open"));
            (first, second)
        });
        while !host.is_open() {
            host.poll(|_| Box::pin(std::future::pending()));
            std::thread::sleep(Duration::from_millis(1));
        }
        drop(host);
        assert_eq!(worker.join().unwrap(), (None, None));
    }

    #[test]
    fn a_request_waiting_behind_a_closed_host_is_cancelled() {
        let (client, host) = channel(&Context::default());
        drop(host);
        assert_eq!(client.run(Spec::new(Kind::PickFolder, "Pick")), None);
    }
}
