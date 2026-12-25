//! Update checks from GitHub Releases (D-84). The check and the download run on their
//! own thread and never block the UI. A downloaded update is applied after the window
//! has closed (`apply_on_exit`): the installed app runs the new setup silently, the
//! portable app swaps its files in place. Off Windows it only checks and tells the
//! user (D-170): nothing is downloaded or installed.

use eframe::egui::Context;
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use crate::i18n;

/// `owner/name` of the repository whose Releases are checked. The release workflow sets
/// it at build time (D-85); builds from source have none and never update themselves.
pub const REPO: Option<&str> = option_env!("HITSOUNDS_RS_UPDATE_REPO");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const EXE: &str = if cfg!(windows) {
    "hitsounds-rs.exe"
} else {
    "hitsounds-rs"
};
/// Where a portable update is unpacked, next to the exe so the swap is a rename.
const STAGING: &str = ".hitsounds-rs-update";
/// A release asset larger than this is not an update of this app.
const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;
/// The portable archive never unpacks to more than this.
#[cfg(any(windows, test))]
const MAX_UNPACKED: u64 = 1024 * 1024 * 1024;
/// `SHA256SUMS.txt` and its signature are a few hundred bytes.
const MAX_SUMS: u64 = 64 * 1024;
const SUMS: &str = "SHA256SUMS.txt";
const SUMS_SIGNATURE: &str = "SHA256SUMS.txt.minisig";
/// The minisign public key whose secret signs every release's `SHA256SUMS.txt` (D-128).
/// The release workflow signs with it, from the `UPDATE_SIGNING_KEY` secret.
const UPDATE_KEY: &str = include_str!("../update-key.pub");

/// How this copy of the app was installed, which decides the asset it downloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Install {
    /// Installed by the Inno Setup installer (its uninstaller is next to the exe).
    Installed,
    /// Unzipped from the portable archive.
    Portable,
    /// macOS and Linux: the check only tells the user about a new release (D-170).
    Notify,
}

impl Install {
    fn detect(dir: &Path) -> Self {
        if !cfg!(windows) {
            Self::Notify
        } else if dir.join("unins000.exe").is_file() {
            Self::Installed
        } else {
            Self::Portable
        }
    }

    /// The release asset for `version`, named by the release workflow (D-85).
    fn asset_name(self, version: &Version) -> String {
        match self {
            Self::Installed => format!("hitsounds-rs-{version}-setup.exe"),
            Self::Portable => format!("hitsounds-rs-{version}-portable.zip"),
            // A notice downloads nothing, but a release without a package for this OS
            // has nothing to offer here, so it isn't announced (D-169, D-170).
            Self::Notify => notice_asset(std::env::consts::OS, std::env::consts::ARCH, version),
        }
    }
}

/// The package the release workflow builds for `os` and `arch` (`std::env::consts`):
/// `hitsounds-rs-<version>-macos-arm64.dmg` or
/// `hitsounds-rs-<version>-linux-x86_64.AppImage` (D-169).
fn notice_asset(os: &str, arch: &str, version: &Version) -> String {
    let arch = match arch {
        "aarch64" if os == "macos" => "arm64",
        arch => arch,
    };
    match os {
        "macos" => format!("hitsounds-rs-{version}-macos-{arch}.dmg"),
        _ => format!("hitsounds-rs-{version}-linux-{arch}.AppImage"),
    }
}

#[derive(Clone, Debug)]
// Off Windows a `Ready` is never applied (D-170), so its file is never read.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Ready {
    pub version: String,
    /// The release page, for its notes.
    pub notes: String,
    file: PathBuf,
    /// The signed SHA-256 of `file`, checked again just before it is used (D-128).
    sha256: String,
    install: Install,
}

/// Why updates can't work for this copy. Kept as a variant, not text, so App settings
/// says it in whichever language is active (D-151).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    FromSource,
    NoFolder,
    ReadOnly,
    NoDownloadFolder,
}

impl Unavailable {
    fn key(self) -> &'static str {
        match self {
            Self::FromSource => "update-unavailable-source",
            Self::NoFolder => "update-unavailable-folder",
            Self::ReadOnly => "update-unavailable-read-only",
            Self::NoDownloadFolder => "update-unavailable-download-folder",
        }
    }
}

/// A failed check, download or install: an `update-error-*` Fluent key and, for some,
/// a detail from the system that stays as the system wrote it. Formatted only when
/// shown, so a language switch re-renders it (D-151).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateError {
    key: &'static str,
    detail: Option<String>,
}

impl UpdateError {
    const fn new(key: &'static str) -> Self {
        Self { key, detail: None }
    }

    fn with(key: &'static str, detail: impl ToString) -> Self {
        Self {
            key,
            detail: Some(detail.to_string()),
        }
    }

    /// A failure only the system can describe.
    fn other(detail: impl ToString) -> Self {
        Self::with("update-error-other", detail)
    }

    pub fn text(&self) -> String {
        match &self.detail {
            Some(detail) => i18n::tf(self.key, &[("detail", detail.as_str().into())]),
            None => i18n::t(self.key),
        }
    }
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text())
    }
}

#[derive(Clone, Debug, Default)]
pub enum Status {
    #[default]
    Idle,
    /// Updates can't work for this copy, and why.
    Unavailable(Unavailable),
    Checking,
    UpToDate,
    Downloading {
        version: String,
        done: u64,
        total: u64,
    },
    Ready(Ready),
    /// A newer release to get from its page: off Windows nothing is downloaded
    /// (D-170).
    Available {
        version: String,
        /// The release page.
        notes: String,
    },
    Failed(UpdateError),
}

impl Status {
    pub fn busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Downloading { .. })
    }

    pub fn ready(&self) -> Option<&Ready> {
        match self {
            Self::Ready(ready) => Some(ready),
            _ => None,
        }
    }

    /// The release page of a downloaded or announced update.
    pub fn notes(&self) -> Option<&str> {
        match self {
            Self::Ready(ready) => Some(&ready.notes),
            Self::Available { notes, .. } => Some(notes),
            _ => None,
        }
    }
}

static STATUS: Mutex<Status> = Mutex::new(Status::Idle);
static RUNNING: AtomicBool = AtomicBool::new(false);
static RELAUNCH: AtomicBool = AtomicBool::new(false);
/// Mirrors the app setting, so turning checks off also drops a downloaded update.
static ENABLED: AtomicBool = AtomicBool::new(true);

pub fn status() -> Status {
    STATUS.lock().map(|s| s.clone()).unwrap_or_default()
}

fn set(status: Status) {
    if let Ok(mut current) = STATUS.lock() {
        *current = status;
    }
}

/// Start the app again after the update is applied ("Restart to update").
pub fn set_relaunch(relaunch: bool) {
    RELAUNCH.store(relaunch, Ordering::Relaxed);
}

pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

/// Checks for a newer release after `delay` and downloads it, on its own thread.
/// Does nothing while a check runs or once an update is ready.
pub fn check(ctx: &Context, delay: Duration) {
    let Some(repo) = REPO else {
        set(Status::Unavailable(Unavailable::FromSource));
        return;
    };
    let Some(dir) = exe_dir() else {
        set(Status::Unavailable(Unavailable::NoFolder));
        return;
    };
    let install = Install::detect(&dir);
    // D-170: only an in-place update needs to write next to the exe. A notice
    // (macOS, Linux) checks from a read-only folder too.
    if install == Install::Portable && !writable(&dir) {
        set(Status::Unavailable(Unavailable::ReadOnly));
        return;
    }
    let cache = match cache_folder() {
        Some(cache) => cache,
        // A notice downloads nothing, so it needs no download folder.
        None if install == Install::Notify => PathBuf::new(),
        None => {
            set(Status::Unavailable(Unavailable::NoDownloadFolder));
            return;
        }
    };
    if status().ready().is_some() || RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    set(Status::Checking);
    let ctx = ctx.clone();
    let spawned = std::thread::Builder::new()
        .name("update check".into())
        .spawn(move || {
            std::thread::sleep(delay);
            set(Status::Checking);
            ctx.request_repaint();
            set(run(repo, install, &cache, &ctx).unwrap_or_else(Status::Failed));
            RUNNING.store(false, Ordering::Release);
            ctx.request_repaint();
        });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::Release);
        set(Status::Failed(UpdateError::new("update-error-start")));
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
    /// `sha256:<hex>`, which GitHub computes when the asset is uploaded.
    #[serde(default)]
    digest: Option<String>,
}

/// The newest release above `current` that has an asset for `install`. Prereleases
/// count only while `current` is one, so alpha testers move on to the stable
/// release but a stable install never gets an alpha.
fn newest<'a>(
    releases: &'a [Release],
    current: &Version,
    install: Install,
) -> Option<(Version, &'a Release, &'a Asset)> {
    releases
        .iter()
        .filter(|r| !r.draft && (!r.prerelease || !current.pre.is_empty()))
        .filter_map(|r| {
            let version =
                Version::parse(r.tag_name.strip_prefix('v').unwrap_or(&r.tag_name)).ok()?;
            if version <= *current || (!version.pre.is_empty() && current.pre.is_empty()) {
                return None;
            }
            let name = install.asset_name(&version);
            let asset = r.assets.iter().find(|a| a.name == name)?;
            Some((version, r, asset))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .user_agent(format!("hitsounds-rs/{VERSION}"))
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(Duration::from_secs(15 * 60)))
        .build()
        .into()
}

fn net(error: ureq::Error) -> UpdateError {
    match error {
        ureq::Error::StatusCode(403 | 429) => UpdateError::new("update-error-rate-limited"),
        ureq::Error::StatusCode(404) => UpdateError::new("update-error-not-found"),
        error => UpdateError::with("update-error-unreachable", error),
    }
}

fn run(repo: &str, install: Install, cache: &Path, ctx: &Context) -> Result<Status, UpdateError> {
    let current = Version::parse(VERSION).map_err(UpdateError::other)?;
    let agent = agent();
    let releases: Vec<Release> = agent
        .get(format!(
            "https://api.github.com/repos/{repo}/releases?per_page=30"
        ))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call()
        .map_err(net)?
        .body_mut()
        .read_json()
        .map_err(net)?;
    let Some((version, release, asset)) = newest(&releases, &current, install) else {
        if install != Install::Notify {
            let _ = fs::remove_dir_all(cache);
        }
        return Ok(Status::UpToDate);
    };
    // Downloads only ever come from this repository's release files.
    let prefix = format!("https://github.com/{repo}/releases/download/");
    if !asset.browser_download_url.starts_with(&prefix) {
        return Err(UpdateError::new("update-error-not-github"));
    }
    if asset.size > MAX_DOWNLOAD {
        return Err(UpdateError::new("update-error-too-large"));
    }
    // D-128: the checksum comes from the signed list, never from GitHub alone. GitHub's
    // own digest, when there is one, must agree with it.
    let sums = signed_sums(&agent, release, &prefix, &version)?;
    let expected =
        parse_sums(&sums, &asset.name).ok_or(UpdateError::new("update-error-unlisted"))?;
    if let Some(digest) = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        && !digest.eq_ignore_ascii_case(&expected)
    {
        return Err(UpdateError::new("update-error-digest"));
    }
    if install == Install::Notify {
        // D-170: tell, never download. The package was checked against the signed
        // list all the same, so a notice never points at a release that wasn't signed.
        return Ok(Status::Available {
            version: version.to_string(),
            notes: release.html_url.clone(),
        });
    }
    let dir = cache.join(version.to_string());
    remove_others(cache, &dir);
    fs::create_dir_all(&dir).map_err(|e| UpdateError::with("update-error-folder", e))?;
    let file = dir.join(install.asset_name(&version));
    let have = file.is_file() && sha256_file(&file).is_ok_and(|hex| hex == expected);
    if !have {
        download(&agent, asset, &version, &file, &expected, ctx)?;
    }
    Ok(Status::Ready(Ready {
        version: version.to_string(),
        notes: release.html_url.clone(),
        file,
        sha256: expected,
        install,
    }))
}

/// The release's `SHA256SUMS.txt`, once its minisign signature checks out against
/// [`UPDATE_KEY`] with the trusted comment `hitsounds-rs <version>` (D-128). The
/// release workflow uploads both (D-85). A release without them is not installed.
fn signed_sums(
    agent: &ureq::Agent,
    release: &Release,
    prefix: &str,
    version: &Version,
) -> Result<String, UpdateError> {
    let fetch = |name: &str| -> Result<String, UpdateError> {
        let asset = release
            .assets
            .iter()
            .find(|a| a.name == name && a.browser_download_url.starts_with(prefix))
            .ok_or(UpdateError::new("update-error-unsigned"))?;
        agent
            .get(&asset.browser_download_url)
            .call()
            .map_err(net)?
            .body_mut()
            .with_config()
            .limit(MAX_SUMS)
            .read_to_string()
            .map_err(net)
    };
    let sums = fetch(SUMS)?;
    let signature = fetch(SUMS_SIGNATURE)?;
    verify_sums(&sums, &signature, version, UPDATE_KEY)?;
    Ok(sums)
}

fn verify_sums(
    sums: &str,
    signature: &str,
    version: &Version,
    key: &str,
) -> Result<(), UpdateError> {
    let bad = |_| UpdateError::new("update-error-signature");
    let key = minisign_verify::PublicKey::decode(key)
        .map_err(|_| UpdateError::new("update-error-key"))?;
    let signature = minisign_verify::Signature::decode(signature).map_err(bad)?;
    key.verify(sums.as_bytes(), &signature, false)
        .map_err(bad)?;
    // The comment is signed too: a signed list from another release can't pass.
    if signature.trusted_comment() != format!("hitsounds-rs {version}") {
        return Err(UpdateError::new("update-error-signature"));
    }
    Ok(())
}

/// `sha256sum` format: `<hex>  <name>` (or `<hex> *<name>`).
fn parse_sums(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (hex, file) = line.trim().split_once(char::is_whitespace)?;
        let file = file.trim_start().trim_start_matches('*');
        (file == name && hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| hex.to_ascii_lowercase())
    })
}

fn download(
    agent: &ureq::Agent,
    asset: &Asset,
    version: &Version,
    file: &Path,
    expected: &str,
    ctx: &Context,
) -> Result<(), UpdateError> {
    let progress = |done| {
        set(Status::Downloading {
            version: version.to_string(),
            done,
            total: asset.size,
        });
        ctx.request_repaint();
    };
    progress(0);
    let part = file.with_extension("part");
    let failed = |e: io::Error| UpdateError::with("update-error-download", e);
    let mut response = agent.get(&asset.browser_download_url).call().map_err(net)?;
    let mut reader = response
        .body_mut()
        .with_config()
        .limit(MAX_DOWNLOAD)
        .reader();
    let mut write_part = || -> Result<(u64, String), UpdateError> {
        let mut out = io::BufWriter::new(fs::File::create(&part).map_err(failed)?);
        let mut hasher = Sha256::new();
        let mut buf = vec![0; 64 * 1024];
        let (mut done, mut shown) = (0u64, 0u64);
        loop {
            let n = reader.read(&mut buf).map_err(failed)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            out.write_all(&buf[..n]).map_err(failed)?;
            done += n as u64;
            if done - shown >= 512 * 1024 {
                shown = done;
                progress(done);
            }
        }
        out.flush().map_err(failed)?;
        Ok((done, hex(&hasher.finalize())))
    };
    let (done, actual) = match write_part() {
        Ok(result) => result,
        Err(e) => {
            let _ = fs::remove_file(&part);
            return Err(e);
        }
    };
    if done != asset.size || actual != expected {
        let _ = fs::remove_file(&part);
        return Err(UpdateError::new("update-error-checksum"));
    }
    fs::rename(&part, file).map_err(failed)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    io::copy(&mut file, &mut hasher)?;
    Ok(hex(&hasher.finalize()))
}

/// Downloads of other versions are no longer needed.
fn remove_others(cache: &Path, keep: &Path) {
    if let Ok(entries) = fs::read_dir(cache) {
        for entry in entries.flatten() {
            if entry.path() != keep {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

/// Downloads go to the local app data folder (D-128): a roaming profile would copy
/// a setup exe to other machines, and nothing there needs to roam.
fn cache_folder() -> Option<PathBuf> {
    crate::worker::local_folder().map(|d| d.join("updates"))
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(Path::to_path_buf)
}

fn writable(dir: &Path) -> bool {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let probe = dir.join(format!(
        ".hitsounds-rs-write-test-{}-{stamp}",
        std::process::id()
    ));
    let ok = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .is_ok();
    if ok {
        let _ = fs::remove_file(&probe);
    }
    ok
}

/// Known release files that a portable update may rename to `<name>.old`.
const RELEASE_OLD_FILES: [&str; 12] = [
    "hitsounds-rs.exe.old",
    "hitsounds_rs.pdb.old",
    "onnxruntime.dll.old",
    "LICENSE.txt.old",
    "THIRD_PARTY_NOTICES.md.old",
    "THIRD_PARTY_LICENSES.txt.old",
    "onnxruntime-LICENSE.txt.old",
    "onnxruntime-ThirdPartyNotices.txt.old",
    "Inter-OFL.txt.old",
    "IBMPlexMono-OFL.txt.old",
    "NotoSansCJK-OFL.txt.old",
    "Phosphor-MIT.txt.old",
];

/// Removes what a portable update left behind: the old files it renamed and its
/// staging folder. Runs at startup, when the old exe is no longer running. An old file
/// whose new one is missing stays: an update that failed and couldn't put it back left
/// the only copy there (D-213).
pub fn tidy() {
    tidy_in(
        crate::worker::config_folder(),
        cache_folder(),
        exe_dir(),
        cfg!(windows),
    );
}

/// [`tidy`] with the folders and the OS passed in. `windows` is whether the portable
/// updater can have left files in `exe_dir`; elsewhere it only notifies (D-170), so the
/// folder the exe is in, which can be a shared one such as `/usr/bin`, is not scanned.
fn tidy_in(
    config: Option<PathBuf>,
    cache: Option<PathBuf>,
    exe_dir: Option<PathBuf>,
    windows: bool,
) {
    // Older versions put downloads in the roaming config folder, not the cache (D-128).
    if let Some(old) = config.map(|d| d.join("updates"))
        && Some(&old) != cache.as_ref()
    {
        let _ = fs::remove_dir_all(old);
    }
    if !windows {
        return;
    }
    let Some(dir) = exe_dir else { return };
    let _ = fs::remove_dir_all(dir.join(STAGING));
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path.with_extension("").is_file()
                && path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                    RELEASE_OLD_FILES
                        .iter()
                        .any(|known| known.eq_ignore_ascii_case(n))
                })
            {
                let _ = fs::remove_file(path);
            }
        }
    }
}

/// Off Windows nothing is downloaded, so there is nothing to apply (D-170).
#[cfg(not(windows))]
pub fn apply_on_exit() {}

/// Applies a downloaded update once the window has closed. A failure is reported
/// and the update is tried again at the next exit.
#[cfg(windows)]
pub fn apply_on_exit() {
    let Some(ready) = status().ready().cloned() else {
        return;
    };
    let relaunch = RELAUNCH.load(Ordering::Relaxed);
    if !ENABLED.load(Ordering::Relaxed) && !relaunch {
        return;
    }
    if crate::platform::other_instances(EXE) > 0 {
        if relaunch {
            message(&i18n::tf(
                "update-exit-waiting",
                &[("version", ready.version.as_str().into())],
            ));
        }
        return;
    }
    let result = open_verified(&ready.file, &ready.sha256).and_then(|file| match ready.install {
        Install::Installed => run_installer(&ready.file, file, relaunch)
            .map(|()| None)
            .map_err(UpdateError::other),
        Install::Portable => swap_portable(file, relaunch),
        Install::Notify => Ok(None),
    });
    let said = |key: &str, error: String| {
        i18n::tf(
            key,
            &[
                ("version", ready.version.as_str().into()),
                ("error", error.into()),
            ],
        )
    };
    match result {
        Ok(None) => {}
        Ok(Some(error)) => message(&said("update-exit-not-started", error.to_string())),
        Err(error) => {
            let mut text = said("update-exit-failed", error.text());
            // Files are missing until the user puts them back, so don't promise a retry.
            if error.key != NOT_PUT_BACK {
                text = format!("{text}\n\n{}", i18n::t("update-exit-retry"));
            }
            message(&text);
        }
    }
}

#[cfg(windows)]
fn message(text: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title(i18n::t("update-exit-title"))
        .set_description(text)
        .show();
}

#[cfg(windows)]
/// Opens the downloaded update so no other program can change, replace or delete it,
/// and checks it is still the file whose signed checksum was verified (D-128). Hours
/// can pass between the download and the app closing. Keep the file open until the
/// update has been used.
fn open_verified(path: &Path, sha256: &str) -> Result<fs::File, UpdateError> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 0x1;
    let mut file = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .map_err(|e| UpdateError::with("update-error-open", e))?;
    let mut hasher = Sha256::new();
    io::copy(&mut file, &mut hasher).map_err(UpdateError::other)?;
    if hex(&hasher.finalize()) != sha256 {
        // Its own handle shares no delete access, so close it first.
        drop(file);
        let _ = fs::remove_file(path);
        return Err(UpdateError::new("update-error-changed"));
    }
    Ok(file)
}

#[cfg(windows)]
/// The installer is per user (no UAC prompt) and closes this process if it is still
/// exiting (D-85). `verified` is held open until the installer has started.
fn run_installer(setup: &Path, verified: fs::File, relaunch: bool) -> io::Result<()> {
    let mut command = std::process::Command::new(setup);
    command.args([
        "/VERYSILENT",
        "/SUPPRESSMSGBOXES",
        "/NORESTART",
        "/CLOSEAPPLICATIONS",
        "/SP-",
    ]);
    command.arg(format!("/LOG={}", setup.with_extension("log").display()));
    if relaunch {
        command.arg("/relaunch=1");
    }
    let spawned = command.spawn().map(drop);
    drop(verified);
    spawned
}

#[cfg(windows)]
/// Updates the portable copy this exe runs from, and starts the new one when
/// `relaunch`. See [`swap_and_start`].
fn swap_portable(archive: fs::File, relaunch: bool) -> Result<Option<io::Error>, UpdateError> {
    let dir = exe_dir().ok_or(UpdateError::new("update-unavailable-folder"))?;
    swap_and_start(&dir, archive, |exe| {
        if relaunch {
            std::process::Command::new(exe).spawn()?;
        }
        Ok(())
    })
}

#[cfg(any(windows, test))]
/// Unpacks the portable archive in `dir`, swaps its files in ([`swap_files`]), then
/// calls `start` with the new exe. The update is done once the files are swapped, so a
/// `start` that fails is given back beside the success, not as a failed update (D-213).
fn swap_and_start(
    dir: &Path,
    archive: impl Read + io::Seek,
    start: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<Option<io::Error>, UpdateError> {
    let staging = dir.join(STAGING);
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(UpdateError::other)?;
    // D-130: a zip library panic is a failed update, not a crash at exit.
    let names = hs_session::catch_panic::catch("The update archive", || unpack(archive, &staging))
        .map_err(UpdateError::other)
        .and_then(|unpacked| unpacked)
        .inspect_err(|_| {
            let _ = fs::remove_dir_all(&staging);
        })?;
    if !names.iter().any(|n| n == EXE) {
        let _ = fs::remove_dir_all(&staging);
        return Err(UpdateError::with("update-error-archive-no-exe", EXE));
    }
    let result = swap_files(dir, &staging, &names);
    let _ = fs::remove_dir_all(&staging);
    result?;
    Ok(start(&dir.join(EXE)).err())
}

/// The error of an update that failed and couldn't put every old file back.
#[cfg(any(windows, test))]
const NOT_PUT_BACK: &str = "update-error-not-put-back";

#[cfg(any(windows, test))]
/// One file an update is replacing.
struct Swap {
    /// Where the new file came from, and goes back to when the update fails.
    staged: PathBuf,
    target: PathBuf,
    /// The file it replaces, renamed. `None` for a file the old version didn't have.
    old: Option<PathBuf>,
}

#[cfg(any(windows, test))]
/// Moves each of `names` from `staging` into `dir`, renaming the current file to `.old`
/// first (Windows allows renaming a running exe or loaded DLL). Any failure puts back
/// the files already swapped.
fn swap_files(dir: &Path, staging: &Path, names: &[String]) -> Result<(), UpdateError> {
    let mut swaps: Vec<Swap> = Vec::new();
    let result = names.iter().try_for_each(|name| -> io::Result<()> {
        let (staged, target) = (staging.join(name), dir.join(name));
        let old = dir.join(format!("{name}.old"));
        // The rename replaces an `.old` from before. With no current file, an `.old` is
        // what an earlier failed update couldn't put back: the only copy, so keep it.
        if target.exists() {
            fs::rename(&target, &old)?;
        }
        let old = old.exists().then_some(old);
        swaps.push(Swap {
            staged: staged.clone(),
            target: target.clone(),
            old,
        });
        fs::rename(staged, target)
    });
    result.map_err(|error| {
        let stuck = put_back(&swaps);
        if stuck.is_empty() {
            UpdateError::other(error)
        } else {
            UpdateError::with(NOT_PUT_BACK, format!("{error}; {}", stuck.join("; ")))
        }
    })
}

#[cfg(any(windows, test))]
/// Undoes `swaps`, last first: each new file goes back to staging, then the old one to
/// its place. Returns what could not be done, for the user. The old file stays under its
/// `.old` name then, and [`tidy_in`] leaves it there.
fn put_back(swaps: &[Swap]) -> Vec<String> {
    let mut stuck = Vec::new();
    for swap in swaps.iter().rev() {
        let moved = if swap.target.exists() {
            fs::rename(&swap.target, &swap.staged)
        } else {
            Ok(())
        };
        let done = match &swap.old {
            // Tried even if the new file wouldn't move, since this replaces it.
            Some(old) => fs::rename(old, &swap.target),
            None => moved,
        };
        if let Err(error) = done {
            let path = swap.old.as_ref().unwrap_or(&swap.target);
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            stuck.push(format!("{name}: {error}"));
        }
    }
    stuck
}

#[cfg(any(windows, test))]
/// Extracts the archive's files into `into`. The portable archive is flat, so any
/// entry in a folder, with a name the release never uses, twice, or unpacking past
/// [`MAX_UNPACKED`] is refused (D-128).
fn unpack(archive: impl Read + io::Seek, into: &Path) -> Result<Vec<String>, UpdateError> {
    let bad = |e: zip::result::ZipError| UpdateError::with("update-error-archive-unreadable", e);
    let mut zip = zip::ZipArchive::new(archive).map_err(bad)?;
    let mut names: Vec<String> = Vec::new();
    let mut left = MAX_UNPACKED;
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(bad)?;
        if entry.is_dir() {
            return Err(UpdateError::new("update-error-archive-folders"));
        }
        let name = entry
            .enclosed_name()
            .filter(|p| p.components().count() == 1)
            .and_then(|p| p.to_str().map(str::to_owned))
            .filter(|name| release_file_name(name))
            .ok_or(UpdateError::new("update-error-archive-name"))?;
        if names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
            return Err(UpdateError::new("update-error-archive-twice"));
        }
        let mut out = fs::File::create_new(into.join(&name)).map_err(UpdateError::other)?;
        // The size in the header can lie, so the copy itself is capped.
        let written = io::copy(&mut entry.take(left + 1), &mut out).map_err(UpdateError::other)?;
        if written > left {
            return Err(UpdateError::new("update-error-archive-too-large"));
        }
        left -= written;
        names.push(name);
    }
    Ok(names)
}

#[cfg(any(windows, test))]
/// A name the release workflow could give a file (D-85): letters, digits, `.`, `_`
/// and `-`, not starting with a dot, and not a Windows device name such as `NUL`.
fn release_file_name(name: &str) -> bool {
    const DEVICES: [&str; 22] = [
        "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
        "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
    ];
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    !name.is_empty()
        && !name.starts_with('.')
        && !name.ends_with(['.', ' '])
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && !DEVICES.contains(&stem.as_str())
}

/// Whether process `pid` is a running hitsounds-rs other than this one, such as the
/// writer of a recovery copy (D-131).
pub fn runs_this_app(pid: u32) -> bool {
    pid != std::process::id()
        && crate::platform::process_image(pid)
            .is_some_and(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(EXE)))
}

/// Opens a release page in the default browser.
pub fn open_notes(url: &str) {
    let Some(repo) = REPO else {
        return;
    };
    let prefix = format!("https://github.com/{repo}/releases/");
    if !url.starts_with(&prefix) {
        return;
    }
    crate::platform::open_url(url);
}

/// The repository's wiki (D-161), or `None` for a build from source, which has no
/// repository set (D-84).
pub fn wiki_url() -> Option<String> {
    REPO.map(|repo| format!("https://github.com/{repo}/wiki"))
}

/// Opens the wiki in the default browser.
pub fn open_wiki() {
    if let Some(url) = wiki_url() {
        crate::platform::open_url(&url);
    }
}

/// What App settings says about updates, in the active language (D-151).
pub fn describe(status: &Status) -> String {
    match status {
        Status::Idle => i18n::t("update-status-idle"),
        Status::Unavailable(why) => i18n::t(why.key()),
        Status::Checking => i18n::t("update-status-checking"),
        Status::UpToDate => i18n::tf("update-status-up-to-date", &[("version", VERSION.into())]),
        Status::Downloading {
            version,
            done,
            total,
        } => {
            let percent = (*done as f64 / (*total).max(1) as f64 * 100.0).min(100.0);
            i18n::tf(
                "update-status-downloading",
                &[
                    ("version", version.as_str().into()),
                    ("percent", format!("{percent:.0}").into()),
                ],
            )
        }
        Status::Ready(ready) => i18n::tf(
            "update-status-ready",
            &[("version", ready.version.as_str().into())],
        ),
        Status::Available { version, .. } => i18n::tf(
            "update-status-available",
            &[("version", version.as_str().into())],
        ),
        Status::Failed(error) => {
            i18n::tf("update-status-failed", &[("error", error.text().into())])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, prerelease: bool, assets: &[&str]) -> Release {
        Release {
            tag_name: tag.into(),
            html_url: format!("https://github.com/o/r/releases/tag/{tag}"),
            draft: false,
            prerelease,
            assets: assets
                .iter()
                .map(|name| Asset {
                    name: (*name).into(),
                    size: 1,
                    browser_download_url: format!(
                        "https://github.com/o/r/releases/download/{tag}/{name}"
                    ),
                    digest: None,
                })
                .collect(),
        }
    }

    #[test]
    fn tidy_cleans_the_exe_folder_only_where_the_portable_updater_works() {
        for windows in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let (exe, config, cache) = (
                root.path().join("app"),
                root.path().join("config"),
                root.path().join("cache"),
            );
            for dir in [&exe, &config.join("updates"), &cache] {
                fs::create_dir_all(dir).unwrap();
            }
            fs::create_dir_all(exe.join(STAGING)).unwrap();
            fs::write(exe.join("onnxruntime.dll.old"), b"old").unwrap();
            fs::write(exe.join("onnxruntime.dll"), b"new").unwrap();
            fs::write(exe.join("hitsounds-rs.exe"), b"exe").unwrap();
            fs::write(exe.join("unrelated.old"), b"mine").unwrap();
            tidy_in(
                Some(config.clone()),
                Some(cache.clone()),
                Some(exe.clone()),
                windows,
            );
            // What an update left behind goes only on Windows; nothing else ever does.
            assert_eq!(exe.join(STAGING).exists(), !windows, "windows {windows}");
            assert_eq!(
                exe.join("onnxruntime.dll.old").exists(),
                !windows,
                "windows {windows}"
            );
            assert!(exe.join("hitsounds-rs.exe").is_file());
            assert!(exe.join("unrelated.old").is_file());
            // The old download folder in the config folder goes everywhere, and the
            // current one is not touched.
            assert!(!config.join("updates").exists(), "windows {windows}");
            assert!(cache.is_dir());
        }
    }

    #[test]
    fn tidy_keeps_an_old_file_whose_new_one_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path();
        for name in [
            "hitsounds-rs.exe",
            "hitsounds-rs.exe.old",
            "onnxruntime.dll.old",
        ] {
            fs::write(exe.join(name), name).unwrap();
        }
        tidy_in(None, None, Some(exe.to_path_buf()), true);
        assert!(!exe.join("hitsounds-rs.exe.old").exists());
        // A failed update left the only copy of the runtime here (D-213).
        assert!(exe.join("onnxruntime.dll.old").is_file());
    }

    /// An app folder with `current` in it and the update's `new` files staged, each
    /// holding `old <name>` or `new <name>`.
    fn swap_folder(current: &[&str], new: &[&str]) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path().join(STAGING);
        fs::create_dir(&staging).unwrap();
        for name in current {
            fs::write(dir.path().join(name), format!("old {name}")).unwrap();
        }
        for name in new {
            fs::write(staging.join(name), format!("new {name}")).unwrap();
        }
        (dir, staging)
    }

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    #[test]
    fn a_failed_swap_puts_every_old_file_back() {
        // `b` was never unpacked, so the swap fails after `a` and `new.txt` are in.
        let (dir, staging) = swap_folder(&["a", "b"], &["a", "new.txt"]);
        let read = |name: &str| fs::read_to_string(dir.path().join(name)).ok();
        let error = swap_files(dir.path(), &staging, &names(&["a", "new.txt", "b"])).unwrap_err();
        assert_eq!(error.key, "update-error-other");
        assert_eq!(read("a").as_deref(), Some("old a"));
        assert_eq!(read("b").as_deref(), Some("old b"));
        assert_eq!(read("new.txt"), None);
        for old in ["a.old", "b.old", "new.txt.old"] {
            assert_eq!(read(old), None, "{old}");
        }
        // The new files are back in staging, not deleted.
        assert_eq!(fs::read(staging.join("a")).unwrap(), b"new a");
        assert_eq!(fs::read(staging.join("new.txt")).unwrap(), b"new new.txt");
    }

    #[test]
    fn a_file_that_cannot_be_put_back_is_named() {
        let (dir, staging) = swap_folder(&["a"], &[]);
        let swap = |name: &str| Swap {
            staged: staging.join(name),
            target: dir.path().join(name),
            old: Some(dir.path().join(format!("{name}.old"))),
        };
        // Nothing is at `gone.old`, so it can't be moved. The rest still is.
        fs::rename(dir.path().join("a"), dir.path().join("a.old")).unwrap();
        let stuck = put_back(&[swap("a"), swap("gone")]);
        assert_eq!(stuck.len(), 1, "{stuck:?}");
        assert!(stuck[0].starts_with("gone.old: "), "{stuck:?}");
        assert_eq!(fs::read(dir.path().join("a")).unwrap(), b"old a");
    }

    #[test]
    fn a_swap_keeps_the_only_copy_an_earlier_failure_left() {
        let (dir, staging) = swap_folder(&["a.old"], &["a"]);
        // The second name fails, so `a` goes back to what the earlier update left.
        assert!(swap_files(dir.path(), &staging, &names(&["a", "missing"])).is_err());
        assert_eq!(fs::read(dir.path().join("a")).unwrap(), b"old a.old");
    }

    #[test]
    fn an_update_that_cannot_start_the_new_version_is_still_an_update() {
        let (dir, _) = swap_folder(&[EXE], &[]);
        let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        zip.start_file(EXE, zip::write::SimpleFileOptions::default())
            .unwrap();
        io::Write::write_all(&mut zip, b"new exe").unwrap();
        let archive = zip.finish().unwrap();
        let started = swap_and_start(dir.path(), archive, |exe| {
            assert_eq!(
                fs::read(exe).unwrap(),
                b"new exe",
                "swapped before it starts"
            );
            Err(io::Error::other("blocked"))
        });
        assert_eq!(started.unwrap().unwrap().to_string(), "blocked");
        assert_eq!(fs::read(dir.path().join(EXE)).unwrap(), b"new exe");
        assert!(!dir.path().join(STAGING).exists());
    }

    fn both(version: &str) -> [String; 2] {
        [
            format!("hitsounds-rs-{version}-setup.exe"),
            format!("hitsounds-rs-{version}-portable.zip"),
        ]
    }

    fn pick(releases: &[Release], current: &str, install: Install) -> Option<String> {
        newest(releases, &Version::parse(current).unwrap(), install).map(|(v, _, _)| v.to_string())
    }

    #[test]
    fn an_alpha_moves_to_newer_alphas_and_the_stable_release() {
        let a2 = both("0.1.0-alpha.2");
        let stable = both("0.1.0");
        let releases = [
            release("v0.1.0-alpha.2", true, &[&a2[0], &a2[1]]),
            release("v0.1.0", false, &[&stable[0], &stable[1]]),
        ];
        assert_eq!(
            pick(&releases[..1], "0.1.0-alpha.1", Install::Installed).as_deref(),
            Some("0.1.0-alpha.2")
        );
        assert_eq!(
            pick(&releases, "0.1.0-alpha.1", Install::Portable).as_deref(),
            Some("0.1.0")
        );
    }

    #[test]
    fn an_alpha_moves_on_to_the_beta() {
        let b1 = both("0.1.0-beta.1");
        let releases = [release("v0.1.0-beta.1", true, &[&b1[0], &b1[1]])];
        for install in [Install::Installed, Install::Portable] {
            assert_eq!(
                pick(&releases, "0.1.0-alpha.2", install).as_deref(),
                Some("0.1.0-beta.1")
            );
        }
        assert_eq!(pick(&releases, "0.1.0-beta.1", Install::Installed), None);
    }

    #[test]
    fn a_beta_install_moves_on_to_the_next_beta() {
        // D-85: a beta install takes the newer prerelease whether the previous beta
        // was marked as latest or prerelease.
        for (current, next, current_pre) in [
            ("0.1.0-beta.1", "0.1.0-beta.2", false),
            ("0.1.0-beta.2", "0.1.0-beta.3", false),
            ("0.1.0-beta.3", "0.1.0-beta.4", false),
            ("0.1.0-beta.4", "0.1.0-beta.5", true),
        ] {
            let cur = both(current);
            let nxt = both(next);
            let releases = [
                release(&format!("v{next}"), true, &[&nxt[0], &nxt[1]]),
                release(&format!("v{current}"), current_pre, &[&cur[0], &cur[1]]),
            ];
            for install in [Install::Installed, Install::Portable] {
                assert_eq!(pick(&releases, current, install).as_deref(), Some(next));
            }
            assert_eq!(pick(&releases, next, Install::Installed), None);
        }
    }

    #[test]
    fn a_beta_install_moves_on_to_v1_and_v1_skips_prereleases() {
        let v1 = both("1.0.0");
        let v1_1_beta = both("1.1.0-beta.1");
        let b5 = both("0.1.0-beta.5");
        let releases = [
            release("v1.1.0-beta.1", true, &[&v1_1_beta[0], &v1_1_beta[1]]),
            release("v1.0.0", false, &[&v1[0], &v1[1]]),
            release("v0.1.0-beta.5", true, &[&b5[0], &b5[1]]),
        ];
        // A 0.1.0-beta.5 install picks up 1.0.0 when published (before any 1.1.0-beta.1).
        for install in [Install::Installed, Install::Portable] {
            assert_eq!(
                pick(&releases[1..], "0.1.0-beta.5", install).as_deref(),
                Some("1.0.0")
            );
            // A 1.0.0 stable install ignores later prereleases.
            assert_eq!(pick(&releases, "1.0.0", install), None);
        }
    }

    /// v1.1.0 (D-154 to D-161): a 1.0.0 install, installed or portable, updates to it.
    #[test]
    fn a_v1_install_moves_on_to_v1_1() {
        let v1_1 = both("1.1.0");
        let v1 = both("1.0.0");
        let releases = [
            release("v1.1.0", false, &[&v1_1[0], &v1_1[1]]),
            release("v1.0.0", false, &[&v1[0], &v1[1]]),
        ];
        for install in [Install::Installed, Install::Portable] {
            assert_eq!(pick(&releases, "1.0.0", install).as_deref(), Some("1.1.0"));
            assert_eq!(pick(&releases, "1.1.0", install), None);
        }
    }

    /// v1.2.0 (D-150 to D-172): a 1.1.0 install, installed or portable, updates to it.
    /// It is the first release with a macOS and a Linux package, so a build there
    /// hears about it too (D-169, D-170).
    #[test]
    fn a_v1_1_install_moves_on_to_v1_2() {
        let v1_2 = both("1.2.0");
        let v1_1 = both("1.1.0");
        let version = Version::parse("1.2.0").unwrap();
        let (mac, linux) = (
            notice_asset("macos", "aarch64", &version),
            notice_asset("linux", "x86_64", &version),
        );
        let releases = [
            release(
                "v1.2.0",
                false,
                &[&v1_2[0], &v1_2[1], &mac, &linux, SUMS, SUMS_SIGNATURE],
            ),
            release("v1.1.0", false, &[&v1_1[0], &v1_1[1]]),
        ];
        for install in [Install::Installed, Install::Portable, Install::Notify] {
            assert_eq!(
                pick(&releases, "1.1.0", install).as_deref(),
                Some("1.2.0"),
                "{install:?}"
            );
            assert_eq!(pick(&releases, "1.2.0", install), None, "{install:?}");
        }
    }

    /// v1.3.0 (D-173 to D-193): a 1.2.0 install on any OS, installed, portable or
    /// told only, moves on to it.
    #[test]
    fn a_v1_2_install_moves_on_to_v1_3() {
        let v1_3 = both("1.3.0");
        let v1_2 = both("1.2.0");
        let assets = |v: &str| {
            let version = Version::parse(v).unwrap();
            (
                notice_asset("macos", "aarch64", &version),
                notice_asset("linux", "x86_64", &version),
            )
        };
        let ((mac3, linux3), (mac2, linux2)) = (assets("1.3.0"), assets("1.2.0"));
        let releases = [
            release(
                "v1.3.0",
                false,
                &[&v1_3[0], &v1_3[1], &mac3, &linux3, SUMS, SUMS_SIGNATURE],
            ),
            release(
                "v1.2.0",
                false,
                &[&v1_2[0], &v1_2[1], &mac2, &linux2, SUMS, SUMS_SIGNATURE],
            ),
        ];
        for install in [Install::Installed, Install::Portable, Install::Notify] {
            assert_eq!(
                pick(&releases, "1.2.0", install).as_deref(),
                Some("1.3.0"),
                "{install:?}"
            );
            assert_eq!(pick(&releases, "1.3.0", install), None, "{install:?}");
        }
    }

    /// v1.3.1 hotfix: a 1.3.0 install on any OS, installed, portable or told only,
    /// moves on to it.
    #[test]
    fn a_v1_3_install_moves_on_to_v1_3_1() {
        let v1_3_1 = both("1.3.1");
        let v1_3 = both("1.3.0");
        let assets = |v: &str| {
            let version = Version::parse(v).unwrap();
            (
                notice_asset("macos", "aarch64", &version),
                notice_asset("linux", "x86_64", &version),
            )
        };
        let ((mac_new, linux_new), (mac_old, linux_old)) = (assets("1.3.1"), assets("1.3.0"));
        let releases = [
            release(
                "v1.3.1",
                false,
                &[
                    &v1_3_1[0],
                    &v1_3_1[1],
                    &mac_new,
                    &linux_new,
                    SUMS,
                    SUMS_SIGNATURE,
                ],
            ),
            release(
                "v1.3.0",
                false,
                &[
                    &v1_3[0],
                    &v1_3[1],
                    &mac_old,
                    &linux_old,
                    SUMS,
                    SUMS_SIGNATURE,
                ],
            ),
        ];
        for install in [Install::Installed, Install::Portable, Install::Notify] {
            assert_eq!(
                pick(&releases, "1.3.0", install).as_deref(),
                Some("1.3.1"),
                "{install:?}"
            );
            assert_eq!(pick(&releases, "1.3.1", install), None, "{install:?}");
        }
    }

    /// v1.3.2 patch: a 1.3.1 install on any OS, installed, portable or told only,
    /// moves on to it.
    #[test]
    fn a_v1_3_1_install_moves_on_to_v1_3_2() {
        let v1_3_2 = both("1.3.2");
        let v1_3_1 = both("1.3.1");
        let assets = |v: &str| {
            let version = Version::parse(v).unwrap();
            (
                notice_asset("macos", "aarch64", &version),
                notice_asset("linux", "x86_64", &version),
            )
        };
        let ((mac_new, linux_new), (mac_old, linux_old)) = (assets("1.3.2"), assets("1.3.1"));
        let releases = [
            release(
                "v1.3.2",
                false,
                &[
                    &v1_3_2[0],
                    &v1_3_2[1],
                    &mac_new,
                    &linux_new,
                    SUMS,
                    SUMS_SIGNATURE,
                ],
            ),
            release(
                "v1.3.1",
                false,
                &[
                    &v1_3_1[0],
                    &v1_3_1[1],
                    &mac_old,
                    &linux_old,
                    SUMS,
                    SUMS_SIGNATURE,
                ],
            ),
        ];
        for install in [Install::Installed, Install::Portable, Install::Notify] {
            assert_eq!(
                pick(&releases, "1.3.1", install).as_deref(),
                Some("1.3.2"),
                "{install:?}"
            );
            assert_eq!(pick(&releases, "1.3.2", install), None, "{install:?}");
        }
    }

    /// v1.4.0 release: a 1.3.2 install on any OS, installed, portable or told only,
    /// moves on to it.
    #[test]
    fn a_v1_3_2_install_moves_on_to_v1_4_0() {
        let v1_4_0 = both("1.4.0");
        let v1_3_2 = both("1.3.2");
        let assets = |v: &str| {
            let version = Version::parse(v).unwrap();
            (
                notice_asset("macos", "aarch64", &version),
                notice_asset("linux", "x86_64", &version),
            )
        };
        let ((mac_new, linux_new), (mac_old, linux_old)) = (assets("1.4.0"), assets("1.3.2"));
        let releases = [
            release(
                "v1.4.0",
                false,
                &[
                    &v1_4_0[0],
                    &v1_4_0[1],
                    &mac_new,
                    &linux_new,
                    SUMS,
                    SUMS_SIGNATURE,
                ],
            ),
            release(
                "v1.3.2",
                false,
                &[
                    &v1_3_2[0],
                    &v1_3_2[1],
                    &mac_old,
                    &linux_old,
                    SUMS,
                    SUMS_SIGNATURE,
                ],
            ),
        ];
        for install in [Install::Installed, Install::Portable, Install::Notify] {
            assert_eq!(
                pick(&releases, "1.3.2", install).as_deref(),
                Some("1.4.0"),
                "{install:?}"
            );
            assert_eq!(pick(&releases, "1.4.0", install), None, "{install:?}");
        }
    }

    /// v1.5.0 release: a 1.4.0 install on any OS, installed, portable or told only,
    /// moves on to it.
    #[test]
    fn a_v1_4_0_install_moves_on_to_v1_5_0() {
        let v1_5_0 = both("1.5.0");
        let v1_4_0 = both("1.4.0");
        let assets = |v: &str| {
            let version = Version::parse(v).unwrap();
            (
                notice_asset("macos", "aarch64", &version),
                notice_asset("linux", "x86_64", &version),
            )
        };
        let ((mac_new, linux_new), (mac_old, linux_old)) = (assets("1.5.0"), assets("1.4.0"));
        let releases = [
            release(
                "v1.5.0",
                false,
                &[
                    &v1_5_0[0],
                    &v1_5_0[1],
                    &mac_new,
                    &linux_new,
                    SUMS,
                    SUMS_SIGNATURE,
                ],
            ),
            release(
                "v1.4.0",
                false,
                &[
                    &v1_4_0[0],
                    &v1_4_0[1],
                    &mac_old,
                    &linux_old,
                    SUMS,
                    SUMS_SIGNATURE,
                ],
            ),
        ];
        for install in [Install::Installed, Install::Portable, Install::Notify] {
            assert_eq!(
                pick(&releases, "1.4.0", install).as_deref(),
                Some("1.5.0"),
                "{install:?}"
            );
            assert_eq!(pick(&releases, "1.5.0", install), None, "{install:?}");
        }
    }

    /// v1.5.1 release: a 1.5.0 install on any OS, installed, portable or told only,
    /// moves on to it.
    #[test]
    fn a_v1_5_0_install_moves_on_to_v1_5_1() {
        let v1_5_1 = both("1.5.1");
        let v1_5_0 = both("1.5.0");
        let assets = |v: &str| {
            let version = Version::parse(v).unwrap();
            (
                notice_asset("macos", "aarch64", &version),
                notice_asset("linux", "x86_64", &version),
            )
        };
        let ((mac_new, linux_new), (mac_old, linux_old)) = (assets("1.5.1"), assets("1.5.0"));
        let releases = [
            release(
                "v1.5.1",
                false,
                &[
                    &v1_5_1[0],
                    &v1_5_1[1],
                    &mac_new,
                    &linux_new,
                    SUMS,
                    SUMS_SIGNATURE,
                ],
            ),
            release(
                "v1.5.0",
                false,
                &[
                    &v1_5_0[0],
                    &v1_5_0[1],
                    &mac_old,
                    &linux_old,
                    SUMS,
                    SUMS_SIGNATURE,
                ],
            ),
        ];
        for install in [Install::Installed, Install::Portable, Install::Notify] {
            assert_eq!(
                pick(&releases, "1.5.0", install).as_deref(),
                Some("1.5.1"),
                "{install:?}"
            );
            assert_eq!(pick(&releases, "1.5.1", install), None, "{install:?}");
        }
    }

    /// v1.5.5 release: a 1.5.1 install on any OS, installed, portable or told only,
    /// moves on to it.
    #[test]
    fn a_v1_5_1_install_moves_on_to_v1_5_5() {
        let v1_5_5 = both("1.5.5");
        let v1_5_1 = both("1.5.1");
        let assets = |v: &str| {
            let version = Version::parse(v).unwrap();
            (
                notice_asset("macos", "aarch64", &version),
                notice_asset("linux", "x86_64", &version),
            )
        };
        let ((mac_new, linux_new), (mac_old, linux_old)) = (assets("1.5.5"), assets("1.5.1"));
        let releases = [
            release(
                "v1.5.5",
                false,
                &[
                    &v1_5_5[0],
                    &v1_5_5[1],
                    &mac_new,
                    &linux_new,
                    SUMS,
                    SUMS_SIGNATURE,
                ],
            ),
            release(
                "v1.5.1",
                false,
                &[
                    &v1_5_1[0],
                    &v1_5_1[1],
                    &mac_old,
                    &linux_old,
                    SUMS,
                    SUMS_SIGNATURE,
                ],
            ),
        ];
        for install in [Install::Installed, Install::Portable, Install::Notify] {
            assert_eq!(
                pick(&releases, "1.5.1", install).as_deref(),
                Some("1.5.5"),
                "{install:?}"
            );
            assert_eq!(pick(&releases, "1.5.5", install), None, "{install:?}");
        }
    }

    #[test]
    fn a_stable_install_never_gets_a_prerelease() {
        let a = both("0.2.0-alpha.1");
        let releases = [release("v0.2.0-alpha.1", true, &[&a[0], &a[1]])];
        assert_eq!(pick(&releases, "0.1.0", Install::Installed), None);
        // Even one that was not marked as a prerelease on GitHub.
        let releases = [release("v0.2.0-alpha.1", false, &[&a[0], &a[1]])];
        assert_eq!(pick(&releases, "0.1.0", Install::Installed), None);
    }

    #[test]
    fn drafts_older_versions_and_releases_without_the_asset_are_skipped() {
        let new = both("0.3.0");
        let mut draft = release("v0.4.0", false, &[]);
        draft.draft = true;
        let releases = [
            draft,
            release("v0.0.9", false, &[]),
            release("v0.3.0", false, &[&new[0]]),
            release("not-a-version", false, &[]),
        ];
        assert_eq!(
            pick(&releases, "0.2.0", Install::Installed).as_deref(),
            Some("0.3.0")
        );
        assert_eq!(pick(&releases, "0.2.0", Install::Portable), None);
        assert_eq!(pick(&releases, "0.3.0", Install::Installed), None);
    }

    #[test]
    fn the_install_kind_follows_the_os() {
        // D-170: off Windows every copy only gets a notice, installed or not.
        let dir = tempfile::tempdir().unwrap();
        let (portable, installed) = if cfg!(windows) {
            (Install::Portable, Install::Installed)
        } else {
            (Install::Notify, Install::Notify)
        };
        assert_eq!(Install::detect(dir.path()), portable);
        fs::write(dir.path().join("unins000.exe"), b"").unwrap();
        assert_eq!(Install::detect(dir.path()), installed);
    }

    #[test]
    fn a_notice_needs_a_package_for_this_os() {
        // D-169, D-170: a release with only Windows files isn't announced on macOS or
        // Linux, and one with this OS's package is.
        let package = notice_asset(
            std::env::consts::OS,
            std::env::consts::ARCH,
            &Version::parse("0.3.0").unwrap(),
        );
        let releases = [
            release("v0.4.0", false, &["hitsounds-rs-0.4.0-setup.exe", SUMS]),
            release("v0.3.0", false, &[&package, SUMS, SUMS_SIGNATURE]),
        ];
        assert_eq!(
            pick(&releases, "0.2.0", Install::Notify).as_deref(),
            Some("0.3.0")
        );
        assert_eq!(pick(&releases, "0.3.0", Install::Notify), None);
        let available = Status::Available {
            version: "0.3.0".into(),
            notes: releases[1].html_url.clone(),
        };
        assert_eq!(available.notes(), Some(releases[1].html_url.as_str()));
        assert!(available.ready().is_none() && !available.busy());
    }

    #[test]
    fn notice_packages_are_named_as_the_release_workflow_names_them() {
        let v = Version::parse("1.5.5").unwrap();
        assert_eq!(
            notice_asset("macos", "aarch64", &v),
            "hitsounds-rs-1.5.5-macos-arm64.dmg"
        );
        assert_eq!(
            notice_asset("linux", "x86_64", &v),
            "hitsounds-rs-1.5.5-linux-x86_64.AppImage"
        );
    }

    #[test]
    fn sums_are_read_in_sha256sum_format() {
        let hex = "ab".repeat(32);
        let text = format!(
            "{}  other.zip\n{} *hitsounds-rs-0.1.0-setup.exe\n",
            "cd".repeat(32),
            hex.to_uppercase()
        );
        assert_eq!(parse_sums(&text, "hitsounds-rs-0.1.0-setup.exe"), Some(hex));
        assert_eq!(parse_sums(&text, "missing.zip"), None);
        assert_eq!(parse_sums("short  a.zip", "a.zip"), None);
    }

    #[test]
    fn the_portable_archive_must_be_flat() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("hitsounds-rs.exe", options).unwrap();
        zip.write_all(b"exe").unwrap();
        zip.start_file("../evil.dll", options).unwrap();
        zip.write_all(b"x").unwrap();
        zip.finish().unwrap();
        let into = dir.path().join("out");
        fs::create_dir(&into).unwrap();
        assert!(unpack(fs::File::open(&archive).unwrap(), &into).is_err());
        assert!(!dir.path().join("evil.dll").exists());
    }

    #[test]
    fn archive_names_the_release_never_uses_are_refused() {
        // D-128: a stream colon, a device name, a hidden file or a repeat.
        for names in [
            &["hitsounds-rs.exe", "onnxruntime.dll:payload"][..],
            &["hitsounds-rs.exe", "NUL.txt"],
            &["hitsounds-rs.exe", ".hidden"],
            &["hitsounds-rs.exe", "HITSOUNDS-RS.EXE"],
        ] {
            let dir = tempfile::tempdir().unwrap();
            let archive = dir.path().join("a.zip");
            let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
            for name in names {
                zip.start_file(*name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(b"x").unwrap();
            }
            zip.finish().unwrap();
            let into = dir.path().join("out");
            fs::create_dir(&into).unwrap();
            assert!(
                unpack(fs::File::open(&archive).unwrap(), &into).is_err(),
                "{names:?}"
            );
        }
        assert!(release_file_name("hitsounds-rs-0.1.0.pdb"));
        assert!(release_file_name("onnxruntime-ThirdPartyNotices.txt"));
        assert!(!release_file_name("com1"));
    }

    /// A throwaway key pair made with rsign for this test, and a list it signed with
    /// the trusted comment `hitsounds-rs 0.2.0`.
    const TEST_KEY: &str = "untrusted comment: minisign public key: E0887EDA9DE83B70\nRWRwO+id2n6I4NKgpgu3Wh6N+Y53d0/bRQa9nFd/8sW2Uy+4a4UnteCV\n";
    const TEST_SUMS: &str = "abababababababababababababababababababababababababababababababab  hitsounds-rs-0.2.0-setup.exe\ncdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd  hitsounds-rs-0.2.0-portable.zip\n";
    const TEST_SIGNATURE: &str = "untrusted comment: signature from rsign secret key\nRURwO+id2n6I4DKnXI3gTG50eQ7kWFo6BmIeWfu0+v7rac9TMTaVu7DVu39dkqB58YJr+/6QdXswejWxzsUn6CRKMD37IvEzQw4=\ntrusted comment: hitsounds-rs 0.2.0\nxP1cmHtd0/fgkv9oylRaJLu/E2slAzg7F7GiH9wK0ZfB+DwXFGn5bBeCAUEIXvHGaSkY3GLkCqjSggG7SNsgBg==\n";

    #[test]
    fn only_a_list_signed_for_this_version_is_trusted() {
        // Updates are signed, and the signature names the version it is for (D-128).
        let v = |s: &str| Version::parse(s).unwrap();
        assert!(verify_sums(TEST_SUMS, TEST_SIGNATURE, &v("0.2.0"), TEST_KEY).is_ok());
        // The same signature on another release, a changed list, or another key.
        assert!(verify_sums(TEST_SUMS, TEST_SIGNATURE, &v("0.2.1"), TEST_KEY).is_err());
        let tampered = TEST_SUMS.replacen("abab", "0000", 1);
        assert!(verify_sums(&tampered, TEST_SIGNATURE, &v("0.2.0"), TEST_KEY).is_err());
        assert!(verify_sums(TEST_SUMS, TEST_SIGNATURE, &v("0.2.0"), UPDATE_KEY).is_err());
        assert!(verify_sums(TEST_SUMS, "", &v("0.2.0"), TEST_KEY).is_err());
        // The real key reads.
        assert!(minisign_verify::PublicKey::decode(UPDATE_KEY).is_ok());
    }

    /// Only the in-place updater opens a download (D-170), and the sharing mode it
    /// locks with is Win32's.
    #[cfg(windows)]
    #[test]
    fn a_verified_update_is_locked_until_used_and_a_changed_one_is_dropped() {
        // D-128: a copy of a small system exe stands in for the setup.
        let dir = tempfile::tempdir().unwrap();
        let setup = dir.path().join("setup.exe");
        fs::copy(r"C:\Windows\System32\where.exe", &setup).unwrap();
        let sha = sha256_file(&setup).unwrap();
        let held = open_verified(&setup, &sha).unwrap();
        assert!(
            fs::OpenOptions::new().write(true).open(&setup).is_err(),
            "nothing else may write it"
        );
        assert!(fs::remove_file(&setup).is_err(), "nor delete it");
        let ran = std::process::Command::new(&setup)
            .arg("/?")
            .output()
            .unwrap();
        assert!(ran.status.success(), "it still runs while held");
        drop(held);

        fs::write(&setup, b"changed").unwrap();
        assert!(open_verified(&setup, &sha).is_err());
        assert!(!setup.exists(), "a changed download is discarded");
    }

    #[test]
    fn a_flat_archive_unpacks() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        for name in ["hitsounds-rs.exe", "onnxruntime.dll"] {
            zip.start_file(name, options).unwrap();
            zip.write_all(name.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let into = dir.path().join("out");
        fs::create_dir(&into).unwrap();
        assert_eq!(
            unpack(fs::File::open(&archive).unwrap(), &into).unwrap(),
            ["hitsounds-rs.exe", "onnxruntime.dll"]
        );
        assert_eq!(
            fs::read(into.join("onnxruntime.dll")).unwrap(),
            b"onnxruntime.dll"
        );
    }
}
