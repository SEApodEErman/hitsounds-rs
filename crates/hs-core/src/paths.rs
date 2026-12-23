//! Checks for paths and names that come from a project file (D-126, D-127). A project
//! can be hand-edited or come from someone else, so a name it gives must not lead a
//! write out of the project folder, and a path it gives must not reach the network
//! unless the user trusts that place.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Whether `name` is one plain file or folder name, as Windows allows it: not empty, not
/// `.` or `..`, no separators, drive colons or other reserved characters, not a Windows
/// reserved device name (`CON`, `NUL`, `COM1`, ...), and not ending in a dot or space,
/// which Windows strips. Joined to a folder, it stays in that folder.
pub fn is_plain_name(name: &str) -> bool {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.ends_with(['.', ' '])
        || name.chars().any(is_reserved_char)
    {
        return false;
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    !is_windows_device_name(stem)
}

/// A character Windows doesn't allow in a file name.
fn is_reserved_char(c: char) -> bool {
    c.is_control() || r#"<>:"/\|?*"#.contains(c)
}

/// `name` as a plain name ([`is_plain_name`]), for a file or folder macOS or Linux let
/// someone name in a way a project can't store (D-211). A plain name comes back as it
/// is. Otherwise reserved characters become `_`, dots and spaces at the end go, and a
/// device name gets a `_` in front, so `C4?.wav` gives `C4_.wav` and `aux` gives `_aux`.
pub fn plain_name(name: &str) -> Cow<'_, str> {
    if is_plain_name(name) {
        return Cow::Borrowed(name);
    }
    let mut plain: String = name
        .chars()
        .map(|c| if is_reserved_char(c) { '_' } else { c })
        .collect();
    plain.truncate(plain.trim_end_matches(['.', ' ']).len());
    // Only a device name or nothing at all is left to fix.
    if !is_plain_name(&plain) {
        plain.insert(0, '_');
    }
    Cow::Owned(plain)
}

fn is_windows_device_name(stem: &str) -> bool {
    let bytes = stem.as_bytes();
    match bytes.len() {
        3 => {
            stem.eq_ignore_ascii_case("con")
                || stem.eq_ignore_ascii_case("prn")
                || stem.eq_ignore_ascii_case("aux")
                || stem.eq_ignore_ascii_case("nul")
        }
        4 => {
            // Compared as bytes: four bytes can be two letters (`да`) or one emoji, and
            // cutting the text after the third would panic inside a character.
            let (prefix, digit) = (&bytes[..3], bytes[3]);
            (prefix.eq_ignore_ascii_case(b"com") || prefix.eq_ignore_ascii_case(b"lpt"))
                && matches!(digit, b'1'..=b'9')
        }
        _ => false,
    }
}

// A path a project stores follows Windows rules on every OS (D-165): `\` and `/` both
// separate names, and the drive, UNC and verbatim prefixes are read from the text. On
// Unix, `std::path` would treat `\` as part of a name and find no prefix at all, so
// nothing below goes through `Path::components`.

fn is_separator(c: char) -> bool {
    c == '\\' || c == '/'
}

/// How a stored path starts.
#[derive(Debug, PartialEq)]
enum Root<'a> {
    /// Relative, or rooted without a drive (`\Windows`): nothing to reach out to.
    Local,
    /// `C:\…`, `C:x` and `\\?\C:\…`.
    Drive,
    /// `\\server\share` and `\\?\UNC\server\share`, with the server as written.
    Unc(&'a str),
    /// A device path (`\\.\pipe\…`) or another verbatim path (`\\?\GLOBALROOT\…`).
    Device,
}

fn root_of(text: &str) -> Root<'_> {
    let mut chars = text.chars();
    let first_two = (chars.next(), chars.next());
    if let (Some(a), Some(b)) = first_two
        && is_separator(a)
        && is_separator(b)
    {
        // Both are one byte, so this slices on a character boundary.
        let rest = &text[2..];
        // A bare `\\.` or `\\?` is a device path, not the server `.` or `?`.
        if rest == "." || rest == "?" {
            return Root::Device;
        }
        let mut rest_chars = rest.chars();
        if let (Some(marker @ ('?' | '.')), Some(sep)) = (rest_chars.next(), rest_chars.next())
            && is_separator(sep)
        {
            let after = &rest[2..];
            if marker == '.' {
                return Root::Device;
            }
            // Only the all-backslash form `\\?\` is verbatim to Windows; `//?/` is
            // treated like it for safety, but never as a local drive.
            if !text.starts_with(r"\\?\") {
                return Root::Device;
            }
            if let Some(unc) = after.get(..4)
                && unc.eq_ignore_ascii_case(r"unc\")
            {
                return unc_server(&after[4..], |c| c == '\\');
            }
            // A verbatim path takes only `\` as a separator, so `\\?\C:/x` is not a drive.
            let mut drive = after.chars();
            return match (drive.next(), drive.next(), drive.next()) {
                (Some(letter), Some(':'), tail)
                    if letter.is_ascii_alphabetic() && tail.is_none_or(|c| c == '\\') =>
                {
                    Root::Drive
                }
                _ => Root::Device,
            };
        }
        return unc_server(rest, is_separator);
    }
    match first_two {
        (Some(letter), Some(':')) if letter.is_ascii_alphabetic() => Root::Drive,
        _ => Root::Local,
    }
}

/// The server in what follows `\\` or `\\?\UNC\`.
fn unc_server(rest: &str, separator: fn(char) -> bool) -> Root<'_> {
    let end = rest.find(separator).unwrap_or(rest.len());
    Root::Unc(&rest[..end])
}

/// The names a stored path is made of, split on both separators. Empty names (a doubled
/// or trailing separator) are dropped.
fn stored_names(text: &str) -> impl Iterator<Item = &str> {
    text.split(is_separator).filter(|name| !name.is_empty())
}

/// Whether `path` is relative and made of plain names only, so joining it to a folder
/// stays inside that folder.
pub fn is_inside(path: &Path) -> bool {
    let Some(text) = path.to_str() else {
        return false;
    };
    // A first name that is empty (rooted) or `.` is not a plain relative path. A `.`
    // after the first name is a no-op, as in `std::path`.
    if text.is_empty() || text.starts_with(is_separator) || text == "." {
        return false;
    }
    let mut names = text.split(is_separator).filter(|name| !name.is_empty());
    let Some(first) = names.next() else {
        return false;
    };
    is_plain_name(first) && names.all(|name| name == "." || is_plain_name(name))
}

/// Whether opening `path` could reach another computer or a device rather than a drive:
/// a UNC path (`\\server\share`), its verbatim form (`\\?\UNC\server\share`), a device
/// path (`\\.\pipe\…`) or any other verbatim path (`\\?\GLOBALROOT\…`). Only drive
/// paths (`C:\…`, `\\?\C:\…`) and relative paths are local. Windows signs in to a
/// server with the user's credentials as soon as one of its paths is opened (D-127).
pub fn is_network(path: &Path) -> bool {
    !matches!(root_of(&path.to_string_lossy()), Root::Local | Root::Drive)
}

/// The server a UNC path names, lower-cased: `nas` for `\\NAS\share\kit`.
pub fn network_server(path: &Path) -> Option<String> {
    match root_of(&path.to_string_lossy()) {
        Root::Unc(server) => {
            let server = server.to_lowercase();
            (!server.is_empty()).then_some(server)
        }
        _ => None,
    }
}

/// A relative path a project stores, as a path on this OS. A project saved on Windows
/// holds `samples\kick.wav`, which on Unix names one file with a backslash in it, so
/// the names are split on both separators and joined again (D-165). A rooted path or
/// one with a drive, UNC or verbatim prefix is returned as it is, as is every path on
/// Windows.
pub fn from_stored(stored: &Path) -> PathBuf {
    from_stored_on(stored, cfg!(windows))
}

fn from_stored_on(stored: &Path, windows: bool) -> PathBuf {
    let Some(text) = stored.to_str() else {
        return stored.to_path_buf();
    };
    if windows
        || !text.contains('\\')
        || text.starts_with(is_separator)
        || root_of(text) != Root::Local
    {
        return stored.to_path_buf();
    }
    stored_names(text)
        .filter(|name| *name != ".")
        .collect::<PathBuf>()
}

/// `folder` joined with a stored path ([`from_stored`]), as a project folder joins its
/// sample, stem and mapset paths. Only a relative path is joined. A network path, or a
/// path with a drive or a root that this OS does not read (`C:\Kits\kick.wav` or
/// `\Windows\x` on Unix), is returned as it is, so it fails as a missing file and does
/// not turn into a made-up relative path such as `<folder>/C:\Kits\kick.wav`. Joining
/// never checks for `..`: a name that must stay inside the folder is checked with
/// [`is_inside`] (D-126).
pub fn join_stored(folder: &Path, stored: &Path) -> PathBuf {
    join_stored_on(folder, stored, cfg!(windows))
}

fn join_stored_on(folder: &Path, stored: &Path, windows: bool) -> PathBuf {
    if is_network(stored) {
        return stored.to_path_buf();
    }
    if windows {
        return folder.join(stored);
    }
    let rooted = stored
        .to_str()
        .is_some_and(|text| text.starts_with(is_separator) || root_of(text) != Root::Local);
    if rooted {
        return stored.to_path_buf();
    }
    folder.join(from_stored_on(stored, false))
}

/// The names of a stored path, split on both separators, for a check such as "starts
/// with `samples`, then `kits`". Not meant for building a path (use [`from_stored`]).
pub fn stored_parts(stored: &Path) -> Vec<String> {
    stored_names(&stored.to_string_lossy())
        .filter(|name| *name != ".")
        .map(str::to_owned)
        .collect()
}

/// A path on this computer as a key: equal keys name the same file. Windows ignores
/// case, slash style and the verbatim prefix (`\\?\C:\x` is `C:\x`); every other OS has
/// case-sensitive names and one separator, so the text is the key (D-165). Paths that
/// `osu!.db` stores are not keyed here: they stay lowercase with `\` on every OS.
pub fn host_key(path: &Path) -> String {
    host_key_on(path, cfg!(windows))
}

fn host_key_on(path: &Path, windows: bool) -> String {
    let text = path.to_string_lossy();
    if !windows {
        return text.into_owned();
    }
    strip_verbatim(&text).replace('/', "\\").to_lowercase()
}

/// `text` without the verbatim prefix that `canonicalize` adds on Windows: `\\?\C:\x` is
/// `C:\x` and `\\?\UNC\srv\share` is `\\srv\share`. Windows reads `UNC` in any case. Any
/// other text is returned as it is. This is the one place that does it, so a path is the
/// same key wherever it is compared.
pub fn strip_verbatim(text: &str) -> String {
    let unc = text
        .get(..8)
        .filter(|head| head.eq_ignore_ascii_case(r"\\?\UNC\"))
        .map(|_| &text[8..]);
    if let Some(rest) = unc {
        format!(r"\\{rest}")
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        text.to_owned()
    }
}

/// Whether `child` is `parent` or inside it, comparing whole names so `C:\Songs2` is
/// not inside `C:\Songs`. Both paths should be resolved already (symlinks and `..`).
/// Windows ignores case, slash style and the verbatim prefix; other OSes compare names
/// exactly. An empty path or `.` contains nothing. Nothing here touches the disk.
pub fn is_under(child: &Path, parent: &Path) -> bool {
    is_under_on(child, parent, cfg!(windows))
}

/// Where a path starts, and the names after that. The root is read from the text, not
/// from empty leading names, so `/`, `//x`, `\`, `C:\`, `C:` and `\server\share` are
/// each a different root.
struct Anchored {
    root: String,
    names: Vec<String>,
}

impl Anchored {
    /// `key` is a [`host_key_on`] key: `\` is the only separator on Windows, `/` elsewhere.
    fn parse(key: &str, windows: bool) -> Self {
        let sep = if windows { '\\' } else { '/' };
        let names_of = |text: &str| -> Vec<String> {
            text.split(sep)
                .filter(|name| !name.is_empty() && *name != ".")
                .map(str::to_owned)
                .collect()
        };
        if !windows {
            let root = if key.starts_with('/') { "/" } else { "" };
            return Self {
                root: root.to_owned(),
                names: names_of(key),
            };
        }
        let mut chars = key.chars();
        let (first, second) = (chars.next(), chars.next());
        if first == Some(sep) && second == Some(sep) {
            // `\\server\share`, or a device such as `\\.\pipe` or `\\?\C:`: the first two
            // names are the root. A `.` or `?` among them is the device marker and not a
            // no-op, so `\\.\pipe\x` is not inside `\\pipe\x`.
            let mut parts = key[2..].split(sep).filter(|name| !name.is_empty());
            let mut root = String::from(r"\\");
            root.push_str(parts.next().unwrap_or_default());
            if let Some(share) = parts.next() {
                root.push('\\');
                root.push_str(share);
            }
            return Self {
                root,
                names: names_of(&parts.collect::<Vec<_>>().join(r"\")),
            };
        }
        if let (Some(letter), Some(':')) = (first, second)
            && letter.is_ascii_alphabetic()
        {
            // `C:\x` is rooted on the drive; `C:x` is relative to the drive's own folder.
            let rooted = key[2..].starts_with(sep);
            return Self {
                root: format!("{letter}:{}", if rooted { "\\" } else { "" }),
                names: names_of(&key[2..]),
            };
        }
        let root = if first == Some(sep) { "\\" } else { "" };
        Self {
            root: root.to_owned(),
            names: names_of(key),
        }
    }

    /// An empty path or `.`: nothing to be inside.
    fn is_empty(&self) -> bool {
        self.root.is_empty() && self.names.is_empty()
    }
}

fn is_under_on(child: &Path, parent: &Path, windows: bool) -> bool {
    let child = Anchored::parse(&host_key_on(child, windows), windows);
    let parent = Anchored::parse(&host_key_on(parent, windows), windows);
    !parent.is_empty() && child.root == parent.root && child.names.starts_with(&parent.names)
}

/// A name as osu! compares file names: ignoring case, and with composed and decomposed
/// forms the same, so `が` typed as one character matches `か` plus a combining mark,
/// which macOS stores for names it composed itself (D-166).
pub fn name_key(name: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    name.nfc().collect::<String>().to_lowercase()
}

/// The entry of `names` that osu! would open for `wanted` (D-166): an exact match if
/// there is one, then one that differs only in Unicode form, then one that differs in
/// case as well. When several differ only in case, the first in sorted order wins, so
/// the answer does not depend on the order the disk listed them in.
pub fn pick_name<'a>(names: impl IntoIterator<Item = &'a str>, wanted: &str) -> Option<&'a str> {
    use unicode_normalization::UnicodeNormalization;
    let composed: String = wanted.nfc().collect();
    let key = name_key(wanted);
    // 0 = exact, 1 = same in NFC, 2 = same ignoring case.
    let mut best: Option<(u8, &str)> = None;
    for name in names {
        let rank = if name == wanted {
            0
        } else if name.nfc().eq(composed.chars()) {
            1
        } else if name_key(name) == key {
            2
        } else {
            continue;
        };
        if best.is_none_or(|(r, n)| (rank, name) < (r, n)) {
            best = Some((rank, name));
        }
    }
    best.map(|(_, name)| name)
}

/// Whether the file `on_disk` is the one hitsounds-rs recorded as `recorded` (D-166).
///
/// Finding a file osu! will read ignores case ([`pick_name`]), but **owning** a file
/// leads to deleting and overwriting it, so it depends on the disk, not on the OS. The
/// names must be identical, or equal by [`name_key`] and one file on disk, which
/// `same_file(recorded, on_disk)` answers (the caller looks; this module does no I/O).
/// On a case-sensitive disk `SOFT-HITCLAP.WAV` is a different file from
/// `soft-hitclap.wav` and may be the user's: it is reported or asked about, never
/// deleted. On a disk that ignores case (Windows, default macOS APFS, NTFS or exFAT
/// mounted on Linux) the spellings are one file, so it is ours, and a manifest written
/// with lower-cased names keeps working.
pub fn owns(recorded: &str, on_disk: &str, same_file: impl Fn(&str, &str) -> bool) -> bool {
    recorded == on_disk || (name_key(recorded) == name_key(on_disk) && same_file(recorded, on_disk))
}

/// The entry of `names` that is the file `wanted` names on disk (D-166): the exact name,
/// else one that [`owns`] by `same_file`, picked as [`pick_name`] picks.
pub fn same_file_name<'a>(
    names: impl IntoIterator<Item = &'a str>,
    wanted: &str,
    same_file: impl Fn(&str, &str) -> bool,
) -> Option<&'a str> {
    let key = name_key(wanted);
    let candidates = names
        .into_iter()
        .filter(|name| *name == wanted || (name_key(name) == key && same_file(wanted, name)));
    pick_name(candidates, wanted)
}

/// The files of `on_disk` that `recorded` names own, by [`owns`]: each recorded name
/// claims at most one file, the file of exactly that name first, then an unclaimed one
/// that is the same file on disk ([`same_file_name`]). On a case-sensitive disk that is
/// never a variant in case; on a disk that ignores case it is the one file of that name.
pub fn claim_owned<'a, 'b>(
    recorded: impl IntoIterator<Item = &'b str>,
    on_disk: impl IntoIterator<Item = &'a str>,
    same_file: impl Fn(&str, &str) -> bool,
) -> BTreeSet<&'a str> {
    let on_disk: Vec<&str> = on_disk.into_iter().collect();
    let recorded: BTreeSet<&str> = recorded.into_iter().collect();
    let mut claimed: BTreeSet<&str> = BTreeSet::new();
    let mut unplaced = Vec::new();
    for name in recorded {
        match on_disk.iter().find(|file| **file == name) {
            Some(file) => {
                claimed.insert(file);
            }
            None => unplaced.push(name),
        }
    }
    for name in unplaced {
        let free = on_disk
            .iter()
            .copied()
            .filter(|file| !claimed.contains(file));
        if let Some(file) = same_file_name(free, name, &same_file) {
            claimed.insert(file);
        }
    }
    claimed
}

/// Names with a value each, looked up as osu! does ([`pick_name`]) but in time that does
/// not grow with the number of names: a mapset folder's files and sizes. Two names that
/// differ only in case are both kept.
#[derive(Debug, Clone, PartialEq)]
pub struct NameIndex<T> {
    exact: BTreeMap<String, T>,
    /// Names by [`name_key`], each list in sorted order.
    by_key: BTreeMap<String, Vec<String>>,
}

impl<T> Default for NameIndex<T> {
    fn default() -> Self {
        Self {
            exact: BTreeMap::new(),
            by_key: BTreeMap::new(),
        }
    }
}

impl<T> NameIndex<T> {
    pub fn new(items: impl IntoIterator<Item = (String, T)>) -> Self {
        let exact: BTreeMap<String, T> = items.into_iter().collect();
        let mut by_key: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for name in exact.keys() {
            by_key.entry(name_key(name)).or_default().push(name.clone());
        }
        Self { exact, by_key }
    }

    /// The name as it is in the index, and its value, for the name osu! would open.
    pub fn find(&self, wanted: &str) -> Option<(&str, &T)> {
        use unicode_normalization::UnicodeNormalization;
        if let Some((name, value)) = self.exact.get_key_value(wanted) {
            return Some((name, value));
        }
        let names = self.by_key.get(&name_key(wanted))?;
        let composed: String = wanted.nfc().collect();
        let name = names
            .iter()
            .find(|name| name.nfc().eq(composed.chars()))
            .or(names.first())?;
        self.exact
            .get_key_value(name.as_str())
            .map(|(name, value)| (name.as_str(), value))
    }

    /// Every name, in sorted order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.exact.keys().map(String::as_str)
    }
}

/// The servers the user has chosen files on, so a project may use network paths there
/// (D-127). Local paths are always allowed. A network path is allowed only when its
/// server is trusted; device and other verbatim paths never are. Nothing here touches
/// the network.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NetworkTrust(BTreeSet<String>);

impl NetworkTrust {
    /// Trusts the server of `path`, if it names one.
    pub fn trust(&mut self, path: &Path) {
        if let Some(server) = network_server(path) {
            self.0.insert(server);
        }
    }

    /// Trusts a server by name, as settings store it.
    pub fn trust_server(&mut self, server: &str) {
        let server = server.trim().trim_start_matches(['\\', '/']).to_lowercase();
        if !server.is_empty() {
            self.0.insert(server);
        }
    }

    pub fn allows(&self, path: &Path) -> bool {
        !is_network(path) || network_server(path).is_some_and(|s| self.0.contains(&s))
    }

    pub fn servers(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

impl<P: AsRef<Path>> FromIterator<P> for NetworkTrust {
    fn from_iter<I: IntoIterator<Item = P>>(paths: I) -> Self {
        let mut trust = Self::default();
        for path in paths {
            trust.trust(path.as_ref());
        }
        trust
    }
}

/// The message for a network path a project names on a server the user hasn't used
/// (D-127). Callers treat the file as missing.
pub fn untrusted_message(path: &Path) -> String {
    format!(
        "{} is on a network location you haven't chosen in hitsounds-rs, so it wasn't opened. Choose it again to use it.",
        path.display()
    )
}

/// Whether `hex` is a lowercase SHA-256 digest: exactly 64 hex digits.
pub fn is_sha256(hex: &str) -> bool {
    hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_names_are_single_windows_names() {
        for name in [
            "Piano",
            "Piano (2)",
            "C#4.wav",
            "60.ogg",
            "soft-hitclap3.wav",
            "été",
        ] {
            assert!(is_plain_name(name), "{name}");
        }
        for name in [
            "",
            ".",
            "..",
            "a/b",
            r"a\b",
            "C:",
            "C:x",
            "x:stream",
            "a?",
            "a*",
            "a\"",
            "trailing.",
            "trailing ",
            "nul\0",
            "tab\t",
            "CON",
            "nul",
            "COM1.wav",
            "lpt9.ogg",
        ] {
            assert!(!is_plain_name(name), "{name:?}");
        }
    }

    #[test]
    fn names_of_four_bytes_that_are_not_four_letters_are_plain() {
        // A device name such as COM1 is four bytes, and so are these stems.
        for name in ["да.mp3", "aあ.osu", "1猫.wav", "éé.osu", "🎵.wav", "🎹"] {
            assert!(is_plain_name(name), "{name}");
            assert!(is_inside(Path::new(name)), "{name}");
            assert_eq!(plain_name(name), name);
        }
        for name in ["com1", "LPT9.wav", "Com3 .ogg"] {
            assert!(!is_plain_name(name), "{name}");
        }
    }

    #[test]
    fn any_name_can_be_made_plain() {
        for (name, plain) in [
            ("Piano", "Piano"),
            ("C4?.wav", "C4_.wav"),
            ("Piano: C4.wav", "Piano_ C4.wav"),
            ("aux", "_aux"),
            ("CON", "_CON"),
            ("com1.wav", "_com1.wav"),
            ("Soft. .", "Soft"),
            ("aux.", "_aux"),
            ("..", "_"),
            ("", "_"),
            (r"a\b", "a_b"),
            ("tab\t", "tab_"),
        ] {
            assert_eq!(plain_name(name), plain, "{name:?}");
            assert!(is_plain_name(plain), "{plain:?}");
        }
    }

    #[test]
    fn inside_paths_never_leave_their_folder() {
        assert!(is_inside(Path::new(r"samples\kits\Piano\C4.wav")));
        assert!(is_inside(Path::new(
            "samples/rendered/0123456789abcdef/b0.wav"
        )));
        for path in [
            "",
            r"..\x",
            r"samples\..\..\x",
            r"C:\Windows\x",
            r"\Windows\x",
            r"\\server\share\x",
            r"\\?\C:\x",
            r"samples\x:ads",
            r".\x",
        ] {
            assert!(!is_inside(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn network_paths_are_recognised() {
        for path in [
            r"\\server\share\kit",
            r"\\?\UNC\server\share\kit",
            r"\\.\pipe\x",
            "//server/share/kit",
        ] {
            assert!(is_network(Path::new(path)), "{path}");
        }
        for path in [
            r"C:\Kits\Piano",
            r"\\?\C:\Kits",
            r"samples\kick.wav",
            r"D:x",
        ] {
            assert!(!is_network(Path::new(path)), "{path}");
        }
        assert!(is_network(Path::new(
            r"\\?\GLOBALROOT\Device\Mup\server\share"
        )));
    }

    #[test]
    fn only_trusted_servers_are_allowed() {
        let trust: NetworkTrust = [r"\\NAS\kits\Piano", r"C:\Kits"].into_iter().collect();
        assert_eq!(trust.servers().collect::<Vec<_>>(), ["nas"]);
        for path in [
            r"\\nas\kits\Rhodes",
            r"\\NAS\other\x.wav",
            r"\\?\UNC\nas\kits\x.wav",
            r"C:\anything",
            r"samples\kick.wav",
        ] {
            assert!(trust.allows(Path::new(path)), "{path}");
        }
        for path in [
            r"\\attacker\share\x.wav",
            r"\\nas.attacker\share\x.wav",
            r"\\.\pipe\nas",
            r"\\?\GLOBALROOT\Device\Mup\nas\kits",
        ] {
            assert!(!trust.allows(Path::new(path)), "{path}");
        }
        let mut named = NetworkTrust::default();
        named.trust_server(r"\\Studio-PC");
        assert!(named.allows(Path::new(r"\\studio-pc\share\a.wav")));
    }

    #[test]
    fn stored_paths_read_the_same_on_every_os() {
        // D-165: nothing here depends on the OS the tests run on.
        assert_eq!(root_of(r"C:\Kits"), Root::Drive);
        assert_eq!(root_of("c:/kits"), Root::Drive);
        assert_eq!(root_of(r"\\?\C:\Kits"), Root::Drive);
        assert_eq!(root_of(r"\\?\C:"), Root::Drive);
        assert_eq!(root_of(r"\\server\share\x"), Root::Unc("server"));
        assert_eq!(root_of("//server/share"), Root::Unc("server"));
        assert_eq!(root_of(r"\\?\UNC\Server\share"), Root::Unc("Server"));
        assert_eq!(root_of(r"\\?\unc\Server\share"), Root::Unc("Server"));
        assert_eq!(root_of(r"\\.\pipe\x"), Root::Device);
        assert_eq!(root_of(r"\\?\GLOBALROOT\x"), Root::Device);
        assert_eq!(root_of(r"\\?\C:x"), Root::Device);
        // A verbatim prefix written with slashes is never a local drive.
        assert_eq!(root_of("//?/C:/x"), Root::Device);
        assert_eq!(root_of(r"samples\kick.wav"), Root::Local);
        assert_eq!(root_of(r"\Windows\x"), Root::Local);
        assert_eq!(root_of("/home/me/kits"), Root::Local);
        assert_eq!(root_of("é"), Root::Local);
        // A verbatim path takes only `\`, so a `/` after the drive keeps it non-local.
        assert_eq!(root_of(r"\\?\C:/foo"), Root::Device);
        assert_eq!(root_of(r"\\?\C:\foo/bar"), Root::Drive);
        assert_eq!(root_of(r"\\?\UNC\srv/x\share"), Root::Unc("srv/x"));
        assert!(is_network(Path::new(r"\\?\C:/foo")));
        // A bare `\\.` or `\\?` is a device, not a server named `.` or `?`.
        for bare in [r"\\.", r"\\?", "//.", "//?"] {
            assert_eq!(root_of(bare), Root::Device, "{bare}");
            assert!(is_network(Path::new(bare)), "{bare}");
            assert_eq!(network_server(Path::new(bare)), None, "{bare}");
        }
        assert_eq!(root_of(r"\\.x\share"), Root::Unc(".x"));

        assert!(!is_network(Path::new("/home/me/kits")));
        assert!(!is_network(Path::new("")));
        assert_eq!(
            network_server(Path::new(r"\\?\UNC\NAS\kits")).as_deref(),
            Some("nas")
        );
        assert_eq!(
            network_server(Path::new("//NAS/kits")).as_deref(),
            Some("nas")
        );
        assert_eq!(network_server(Path::new(r"\\?\C:\Kits")), None);
        assert_eq!(network_server(Path::new(r"\\\x")), None);
        assert_eq!(network_server(Path::new(r"\\.\pipe\x")), None);
    }

    #[test]
    fn inside_paths_ignore_doubled_separators_and_inner_dots() {
        assert!(is_inside(Path::new(r"samples\\kits/./Piano\")));
        assert!(!is_inside(Path::new("./samples")));
        assert!(!is_inside(Path::new("/samples")));
        assert!(!is_inside(Path::new("samples/../x")));
    }

    #[test]
    fn a_backslash_path_is_split_when_the_os_does_not_do_it() {
        let unix = |text: &str| from_stored_on(Path::new(text), false);
        let kick: PathBuf = ["samples", "kick.wav"].iter().collect();
        assert_eq!(unix(r"samples\kick.wav"), kick);
        assert_eq!(unix(r"samples\\kick.wav"), kick);
        assert_eq!(unix(r".\samples\kick.wav"), kick);
        assert_eq!(unix("samples/kick.wav"), kick);
        assert_eq!(
            unix(r"..\Songs\1 Artist - Song"),
            ["..", "Songs", "1 Artist - Song"]
                .iter()
                .collect::<PathBuf>()
        );
        // Rooted and prefixed paths, and paths with nothing to split, stay as they are.
        for text in [
            r"C:\Kits\kick.wav",
            r"\\nas\kits\kick.wav",
            r"\\?\C:\Kits",
            r"\Windows\x",
            "/home/me/kick.wav",
            "kick.wav",
        ] {
            assert_eq!(unix(text), Path::new(text), "{text}");
        }
        // On Windows nothing changes at all.
        assert_eq!(
            from_stored_on(Path::new(r"samples\kick.wav"), true),
            Path::new(r"samples\kick.wav")
        );
        assert_eq!(
            join_stored(Path::new("project"), Path::new(r"samples\kick.wav")),
            Path::new("project").join(from_stored(Path::new(r"samples\kick.wav")))
        );
        assert_eq!(
            stored_parts(Path::new(r"samples\kits/Piano\.\C4.wav")),
            ["samples", "kits", "Piano", "C4.wav"]
        );
    }

    #[test]
    fn only_a_relative_stored_path_is_joined_to_the_folder() {
        let folder = Path::new("/home/me/proj");
        let unix = |stored: &str| join_stored_on(folder, Path::new(stored), false);
        let joined = |names: &[&str]| names.iter().fold(folder.to_path_buf(), |p, n| p.join(n));
        assert_eq!(unix(r"samples\kick.wav"), joined(&["samples", "kick.wav"]));
        assert_eq!(unix("samples/kick.wav"), joined(&["samples", "kick.wav"]));
        assert_eq!(unix("kick.wav"), joined(&["kick.wav"]));
        assert_eq!(unix(r"..\Songs\x"), joined(&["..", "Songs", "x"]));
        // Not relative to this OS, or to the folder: returned as they are.
        for stored in [
            r"C:\Kits\kick.wav",
            "C:/Kits/kick.wav",
            r"C:kick.wav",
            r"\?\C:\Kits",
            r"\Windows\x",
            r"\\nas\kits\kick.wav",
            "//nas/kits/kick.wav",
            "/home/me/kick.wav",
        ] {
            assert_eq!(unix(stored), Path::new(stored), "{stored}");
        }
        // Windows joins as `std` does.
        let windows = |stored: &str| join_stored_on(folder, Path::new(stored), true);
        assert_eq!(
            windows(r"samples\kick.wav"),
            folder.join(r"samples\kick.wav")
        );
        assert_eq!(
            windows(r"\\nas\kits\kick.wav"),
            Path::new(r"\\nas\kits\kick.wav")
        );
        assert_eq!(
            windows(r"C:\Kits\kick.wav"),
            folder.join(r"C:\Kits\kick.wav")
        );
    }

    #[test]
    fn the_verbatim_prefix_goes_with_any_case_of_unc() {
        for (text, plain) in [
            (r"\\?\C:\x", r"C:\x"),
            (r"\\?\UNC\srv\share", r"\\srv\share"),
            (r"\\?\unc\srv\share", r"\\srv\share"),
            (r"\\?\Unc\srv\share", r"\\srv\share"),
            (r"\\srv\share", r"\\srv\share"),
            (r"C:\x", r"C:\x"),
            ("/home/me", "/home/me"),
            ("", ""),
            ("é", "é"),
        ] {
            assert_eq!(strip_verbatim(text), plain, "{text}");
        }
    }

    #[test]
    fn host_keys_fold_case_only_on_windows() {
        let key = |text: &str, windows| host_key_on(Path::new(text), windows);
        assert_eq!(key(r"\\?\C:\Songs/My Map", true), r"c:\songs\my map");
        assert_eq!(key(r"\\?\UNC\NAS\Songs", true), r"\\nas\songs");
        assert_eq!(key(r"\\?\unc\NAS\Songs", true), r"\\nas\songs");
        assert_eq!(key(r"\\?\Unc\NAS\Songs", true), r"\\nas\songs");
        assert_eq!(key("/Home/Me/Songs/My Map", false), "/Home/Me/Songs/My Map");
        assert_ne!(key("/songs/A", false), key("/songs/a", false));
        assert_eq!(key("C:/Songs/A", true), key(r"c:\songs\a", true));
    }

    #[test]
    fn under_compares_whole_names() {
        let under = |child: &str, parent: &str, windows| {
            is_under_on(Path::new(child), Path::new(parent), windows)
        };
        // Windows: case, slash style and the verbatim prefix do not matter.
        assert!(under(r"C:\Songs\Map", r"c:/songs", true));
        assert!(under(r"\\?\C:\Songs\Map\", r"C:\Songs", true));
        assert!(under(r"C:\Songs", r"C:\Songs", true));
        assert!(under(r"\\?\UNC\NAS\kits\Piano", r"\\nas\kits", true));
        assert!(!under(r"C:\Songs2\Map", r"C:\Songs", true));
        assert!(!under(r"C:\Songs", r"C:\Songs\Map", true));
        assert!(!under(r"\\nas\kits", r"\nas\kits", true));
        // Elsewhere: names are exact and `/` is the only separator.
        assert!(under("/home/me/Songs/Map", "/home/me/Songs", false));
        assert!(under("/home/me/Songs", "/home/me/Songs/", false));
        assert!(under("/home/me/Songs/./Map", "/home/me/./Songs", false));
        assert!(!under("/home/me/songs/Map", "/home/me/Songs", false));
        assert!(!under("/home/me/Songs2/Map", "/home/me/Songs", false));
        assert!(!under("/home/me", "/home/me/Songs", false));
        assert!(!under("home/me/Songs", "/home/me/Songs", false));
        assert!(is_under(Path::new("Songs/Map"), Path::new("Songs")));
    }

    #[test]
    fn under_reads_roots_empty_paths_and_dots_as_a_table() {
        // (child, parent, is under), for each rule set.
        let unix = [
            ("/home/me/Songs", "/", true),
            ("/foo", "/", true),
            ("//foo", "/", true),
            ("/", "/", true),
            ("/home/me/Songs", "", false),
            ("", "", false),
            ("/etc/passwd", ".", false),
            ("a/b", ".", false),
            ("a/b", "./", false),
            ("a/b", "a", true),
            ("a/b", "./a", true),
            ("a", "/", false),
            ("/", "/a", false),
            ("/", "a", false),
            ("a", "a", true),
            ("/a/b", "/a/", true),
            ("/a/B", "/a/b", false),
        ];
        for (child, parent, under) in unix {
            let got = is_under_on(Path::new(child), Path::new(parent), false);
            assert_eq!(got, under, "unix: {child:?} under {parent:?}");
        }
        let windows = [
            (r"C:\Windows", ".", false),
            (r"C:\Windows", "", false),
            (r"\Songs", r"\", true),
            ("/Songs", r"\", true),
            (r"\", r"\", true),
            (r"\Songs", r"C:\", false),
            (r"C:\Songs", r"\", false),
            (r"C:\a", r"C:\", true),
            (r"c:\a", r"C:/", true),
            (r"C:\a", r"D:\", false),
            (r"C:a", "C:", true),
            (r"C:\a", "C:", false),
            (r"C:a", r"C:\", false),
            (r"\\nas\kits\x", r"\\nas\kits", true),
            (r"\\NAS\kits\x", "//nas/KITS/", true),
            (r"\\?\UNC\nas\kits\x", r"\\nas\kits", true),
            (r"\\nas\other\x", r"\\nas\kits", false),
            (r"\\nas\kits", r"\\nas\kits\x", false),
            (r"\\nas\kits", r"\nas\kits", false),
            (r"\\.\pipe\foo", r"\\pipe\foo", false),
            (r"\\pipe\foo", r"\\.\pipe\foo", false),
            (r"\\.\pipe\foo", r"\\.\pipe", true),
            (r"\\.\pipe\foo", r"\\.\pipe\foo", true),
            (r"\\.\pipe\foo", r"\\.\other", false),
            (r"\\.\pipe\foo\.\bar", r"\\.\pipe\foo", true),
            (r"//./pipe/foo", r"\\pipe\foo", false),
            (r"\\?\C:\Songs\Map", r"C:\songs", true),
            (r"Songs\Map", "songs", true),
            (r"Songs\Map", ".", false),
        ];
        for (child, parent, under) in windows {
            let got = is_under_on(Path::new(child), Path::new(parent), true);
            assert_eq!(got, under, "windows: {child:?} under {parent:?}");
        }
    }

    #[test]
    fn names_match_like_osu_ignoring_case_and_unicode_form() {
        // 'が' as one character, and as 'か' plus a combining voiced mark.
        let composed = "\u{304C}.osu";
        let decomposed = "\u{304B}\u{3099}.osu";
        assert_ne!(composed, decomposed);
        assert_eq!(name_key(composed), name_key(decomposed));
        assert_eq!(name_key("Kick.WAV"), name_key("kick.wav"));
        assert_eq!(name_key("É.wav"), name_key("e\u{301}.WAV"));
        assert_ne!(name_key("a.wav"), name_key("b.wav"));

        let files = ["Kick.wav", "kick.wav", "KICK.WAV", "snare.wav", decomposed];
        // An exact match wins over a case match, whatever order the files come in.
        assert_eq!(pick_name(files, "kick.wav"), Some("kick.wav"));
        assert_eq!(
            pick_name(files.into_iter().rev(), "Kick.wav"),
            Some("Kick.wav")
        );
        // Without one, the first in sorted order does.
        assert_eq!(pick_name(files, "kIcK.wav"), Some("KICK.WAV"));
        assert_eq!(
            pick_name(files.into_iter().rev(), "kIcK.wav"),
            Some("KICK.WAV")
        );
        // A decomposed name is found by its composed spelling, and the other way round.
        assert_eq!(pick_name(files, composed), Some(decomposed));
        assert_eq!(
            pick_name([composed, decomposed], decomposed),
            Some(decomposed)
        );
        assert_eq!(pick_name([composed], decomposed), Some(composed));
        assert_eq!(pick_name(files, "missing.wav"), None);
    }

    /// What `same_file` answers for two names of one key: a disk that keeps them apart,
    /// and one that ignores case and Unicode form.
    const SEPARATE: fn(&str, &str) -> bool = |_, _| false;
    const ONE_FILE: fn(&str, &str) -> bool = |_, _| true;

    #[test]
    fn ownership_needs_the_exact_name_or_the_same_file_on_disk() {
        // D-166: a file that differs only in case is the user's unless the disk says it
        // is the same file.
        for (recorded, on_disk, ignores_case, owned) in [
            ("soft-hitclap.wav", "soft-hitclap.wav", false, true),
            ("soft-hitclap.wav", "SOFT-HITCLAP.WAV", false, false),
            ("soft-hitclap.wav", "soft-hitclap.wav", true, true),
            ("soft-hitclap.wav", "SOFT-HITCLAP.WAV", true, true),
            ("\u{304C}.wav", "\u{304B}\u{3099}.wav", true, true),
            ("\u{304C}.wav", "\u{304B}\u{3099}.wav", false, false),
            ("a.wav", "b.wav", true, false),
            ("a.wav", "b.wav", false, false),
        ] {
            let same = if ignores_case { ONE_FILE } else { SEPARATE };
            assert_eq!(
                owns(recorded, on_disk, same),
                owned,
                "{recorded} vs {on_disk}, ignores case: {ignores_case}"
            );
        }
        // The disk is asked only about names of one key, never about other files.
        let asked = std::cell::Cell::new(0);
        let counting = |_: &str, _: &str| {
            asked.set(asked.get() + 1);
            true
        };
        assert!(!owns("a.wav", "b.wav", counting));
        assert!(owns("a.wav", "a.wav", counting));
        assert_eq!(asked.get(), 0);
    }

    #[test]
    fn a_recorded_name_claims_one_file_and_a_variant_only_when_it_is_the_same_file() {
        let claim = |recorded: &[&str], on_disk: &[&str], same: fn(&str, &str) -> bool| {
            claim_owned(recorded.iter().copied(), on_disk.iter().copied(), same)
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let (lower, upper) = ("soft-hitclap.wav", "SOFT-HITCLAP.WAV");
        for same in [SEPARATE, ONE_FILE] {
            // The exact file is claimed, and the variant beside it is not, on either disk.
            assert_eq!(claim(&[lower], &[upper, lower], same), [lower]);
            assert_eq!(claim(&[upper], &[upper, lower], same), [upper]);
            assert_eq!(
                claim(&[lower, upper], &[upper, lower], same),
                [upper, lower]
            );
            assert!(claim(&[lower], &["other.wav"], same).is_empty());
            assert!(claim(&[], &[lower], same).is_empty());
        }
        // Ours is gone and a variant is there. On a case-sensitive disk it is another
        // file, the user's, so it is not claimed (and is never deleted or overwritten).
        // Where the disk ignores case it is the one file of that name, so it is ours, and
        // a lower-cased manifest works.
        assert!(claim(&[lower], &[upper], SEPARATE).is_empty());
        assert_eq!(claim(&[lower], &[upper], ONE_FILE), [upper]);
        // Each recorded name still claims one file, the first when none is exact.
        assert_eq!(
            claim(&[lower], &["Soft-HitClap.wav", upper], ONE_FILE),
            [upper]
        );
        // Only the variant the disk names as the same file is claimed.
        let only_upper = |_: &str, file: &str| file == upper;
        assert_eq!(
            claim_owned([lower], ["Soft-HitClap.wav", upper], only_upper)
                .into_iter()
                .collect::<Vec<_>>(),
            [upper]
        );
    }

    #[test]
    fn same_file_name_prefers_the_exact_name_then_asks_the_disk() {
        let (lower, upper) = ("soft-hitclap.wav", "SOFT-HITCLAP.WAV");
        assert_eq!(same_file_name([upper, lower], lower, SEPARATE), Some(lower));
        assert_eq!(same_file_name([upper, lower], lower, ONE_FILE), Some(lower));
        assert_eq!(same_file_name([upper], lower, SEPARATE), None);
        assert_eq!(same_file_name([upper], lower, ONE_FILE), Some(upper));
        assert_eq!(same_file_name(["other.wav"], lower, ONE_FILE), None);
    }

    #[test]
    fn a_name_index_answers_like_pick_name() {
        let composed = "\u{304C}.osu";
        let decomposed = "\u{304B}\u{3099}.osu";
        let names = ["Kick.wav", "kick.wav", "KICK.WAV", "snare.wav", decomposed];
        let index = NameIndex::new(names.iter().enumerate().map(|(i, n)| (n.to_string(), i)));
        for wanted in [
            "kick.wav",
            "Kick.wav",
            "kIcK.wav",
            "SNARE.WAV",
            composed,
            decomposed,
            "missing.wav",
        ] {
            assert_eq!(
                index.find(wanted).map(|(name, _)| name),
                pick_name(names, wanted),
                "{wanted}"
            );
        }
        // Both spellings that differ only in case stay, with their own values.
        assert_eq!(index.find("kick.wav"), Some(("kick.wav", &1)));
        assert_eq!(index.find("Kick.wav"), Some(("Kick.wav", &0)));
        assert_eq!(index.names().count(), 5);
        assert!(NameIndex::<u8>::default().find("a").is_none());
    }

    #[test]
    fn sha256_digests_are_64_lowercase_hex_digits() {
        assert!(is_sha256(&"0a".repeat(32)));
        assert!(!is_sha256(&"0A".repeat(32)));
        assert!(!is_sha256(&"0a".repeat(31)));
        assert!(!is_sha256(
            r"..\..\..\..\..\..\..\..\..\..\..\..\..\..\..\..\..\..\..\..\..\.."
        ));
    }
}
