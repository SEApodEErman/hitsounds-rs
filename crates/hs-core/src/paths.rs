//! Checks for paths and names that come from a project file (D-126, D-127). A project
//! can be hand-edited or come from someone else, so a name it gives must not lead a
//! write out of the project folder, and a path it gives must not reach the network
//! unless the user trusts that place.

use std::collections::BTreeSet;
use std::path::{Component, Path, Prefix};

/// Whether `name` is one plain file or folder name, as Windows allows it: not empty, not
/// `.` or `..`, no separators, drive colons or other reserved characters, not a Windows
/// reserved device name (`CON`, `NUL`, `COM1`, ...), and not ending in a dot or space,
/// which Windows strips. Joined to a folder, it stays in that folder.
pub fn is_plain_name(name: &str) -> bool {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
    {
        return false;
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    !is_windows_device_name(stem)
}

fn is_windows_device_name(stem: &str) -> bool {
    let bytes = stem.as_bytes();
    match bytes.len() {
        3 => stem.eq_ignore_ascii_case("con")
            || stem.eq_ignore_ascii_case("prn")
            || stem.eq_ignore_ascii_case("aux")
            || stem.eq_ignore_ascii_case("nul"),
        4 => {
            let prefix = &stem[..3];
            let digit = bytes[3];
            (prefix.eq_ignore_ascii_case("com") || prefix.eq_ignore_ascii_case("lpt"))
                && matches!(digit, b'1'..=b'9')
        }
        _ => false,
    }
}

/// Whether `path` is relative and made of plain names only, so joining it to a folder
/// stays inside that folder.
pub fn is_inside(path: &Path) -> bool {
    path.components().next().is_some()
        && path.components().all(|c| match c {
            Component::Normal(part) => part.to_str().is_some_and(is_plain_name),
            _ => false,
        })
}

/// Whether opening `path` could reach another computer or a device rather than a drive:
/// a UNC path (`\\server\share`), its verbatim form (`\\?\UNC\server\share`), a device
/// path (`\\.\pipe\…`) or any other verbatim path (`\\?\GLOBALROOT\…`). Only drive
/// paths (`C:\…`, `\\?\C:\…`) and relative paths are local. Windows signs in to a
/// server with the user's credentials as soon as one of its paths is opened (D-127).
pub fn is_network(path: &Path) -> bool {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => {
            !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        }
        // A path like `//server/share` read on another platform, or a root-only path
        // that Windows could still treat as UNC.
        _ => {
            let text = path.to_string_lossy();
            text.starts_with(r"\\") || text.starts_with("//")
        }
    }
}

/// The server a UNC path names, lower-cased: `nas` for `\\NAS\share\kit`.
pub fn network_server(path: &Path) -> Option<String> {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::UNC(server, _) | Prefix::VerbatimUNC(server, _) => {
                let server = server.to_str()?.to_lowercase();
                (!server.is_empty()).then_some(server)
            }
            _ => None,
        },
        _ => None,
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
    fn sha256_digests_are_64_lowercase_hex_digits() {
        assert!(is_sha256(&"0a".repeat(32)));
        assert!(!is_sha256(&"0A".repeat(32)));
        assert!(!is_sha256(&"0a".repeat(31)));
        assert!(!is_sha256(
            r"..\..\..\..\..\..\..\..\..\..\..\..\..\..\..\..\..\..\..\..\..\.."
        ));
    }
}
