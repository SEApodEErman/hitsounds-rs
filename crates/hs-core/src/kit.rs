//! Keysound kits (D-99): note names in file names, the middle-C convention, kit
//! detection and length variants. Pure: it works on names and durations the session
//! read from disk.

use crate::instrument::{KitVariant, MiddleC};
use std::collections::{BTreeMap, BTreeSet};

/// The key a file name gives, before a middle-C convention applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyName {
    /// A stem that is a number 0–127 is a MIDI key (`60.wav`).
    Midi(u8),
    /// A note name: `12 × octave + semitone`, accidental included, so `B#3` and `C4`
    /// are the same pitch.
    Note(i32),
}

const LETTERS: [(char, i32); 7] = [
    ('C', 0),
    ('D', 2),
    ('E', 4),
    ('F', 5),
    ('G', 7),
    ('A', 9),
    ('B', 11),
];

fn is_separator(c: char) -> bool {
    matches!(c, ' ' | '_' | '-')
}

/// Reads a note at the start of `s`: a letter A–G in either case, an optional `#`, `s`
/// (sharp) or `b` (flat), then an octave number that may be negative. Returns the
/// pitch and the length read.
fn note_at(s: &str) -> Option<(i32, usize)> {
    let mut chars = s.char_indices().peekable();
    let (_, letter) = chars.next()?;
    let (_, semitone) = LETTERS
        .iter()
        .find(|(l, _)| l.eq_ignore_ascii_case(&letter))?;
    let mut pitch = *semitone;
    if let Some(&(_, c)) = chars.peek() {
        match c {
            '#' | 's' | 'S' => {
                pitch += 1;
                chars.next();
            }
            'b' | 'B' => {
                pitch -= 1;
                chars.next();
            }
            _ => {}
        }
    }
    let start = chars.peek().map_or(s.len(), |&(i, _)| i);
    let rest = &s[start..];
    let negative = rest.starts_with('-');
    let digits = &rest[usize::from(negative)..];
    let count = digits.chars().take_while(char::is_ascii_digit).count();
    if count == 0 || count > 2 {
        return None;
    }
    let octave: i32 = digits[..count].parse().ok()?;
    let octave = if negative { -octave } else { octave };
    Some((pitch + 12 * octave, start + usize::from(negative) + count))
}

/// The key a file stem names (D-99): the whole stem (`C#4`, `60`), or a note set off
/// from other words by a space, `_` or `-` (`Piano_C#4`, `Grand Piano Db-1 soft`).
/// With several, the last wins, since kits usually end the name with the note.
pub fn parse_key_name(stem: &str) -> Option<KeyName> {
    let stem = stem.trim();
    if !stem.is_empty() && stem.chars().all(|c| c.is_ascii_digit()) {
        return stem
            .parse::<u8>()
            .ok()
            .filter(|&k| k <= 127)
            .map(KeyName::Midi);
    }
    let mut found = None;
    for (i, _) in stem.char_indices() {
        if i > 0 && !stem[..i].ends_with(is_separator) {
            continue;
        }
        if let Some((pitch, len)) = note_at(&stem[i..]) {
            let after = &stem[i + len..];
            if after.is_empty() || after.starts_with(is_separator) {
                found = Some(KeyName::Note(pitch));
            }
        }
    }
    found
}

impl KeyName {
    /// The MIDI key under `middle_c`. A note name needs a convention; out-of-range
    /// keys give `None`.
    pub fn key(self, middle_c: Option<MiddleC>) -> Option<u8> {
        match self {
            Self::Midi(k) => Some(k),
            Self::Note(pitch) => {
                let key = pitch - 12 * middle_c?.octave() + 60;
                u8::try_from(key).ok().filter(|&k| k <= 127)
            }
        }
    }
}

const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// A key's name in a kit's convention (`C#5` under C5), scientific pitch when the kit
/// has none.
pub fn note_name(key: u8, middle_c: Option<MiddleC>) -> String {
    let octave = middle_c.unwrap_or(MiddleC::C4).octave();
    let k = i32::from(key);
    format!(
        "{}{}",
        NAMES[(k % 12) as usize],
        k.div_euclid(12) - 5 + octave
    )
}

/// A folder is a kit when at least 8 of its audio files, and at least 80 % of them,
/// are named by note (D-99). Files named only by numbers that start below 12 are
/// numbered samples (`1.wav`, `2.wav`), not MIDI keys, so they don't make a kit
/// (D-106): a keyboard's lowest keys are well above that.
pub fn is_kit<'a>(stems: impl IntoIterator<Item = &'a str>) -> bool {
    let (mut total, mut names) = (0usize, Vec::new());
    for stem in stems {
        total += 1;
        names.extend(parse_key_name(stem));
    }
    let numbered_from_one = midi_numbered(&names)
        && names
            .iter()
            .any(|n| matches!(n, KeyName::Midi(k) if *k < 12));
    names.len() >= 8 && names.len() * 5 >= total * 4 && !numbered_from_one
}

/// Guesses middle C from a full 88-key set (D-99): one spanning A*n* to C*n*+8 has
/// middle C at C*n*+4, so A0–C8 means C4 and A1–C9 means C5. A few missing keys are
/// fine, but without both ends, or for MIDI-number names, there's no guess.
pub fn guess_middle_c(names: &[KeyName]) -> Option<MiddleC> {
    let pitches: BTreeSet<i32> = names
        .iter()
        .filter_map(|n| match n {
            KeyName::Note(p) => Some(*p),
            KeyName::Midi(_) => None,
        })
        .collect();
    let (&low, &high) = (pitches.first()?, pitches.last()?);
    if high - low != 87 || low.rem_euclid(12) != 9 || pitches.len() < 80 {
        return None;
    }
    let middle = low.div_euclid(12) + 4;
    MiddleC::ALL.into_iter().find(|m| m.octave() == middle)
}

/// The convention for a kit [`guess_middle_c`] can't place (D-112): the one whose
/// range of keys centres nearest MIDI 60, so the kit opens around middle C instead of
/// off to one side. A tie goes to C4, then C5. `None` with no note names.
pub fn centre_middle_c(names: &[KeyName]) -> Option<MiddleC> {
    let pitches: BTreeSet<i32> = names
        .iter()
        .filter_map(|n| match n {
            KeyName::Note(p) => Some(*p),
            KeyName::Midi(_) => None,
        })
        .collect();
    let (&low, &high) = (pitches.first()?, pitches.last()?);
    [MiddleC::C4, MiddleC::C5, MiddleC::C3]
        .into_iter()
        // Twice the distance from 60 to the middle key, `(low + high) / 2 − 12 × octave
        // + 60`, kept in whole numbers. `min_by_key` keeps the first of a tie.
        .min_by_key(|m| (low + high - 24 * m.octave()).abs())
}

/// Whether every name is a MIDI number, so the kit needs no middle-C convention.
pub fn midi_numbered(names: &[KeyName]) -> bool {
    !names.is_empty() && names.iter().all(|n| matches!(n, KeyName::Midi(_)))
}

/// A key two files claimed: the first in natural sort order won (D-99).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Duplicate {
    pub key: u8,
    pub kept: String,
    pub skipped: String,
}

/// One variant from its files, given in natural sort order as `(file name,
/// duration ms)`. Files that name no key under `middle_c` are left out. Its length is
/// the median duration of the files it keeps.
pub fn build_variant(
    name: &str,
    files: &[(String, u32)],
    middle_c: Option<MiddleC>,
) -> (KitVariant, Vec<Duplicate>) {
    let mut keys: BTreeMap<u8, String> = BTreeMap::new();
    let mut durations = Vec::new();
    let mut duplicates = Vec::new();
    for (file, duration) in files {
        let stem = file.rsplit_once('.').map_or(file.as_str(), |(s, _)| s);
        let Some(key) = parse_key_name(stem).and_then(|n| n.key(middle_c)) else {
            continue;
        };
        match keys.get(&key) {
            Some(kept) => duplicates.push(Duplicate {
                key,
                kept: kept.clone(),
                skipped: file.clone(),
            }),
            None => {
                keys.insert(key, file.clone());
                durations.push(*duration);
            }
        }
    }
    (
        KitVariant {
            name: name.to_owned(),
            length_ms: median(&mut durations),
            keys,
        },
        duplicates,
    )
}

fn median(values: &mut [u32]) -> u32 {
    values.sort_unstable();
    match values.len() {
        0 => 0,
        n if n % 2 == 1 => values[n / 2],
        n => ((u64::from(values[n / 2 - 1]) + u64::from(values[n / 2])) / 2) as u32,
    }
}

/// Whether subfolder kits are length variants of one kit (D-99): each shares at least
/// 80 % of its keys with the largest. A single kit subfolder counts, so a kit whose
/// files sit in one variant folder (`Grand/Half/`) is still one kit (D-106).
pub fn are_variants(keys: &[BTreeSet<KeyName>]) -> bool {
    let Some(largest) = keys.iter().max_by_key(|k| k.len()) else {
        return false;
    };
    keys.iter().all(|k| {
        !k.is_empty() && k.intersection(largest).count() * 5 >= largest.len().max(k.len()) * 4
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(stem: &str, middle_c: MiddleC) -> Option<u8> {
        parse_key_name(stem)?.key(Some(middle_c))
    }

    #[test]
    fn note_names_with_sharps_flats_s_and_negative_octaves() {
        assert_eq!(key("C4", MiddleC::C4), Some(60));
        assert_eq!(key("c4", MiddleC::C4), Some(60));
        assert_eq!(key("C#4", MiddleC::C4), Some(61));
        assert_eq!(key("Cs4", MiddleC::C4), Some(61));
        assert_eq!(key("Db4", MiddleC::C4), Some(61));
        assert_eq!(key("db4", MiddleC::C4), Some(61));
        assert_eq!(key("B#3", MiddleC::C4), Some(60));
        assert_eq!(key("Cb4", MiddleC::C4), Some(59));
        assert_eq!(
            key("A-1", MiddleC::C3),
            Some(21),
            "A−1 is the lowest piano key under C3"
        );
        assert_eq!(key("C-1", MiddleC::C4), Some(0));
        assert_eq!(key("G9", MiddleC::C4), Some(127));
        assert_eq!(key("G#9", MiddleC::C4), None, "past MIDI 127");
        assert_eq!(key("C5", MiddleC::C5), Some(60));
        assert_eq!(key("A1", MiddleC::C5), Some(21));
    }

    #[test]
    fn note_names_inside_longer_file_names() {
        assert_eq!(key("Piano_C#4", MiddleC::C4), Some(61));
        assert_eq!(key("Grand Piano Db4 soft", MiddleC::C4), Some(61));
        assert_eq!(key("Piano-C-1", MiddleC::C4), Some(0));
        assert_eq!(key("Rhodes_E3_long", MiddleC::C4), Some(52));
        assert_eq!(key("Bass-C3", MiddleC::C4), Some(48), "Bass isn't a note");
        assert_eq!(key("A_C4", MiddleC::C4), Some(60));
        // The last note wins.
        assert_eq!(key("C2 to C4", MiddleC::C4), Some(60));
        for none in [
            "Piano", "Cymbal", "kick 2", "C", "Piano_C", "PianoC4", "C4x", "C123", "",
        ] {
            assert_eq!(parse_key_name(none), None, "{none}");
        }
    }

    #[test]
    fn midi_numbers_need_no_convention() {
        assert_eq!(parse_key_name("60"), Some(KeyName::Midi(60)));
        assert_eq!(parse_key_name("060"), Some(KeyName::Midi(60)));
        assert_eq!(parse_key_name("128"), None);
        assert_eq!(KeyName::Midi(60).key(None), Some(60));
        assert_eq!(
            KeyName::Note(48).key(None),
            None,
            "a note name needs a convention"
        );
        assert!(midi_numbered(&[KeyName::Midi(1), KeyName::Midi(2)]));
        assert!(!midi_numbered(&[KeyName::Midi(1), KeyName::Note(2)]));
    }

    #[test]
    fn names_shown_in_the_kits_convention() {
        assert_eq!(note_name(60, Some(MiddleC::C5)), "C5");
        assert_eq!(note_name(61, Some(MiddleC::C3)), "C#3");
        assert_eq!(note_name(21, None), "A0");
        assert_eq!(note_name(0, Some(MiddleC::C4)), "C-1");
    }

    fn piano(low_octave: i32) -> Vec<KeyName> {
        // 88 keys from A(low) to C(low + 8).
        let low = 12 * low_octave + 9;
        (low..=low + 87).map(KeyName::Note).collect()
    }

    #[test]
    fn middle_c_from_a_full_piano() {
        assert_eq!(guess_middle_c(&piano(0)), Some(MiddleC::C4));
        assert_eq!(guess_middle_c(&piano(1)), Some(MiddleC::C5));
        assert_eq!(guess_middle_c(&piano(-1)), Some(MiddleC::C3));
        // A few keys missing in the middle still give it away.
        let mut gappy = piano(1);
        gappy.retain(|k| !matches!(k, KeyName::Note(p) if (50..54).contains(p)));
        assert_eq!(guess_middle_c(&gappy), Some(MiddleC::C5));
        // Partial sets don't.
        assert_eq!(guess_middle_c(&piano(1)[10..]), None);
        assert_eq!(guess_middle_c(&piano(1)[..80]), None);
        assert_eq!(
            guess_middle_c(&(48..60).map(KeyName::Note).collect::<Vec<_>>()),
            None
        );
        assert_eq!(
            guess_middle_c(&piano(3)),
            None,
            "no convention puts middle C at C7"
        );
        assert_eq!(guess_middle_c(&[]), None);
    }

    #[test]
    fn a_partial_kit_centres_on_middle_c() {
        let notes = |from: i32, to: i32| (from..=to).map(KeyName::Note).collect::<Vec<_>>();
        // Files C5–B6: under C5 they're MIDI 60–83, under C4 72–95.
        assert_eq!(centre_middle_c(&notes(60, 83)), Some(MiddleC::C5));
        // C3–C6 sits as far either side of 60 under C4 and C5: C4 wins the tie.
        assert_eq!(centre_middle_c(&notes(36, 72)), Some(MiddleC::C4));
        // C2–B3 is low under C4 (36–59) but around 60 under C3.
        assert_eq!(centre_middle_c(&notes(24, 47)), Some(MiddleC::C3));
        assert_eq!(centre_middle_c(&[KeyName::Midi(60)]), None);
        assert_eq!(centre_middle_c(&[]), None);
    }

    #[test]
    fn a_kit_needs_eight_named_files_and_four_in_five() {
        let notes = ["C4", "D4", "E4", "F4", "G4", "A4", "B4", "C5"];
        assert!(is_kit(notes));
        assert!(!is_kit(notes[..7].iter().copied()));
        let with_extras: Vec<&str> = notes.iter().copied().chain(["readme", "loop"]).collect();
        assert!(is_kit(with_extras.iter().copied()), "8 of 10");
        let too_many: Vec<&str> = with_extras.iter().copied().chain(["intro"]).collect();
        assert!(!is_kit(too_many.iter().copied()), "8 of 11");
        // Numbered samples aren't MIDI keys; a MIDI-numbered keyboard is a kit.
        let numbered: Vec<String> = (1..=60).map(|n| n.to_string()).collect();
        assert!(!is_kit(numbered.iter().map(String::as_str)));
        let keys: Vec<String> = (21..=108).map(|n| n.to_string()).collect();
        assert!(is_kit(keys.iter().map(String::as_str)));
    }

    #[test]
    fn the_first_file_in_natural_order_wins_a_key() {
        let files: Vec<(String, u32)> = [
            ("Piano_C5.wav", 900),
            ("C5 (2).wav", 100),
            ("Piano_D5.wav", 700),
            ("notes.wav", 5),
            ("Piano_E5.wav", 800),
        ]
        .iter()
        .map(|&(f, d)| (f.to_string(), d))
        .collect();
        let (variant, duplicates) = build_variant("soft", &files, Some(MiddleC::C5));
        assert_eq!(variant.keys.len(), 3);
        assert_eq!(variant.keys[&60], "Piano_C5.wav");
        assert_eq!(variant.length_ms, 800, "the median of the kept files");
        assert_eq!(
            duplicates,
            vec![Duplicate {
                key: 60,
                kept: "Piano_C5.wav".into(),
                skipped: "C5 (2).wav".into()
            }]
        );
    }

    #[test]
    fn subfolders_with_the_same_keys_are_variants() {
        let set = |range: std::ops::Range<i32>| range.map(KeyName::Note).collect::<BTreeSet<_>>();
        assert!(are_variants(&[set(0..88), set(0..88), set(0..80)]));
        assert!(
            !are_variants(&[set(0..88), set(0..60)]),
            "60 of 88 is under 80 %"
        );
        assert!(
            are_variants(&[set(0..88)]),
            "one variant folder is still one kit"
        );
        assert!(!are_variants(&[]));
        assert!(!are_variants(&[set(0..20), set(40..60)]));
    }
}
