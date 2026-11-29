//! Checks for paths and names that come from a project file (D-126, D-127). A project
//! can be hand-edited or come from someone else, so a name it gives must not lead a
//! write out of the project folder, and a path it gives must not reach the network
//! unless the user trusts that place.

use std::path::{Component, Path, Prefix};

/// Whether `name` is one plain file or folder name, as Windows allows it: not empty, not
/// `.` or `..`, no separators, drive colons or other reserved characters, and not ending
/// in a dot or space, which Windows strips. Joined to a folder, it stays in that folder.
pub fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.ends_with(['.', ' '])
        && !name
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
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

/// Whether opening `path` would reach another computer or a device: a UNC path
/// (`\\server\share`), its verbatim form (`\\?\UNC\server\share`) or a device path
/// (`\\.\pipe\…`). Windows signs in to a server with the user's credentials as soon as
/// one of its paths is opened (D-127).
pub fn is_network(path: &Path) -> bool {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => matches!(
            prefix.kind(),
            Prefix::UNC(..) | Prefix::VerbatimUNC(..) | Prefix::DeviceNS(_)
        ),
        // A path like `//server/share` read on another platform, or a root-only path
        // that Windows could still treat as UNC.
        _ => {
            let text = path.to_string_lossy();
            text.starts_with(r"\\") || text.starts_with("//")
        }
    }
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
