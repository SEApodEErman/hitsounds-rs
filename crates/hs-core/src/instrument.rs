//! Instrument channels: notes and where their sound comes from (D-96, D-99, D-100).
//!
//! An instrument channel is one rack row however many keys it plays. Its notes carry a
//! MIDI key, a length and a volume; its `events` are the distinct note start times
//! (the *moments*), kept equal to the notes by every core edit, so projection and
//! everything else that reads `events` works unchanged (D-96).

use crate::Ms;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// One note of an instrument channel.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub time: Ms,
    /// MIDI note number 0–127, 60 = middle C.
    pub key: u8,
    /// At least 1 ms. Picks the kit variant or the render length; a sample always
    /// plays to its end in osu! (findings §13).
    pub length: Ms,
    /// Linear 0–1, the note's hit volume (D-98).
    pub volume: f32,
}

/// A note's identity within its channel: no two notes share a time and a key.
pub type NoteKey = (Ms, u8);

impl Note {
    pub fn id(&self) -> NoteKey {
        (self.time, self.key)
    }

    pub fn end(&self) -> Ms {
        self.time.saturating_add(self.length)
    }

    /// Clamps the fields into range: key 0–127, length ≥ 1 ms, volume 0–1.
    pub fn normalized(mut self) -> Self {
        self.key = self.key.min(127);
        self.length = self.length.max(1);
        self.volume = if self.volume.is_finite() {
            self.volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self
    }

    /// Merges a duplicate on the same key and time: the larger volume and the longer
    /// length win (D-102, D-103).
    pub fn merge(&mut self, other: &Note) {
        self.volume = self.volume.max(other.volume);
        self.length = self.length.max(other.length);
    }
}

/// Groups notes into moments the way export groups hits (D-97, D-103): moments within
/// `leniency` ms of each other merge, each taking the time of its first note in time
/// order. A note keeps its end time (its length shrinks or grows to match, at least
/// 1 ms), and notes landing on one key merge, keeping the larger volume and the longer
/// length. Returns the grouped notes, sorted, and how many moments they make.
pub fn group_notes(notes: &[Note], leniency: Ms) -> (Vec<Note>, usize) {
    let mut sorted = notes.to_vec();
    sorted.sort_by_key(Note::id);
    let moments = crate::projection::zip_moments(sorted.iter().map(|n| (0, n.time)), leniency);
    let mut moved = std::collections::HashMap::new();
    for (time, events) in &moments {
        for &(_, t) in events {
            moved.insert(t, *time);
        }
    }
    let mut out: std::collections::BTreeMap<NoteKey, Note> = std::collections::BTreeMap::new();
    for note in sorted {
        let time = moved.get(&note.time).copied().unwrap_or(note.time);
        let grouped = Note {
            time,
            length: note.end().saturating_sub(time).max(1),
            ..note
        };
        out.entry(grouped.id())
            .and_modify(|existing| existing.merge(&grouped))
            .or_insert(grouped);
    }
    (out.into_values().collect(), moments.len())
}

/// What a channel holds (D-96).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelKind {
    /// One sample on step-pad events (format 1 channels).
    #[default]
    Sample,
    /// Notes with keys, sounded by a kit or SoundFont preset.
    Instrument,
}

/// The kit convention for octave numbers: which name MIDI 60 has (findings §13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MiddleC {
    /// Yamaha, Cubase: A−1–C7 for 88 keys.
    C3,
    /// Scientific pitch: A0–C8.
    C4,
    /// FL Studio: A1–C9.
    C5,
}

impl MiddleC {
    pub const ALL: [Self; 3] = [Self::C3, Self::C4, Self::C5];

    /// The octave number MIDI 60 has under this convention.
    pub fn octave(self) -> i32 {
        match self {
            Self::C3 => 3,
            Self::C4 => 4,
            Self::C5 => 5,
        }
    }
}

/// How a kit with length variants picks one for a note (D-99).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VariantRule {
    /// The shortest variant at least as long as the note, or the longest.
    #[default]
    ByLength,
    /// Always the named variant.
    Fixed { variant: String },
}

/// One variant of a kit: a folder of per-note files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitVariant {
    /// Subfolder name in the kit, or empty for a kit without variants.
    #[serde(default)]
    pub name: String,
    /// Median duration of the variant's files.
    #[serde(default)]
    pub length_ms: u32,
    /// MIDI key → file name inside the variant's folder. Written as `[key, file]` pairs:
    /// JSON object keys are strings, which a tagged enum can't read back as numbers.
    #[serde(default, with = "key_pairs")]
    pub keys: std::collections::BTreeMap<u8, String>,
}

mod key_pairs {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    pub fn serialize<S: Serializer>(keys: &BTreeMap<u8, String>, s: S) -> Result<S::Ok, S::Error> {
        keys.iter().collect::<Vec<_>>().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<u8, String>, D::Error> {
        Ok(Vec::<(u8, String)>::deserialize(d)?.into_iter().collect())
    }
}

/// A keysound kit from the library (D-99). The library is never written to: the keys
/// a note needs are copied into the project ([`Kit::copy_path`]) and play from there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kit {
    /// The kit's folder in the user's library.
    pub library_path: PathBuf,
    /// Folder name of the copies under `samples/kits/`, unique within the project.
    pub name: String,
    /// `None` for kits named by MIDI number.
    #[serde(default)]
    pub middle_c: Option<MiddleC>,
    pub variants: Vec<KitVariant>,
    #[serde(default)]
    pub variant_rule: VariantRule,
    /// Cut each note's sample at the note's end, with a short fade, as a SoundFont
    /// note is released (D-107). On unless turned off.
    #[serde(default = "on")]
    pub cut_at_note_end: bool,
}

fn on() -> bool {
    true
}

/// The fade after a cut kit note's end (D-107), so the cut doesn't click.
pub const CUT_FADE_MS: Ms = 60;

impl Kit {
    /// The variant a note of `length` ms plays (D-99).
    pub fn variant_for(&self, length: Ms) -> Option<&KitVariant> {
        match &self.variant_rule {
            VariantRule::Fixed { variant } => self
                .variants
                .iter()
                .find(|v| &v.name == variant)
                .or(self.variants.first()),
            VariantRule::ByLength => {
                let length = u32::try_from(length.max(0)).unwrap_or(0);
                let mut sorted: Vec<&KitVariant> = self.variants.iter().collect();
                sorted.sort_by_key(|v| v.length_ms);
                sorted
                    .iter()
                    .find(|v| v.length_ms >= length)
                    .or(sorted.last())
                    .copied()
            }
        }
    }

    /// Where the project keeps its copy of a variant's file, relative to the project
    /// folder: `samples/kits/<kit>/<variant>/<file>`.
    pub fn copy_path(&self, variant: &KitVariant, file: &str) -> PathBuf {
        let mut path = Path::new("samples").join("kits").join(&self.name);
        if !variant.name.is_empty() {
            path.push(&variant.name);
        }
        path.join(file)
    }

    /// The length a note of `length` ms cuts its sample of `variant` to, or `None` when
    /// it plays the whole file (D-107): cutting is off, the note is longer than the last
    /// step, or the step isn't shorter than the variant's files.
    pub fn cut_for(&self, variant: &KitVariant, length: Ms) -> Option<Ms> {
        let last = LENGTH_BUCKETS_MS[LENGTH_BUCKETS_MS.len() - 1];
        let bucket = length_bucket(length);
        (self.cut_at_note_end && length <= last && i64::from(bucket) < i64::from(variant.length_ms))
            .then_some(bucket)
    }

    /// Where a cut copy of a variant's file is cached, relative to the project folder:
    /// `samples/rendered/kits/<kit>/<variant>/<stem>-<length>ms.wav`. Like a SoundFont
    /// render, the name is the cache key (D-106 (3)).
    pub fn cut_path(&self, variant: &KitVariant, file: &str, length: Ms) -> PathBuf {
        let mut path = Path::new("samples")
            .join("rendered")
            .join("kits")
            .join(&self.name);
        if !variant.name.is_empty() {
            path.push(&variant.name);
        }
        let stem = Path::new(file)
            .file_stem()
            .map_or_else(|| file.into(), |s| s.to_string_lossy());
        path.join(format!("{stem}-{length}ms.wav"))
    }

    /// Where the library holds a variant's file.
    pub fn library_file(&self, variant: &KitVariant, file: &str) -> PathBuf {
        let mut path = self.library_path.clone();
        if !variant.name.is_empty() {
            path.push(&variant.name);
        }
        path.join(file)
    }

    /// Whether any variant has a file for `key`.
    pub fn has_key(&self, key: u8) -> bool {
        self.variants.iter().any(|v| v.keys.contains_key(&key))
    }

    /// The kit read under another middle-C convention (D-99): every file moves by the
    /// octaves between the two, so `C5.wav` is MIDI 72 under C4 and 60 under C5. Files
    /// pushed past MIDI 0–127 drop out. Kits named by MIDI number are unchanged.
    pub fn with_middle_c(&self, middle_c: MiddleC) -> Self {
        let Some(old) = self.middle_c else {
            return self.clone();
        };
        let shift = 12 * (old.octave() - middle_c.octave());
        let variants = self
            .variants
            .iter()
            .map(|v| KitVariant {
                keys: v
                    .keys
                    .iter()
                    .filter_map(|(&k, f)| {
                        Some((
                            u8::try_from(i32::from(k) + shift)
                                .ok()
                                .filter(|k| *k <= 127)?,
                            f.clone(),
                        ))
                    })
                    .collect(),
                ..v.clone()
            })
            .collect();
        Self {
            middle_c: Some(middle_c),
            variants,
            ..self.clone()
        }
    }
}

/// A SoundFont preset (D-100). Notes are rendered once per key and length bucket into
/// `samples/rendered/` and cached by [`SoundFontPreset::render_path`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundFontPreset {
    pub path: PathBuf,
    /// SHA-256 of the SoundFont file, lowercase hex.
    pub sha256: String,
    #[serde(default)]
    pub bank: u16,
    #[serde(default)]
    pub preset: u8,
    #[serde(default = "full_velocity")]
    pub render_velocity: u8,
}

fn full_velocity() -> u8 {
    127
}

/// Render lengths a SoundFont note is rounded up to (D-100); longer notes use the last.
pub const LENGTH_BUCKETS_MS: [Ms; 6] = [125, 250, 500, 1000, 2000, 4000];

/// The render length for a note of `length` ms.
pub fn length_bucket(length: Ms) -> Ms {
    LENGTH_BUCKETS_MS
        .iter()
        .copied()
        .find(|&b| b >= length)
        .unwrap_or(LENGTH_BUCKETS_MS[LENGTH_BUCKETS_MS.len() - 1])
}

impl SoundFontPreset {
    /// The cached render of one key at one length bucket, relative to the project
    /// folder. The name holds every part of the cache key (D-100), so a file that
    /// exists never needs rendering again.
    pub fn render_path(&self, key: u8, length: Ms) -> PathBuf {
        let sha: String = self.sha256.chars().take(16).collect();
        Path::new("samples")
            .join("rendered")
            .join(sha)
            .join(format!(
                "b{}-p{}-k{}-v{}-{}ms.wav",
                self.bank,
                self.preset,
                key,
                self.render_velocity,
                length_bucket(length)
            ))
    }
}

/// Where an instrument channel's sound comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InstrumentSource {
    Kit(Kit),
    #[serde(rename = "soundfont")]
    SoundFont(SoundFontPreset),
}

impl InstrumentSource {
    /// What makes this source unsafe to write files for, or `None` (D-126). Every name
    /// that ends up in a project-relative path must be one plain name: the kit's folder,
    /// its variants' folders and its key files, and the SoundFont digest that names the
    /// render folder.
    pub fn unsafe_name(&self) -> Option<String> {
        use crate::paths::{is_plain_name, is_sha256};
        match self {
            Self::Kit(kit) => {
                if !is_plain_name(&kit.name) {
                    return Some(format!(
                        "a kit folder name that isn't a plain name ({:?})",
                        kit.name
                    ));
                }
                for variant in &kit.variants {
                    if !variant.name.is_empty() && !is_plain_name(&variant.name) {
                        return Some(format!(
                            "a kit variant name that isn't a plain name ({:?})",
                            variant.name
                        ));
                    }
                    if let Some(file) = variant.keys.values().find(|f| !is_plain_name(f)) {
                        return Some(format!(
                            "a key file name that isn't a plain name ({file:?})"
                        ));
                    }
                }
                None
            }
            Self::SoundFont(sf) => (!is_sha256(&sf.sha256))
                .then(|| format!("a SoundFont digest that isn't SHA-256 ({:?})", sf.sha256)),
        }
    }

    /// The project-relative file a note plays, or `None` when the source has no sample
    /// for its key (a missing key makes no sound, D-99).
    pub fn note_file(&self, note: &Note) -> Option<PathBuf> {
        match self {
            Self::Kit(kit) => {
                let variant = kit.variant_for(note.length)?;
                let file = variant.keys.get(&note.key)?;
                Some(match kit.cut_for(variant, note.length) {
                    Some(length) => kit.cut_path(variant, file, length),
                    None => kit.copy_path(variant, file),
                })
            }
            Self::SoundFont(sf) => Some(sf.render_path(note.key, note.length)),
        }
    }

    /// Whether the source can sound `key` at all.
    pub fn has_key(&self, key: u8) -> bool {
        match self {
            Self::Kit(kit) => kit.has_key(key),
            Self::SoundFont(_) => key <= 127,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn variant(name: &str, length_ms: u32, keys: &[(u8, &str)]) -> KitVariant {
        KitVariant {
            name: name.into(),
            length_ms,
            keys: keys
                .iter()
                .map(|&(k, f)| (k, f.to_string()))
                .collect::<BTreeMap<_, _>>(),
        }
    }

    fn kit(variants: Vec<KitVariant>, rule: VariantRule) -> Kit {
        Kit {
            library_path: "lib/Piano".into(),
            name: "Piano".into(),
            middle_c: Some(MiddleC::C5),
            variants,
            variant_rule: rule,
            cut_at_note_end: false,
        }
    }

    fn note(time: Ms, key: u8, length: Ms) -> Note {
        Note {
            time,
            key,
            length,
            volume: 1.0,
        }
    }

    #[test]
    fn by_length_takes_the_shortest_long_enough_variant() {
        let k = kit(
            vec![
                variant("long", 2000, &[(60, "C5.wav")]),
                variant("short", 300, &[(60, "C5.wav")]),
                variant("mid", 800, &[(60, "C5.wav")]),
            ],
            VariantRule::ByLength,
        );
        assert_eq!(k.variant_for(100).unwrap().name, "short");
        assert_eq!(k.variant_for(300).unwrap().name, "short");
        assert_eq!(k.variant_for(301).unwrap().name, "mid");
        assert_eq!(
            k.variant_for(5000).unwrap().name,
            "long",
            "the longest when none is long enough"
        );
        let fixed = Kit {
            variant_rule: VariantRule::Fixed {
                variant: "mid".into(),
            },
            ..k
        };
        assert_eq!(fixed.variant_for(5000).unwrap().name, "mid");
    }

    #[test]
    fn a_note_plays_the_projects_copy_and_a_missing_key_plays_nothing() {
        let source = InstrumentSource::Kit(kit(
            vec![
                variant("short", 300, &[(60, "Piano_C5.wav")]),
                variant("", 0, &[]),
            ],
            VariantRule::Fixed {
                variant: "short".into(),
            },
        ));
        assert_eq!(
            source.note_file(&note(0, 60, 100)),
            Some(
                Path::new("samples")
                    .join("kits")
                    .join("Piano")
                    .join("short")
                    .join("Piano_C5.wav")
            )
        );
        assert_eq!(source.note_file(&note(0, 61, 100)), None);
        assert!(source.has_key(60) && !source.has_key(61));
        let single = kit(
            vec![variant("", 0, &[(60, "C5.wav")])],
            VariantRule::ByLength,
        );
        assert_eq!(
            single.copy_path(&single.variants[0], "C5.wav"),
            Path::new("samples")
                .join("kits")
                .join("Piano")
                .join("C5.wav")
        );
    }

    #[test]
    fn grouping_pulls_a_rolled_chord_onto_its_first_note() {
        let n = |time, key, length| Note {
            time,
            key,
            length,
            volume: 0.5,
        };
        // A 12 ms roll, then a note 20 ms after the next one.
        let (grouped, moments) = group_notes(
            &[
                n(1012, 67, 488),
                n(1000, 60, 500),
                n(1006, 64, 494),
                n(2000, 60, 100),
                n(2020, 62, 100),
            ],
            15,
        );
        assert_eq!(moments, 3);
        let ids: Vec<_> = grouped.iter().map(|n| (n.time, n.key, n.length)).collect();
        assert_eq!(
            ids,
            vec![
                (1000, 60, 500),
                (1000, 64, 500),
                (1000, 67, 500),
                (2000, 60, 100),
                (2020, 62, 100)
            ],
            "end times kept"
        );
        // A flam on one key merges, keeping the louder and longer note.
        let (flam, _) = group_notes(
            &[
                n(1000, 60, 50),
                Note {
                    volume: 0.9,
                    ..n(1005, 60, 50)
                },
            ],
            15,
        );
        assert_eq!(flam.len(), 1);
        assert_eq!(
            (flam[0].time, flam[0].length, flam[0].volume),
            (1000, 55, 0.9)
        );
        // Leniency 0 leaves everything where it is.
        let (same, moments) = group_notes(&[n(1000, 60, 10), n(1003, 64, 10)], 0);
        assert_eq!((same.len(), moments), (2, 2));
    }

    #[test]
    fn changing_middle_c_moves_every_key_by_octaves() {
        let k = kit(
            vec![variant("", 0, &[(72, "C5.wav"), (127, "G9.wav")])],
            VariantRule::ByLength,
        );
        let k = Kit {
            middle_c: Some(MiddleC::C4),
            ..k
        };
        let fl = k.with_middle_c(MiddleC::C5);
        assert_eq!(fl.middle_c, Some(MiddleC::C5));
        assert_eq!(
            fl.variants[0].keys.get(&60).map(String::as_str),
            Some("C5.wav")
        );
        assert_eq!(
            fl.variants[0].keys.get(&115).map(String::as_str),
            Some("G9.wav")
        );
        let yamaha = k.with_middle_c(MiddleC::C3);
        assert_eq!(
            yamaha.variants[0].keys.get(&84).map(String::as_str),
            Some("C5.wav")
        );
        assert_eq!(
            yamaha.variants[0].keys.len(),
            1,
            "G9 is past MIDI 127 under C3"
        );
        let numbered = Kit {
            middle_c: None,
            ..k.clone()
        };
        assert_eq!(numbered.with_middle_c(MiddleC::C5), numbered);
    }

    #[test]
    fn soundfont_renders_are_bucketed_by_length() {
        assert_eq!(length_bucket(1), 125);
        assert_eq!(length_bucket(125), 125);
        assert_eq!(length_bucket(126), 250);
        assert_eq!(length_bucket(60_000), 4000);
        let sf = InstrumentSource::SoundFont(SoundFontPreset {
            path: "gm.sf2".into(),
            sha256: "0123456789abcdef0123".into(),
            bank: 0,
            preset: 4,
            render_velocity: 127,
        });
        let path = sf.note_file(&note(0, 60, 400)).unwrap();
        assert_eq!(
            path,
            Path::new("samples")
                .join("rendered")
                .join("0123456789abcdef")
                .join("b0-p4-k60-v127-500ms.wav")
        );
    }

    #[test]
    fn notes_normalize_and_merge() {
        let n = Note {
            time: 0,
            key: 200,
            length: 0,
            volume: 1.5,
        }
        .normalized();
        assert_eq!((n.key, n.length, n.volume), (127, 1, 1.0));
        let mut a = Note {
            time: 0,
            key: 60,
            length: 100,
            volume: 0.4,
        };
        a.merge(&Note {
            time: 0,
            key: 60,
            length: 50,
            volume: 0.9,
        });
        assert_eq!((a.length, a.volume), (100, 0.9));
    }

    #[test]
    fn sources_serialize_with_a_kind_tag() {
        let sf = InstrumentSource::SoundFont(SoundFontPreset {
            path: "a.sf2".into(),
            sha256: "ff".into(),
            bank: 0,
            preset: 0,
            render_velocity: 127,
        });
        let json = serde_json::to_value(&sf).unwrap();
        assert_eq!(json["kind"], "soundfont");
        assert_eq!(
            serde_json::from_value::<InstrumentSource>(json).unwrap(),
            sf
        );
        let k = InstrumentSource::Kit(kit(
            vec![variant("", 0, &[(60, "C5.wav")])],
            VariantRule::ByLength,
        ));
        let json = serde_json::to_value(&k).unwrap();
        assert_eq!(json["kind"], "kit");
        assert_eq!(json["middle_c"], "c5");
        assert_eq!(json["variant_rule"]["kind"], "by_length");
        assert_eq!(serde_json::from_value::<InstrumentSource>(json).unwrap(), k);
    }

    #[test]
    fn a_kit_note_is_cut_at_its_rounded_length_unless_its_sample_is_shorter() {
        let mut long = kit(
            vec![variant("Long", 1500, &[(60, "C5.wav")])],
            VariantRule::ByLength,
        );
        long.cut_at_note_end = true;
        let source = InstrumentSource::Kit(long.clone());
        let cut = |length| source.note_file(&note(0, 60, length));
        let rendered = Path::new("samples")
            .join("rendered")
            .join("kits")
            .join("Piano")
            .join("Long");
        assert_eq!(cut(200), Some(rendered.join("C5-250ms.wav")));
        assert_eq!(cut(1000), Some(rendered.join("C5-1000ms.wav")));
        let whole = Some(long.copy_path(&long.variants[0], "C5.wav"));
        assert_eq!(
            cut(1200),
            whole,
            "a 2000 ms step isn't shorter than the 1500 ms files"
        );
        assert_eq!(
            cut(5000),
            whole,
            "past the last step the sample plays whole"
        );
        long.cut_at_note_end = false;
        assert_eq!(
            InstrumentSource::Kit(long.clone()).note_file(&note(0, 60, 200)),
            whole
        );
        // Kits saved before the switch existed cut their notes.
        let mut json = serde_json::to_value(InstrumentSource::Kit(long)).unwrap();
        json.as_object_mut().unwrap().remove("cut_at_note_end");
        let InstrumentSource::Kit(read) = serde_json::from_value(json).unwrap() else {
            panic!("a kit");
        };
        assert!(read.cut_at_note_end);
    }
}
