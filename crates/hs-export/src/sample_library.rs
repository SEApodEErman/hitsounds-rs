//! Loading sample sources and rendering merged sample files.

use crate::encode::SourceKind;
use crate::file_lookup::Lookup;
use hs_audio::fx::{FxParams, ProcessStats};
use hs_audio::{AudioBuffer, conform, decode_file};
use hs_core::SampleFxKey;
use hs_core::packing::{Source, SourceMix};
use hs_core::paths::NetworkTrust;
use osu_format::sample::sample_file_stem;
use osu_format::{Hitsound, SampleSet};
use std::collections::{BTreeSet, HashMap};
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, thiserror::Error, PartialEq)]
pub enum RenderError {
    #[error("no skin folder is set, but the default {0} sound is needed")]
    NoSkinDir(String),
    #[error("the skin folder has no {0} sample (.wav/.ogg/.mp3)")]
    MissingSkinSample(String),
    #[error("{0}")]
    Decode(String),
    /// A network path on a server the user hasn't chosen (D-127).
    #[error("{0}")]
    Untrusted(String),
}

/// Extensions osu! accepts for indexed samples, in osu!stable lookup order (findings §2).
pub const SAMPLE_EXTENSIONS: [&str; 3] = ["wav", "mp3", "ogg"];

/// Rendered sample files are written at this rate.
pub const RENDER_RATE: u32 = 44_100;

/// Finds `<dir>/<stem>.<wav|mp3|ogg>`, as osu! does: the stem and the extension may be
/// in any case, an exact name wins over one that differs in case, and the extensions are
/// tried in osu!'s order (D-166).
pub fn find_sample(dir: &Path, stem: &str) -> Option<PathBuf> {
    find_sample_in(&Lookup::new(dir), stem)
}

/// [`find_sample`] in a folder that is looked at again and again, such as the skin.
fn find_sample_in(lookup: &Lookup, stem: &str) -> Option<PathBuf> {
    SAMPLE_EXTENSIONS
        .iter()
        .find_map(|ext| lookup.find_file(&format!("{stem}.{ext}")))
}

/// How many shaped results [`SampleLibrary`] keeps, and how many shaped sources it
/// keeps conformed (D-203). Dragging a shaping control makes a new shaping per step;
/// the least recently used go first. Raw decodes are kept whatever happens.
pub const MAX_SHAPED: usize = 64;

/// Drops the least recently used entries `counted` selects until at most `cap` remain.
fn evict_lru<K: Clone + Eq + Hash, V>(
    map: &mut HashMap<K, (V, u64)>,
    cap: usize,
    counted: impl Fn(&K) -> bool,
) {
    let mut held: Vec<(u64, K)> = map
        .iter()
        .filter(|(k, _)| counted(k))
        .map(|(k, (_, used))| (*used, k.clone()))
        .collect();
    if held.len() <= cap {
        return;
    }
    held.sort_unstable_by_key(|(used, _)| *used);
    let excess = held.len() - cap;
    for (_, k) in held.into_iter().take(excess) {
        map.remove(&k);
    }
}

fn is_shaped(source: &Source) -> bool {
    matches!(source, Source::File { fx: Some(_), .. })
}

/// The shaping of a sample in `hs-audio`'s terms (D-203).
pub fn fx_params(key: &SampleFxKey) -> FxParams {
    FxParams {
        gain_pct: key.gain_pct,
        soft_clip: key.soft_clip,
        start_ms: key.start_ms,
        end_ms: key.end_ms,
        fade_out_ms: key.fade_out_ms,
        anti_click_in: key.anti_click_in,
        speed_pct: key.speed_pct,
        keep_pitch: key.keep_pitch,
    }
}

/// One shaped file and what shaping found (D-203).
type Shaped = (Arc<AudioBuffer>, ProcessStats);

/// Decodes and caches the audio behind [`Source`]s for one project.
pub struct SampleLibrary {
    project_dir: PathBuf,
    skin_dir: Option<PathBuf>,
    /// The skin folder's lookup, which lists the folder once and not for every sample.
    skin: Option<Lookup>,
    /// The project folder's own server is always trusted; others come from the app (D-127).
    trust: NetworkTrust,
    /// Decoded sources. A file is decoded once, as `Source::File { fx: None }`, however
    /// it is shaped (D-203).
    cache: HashMap<Source, Result<Arc<AudioBuffer>, RenderError>>,
    /// Shaped files by path and shaping (D-203), so changing a shaping never decodes
    /// the file again. At most [`MAX_SHAPED`], with when each was last used.
    processed: HashMap<(PathBuf, SampleFxKey), (Shaped, u64)>,
    /// Sources already conformed to `(RENDER_RATE, channels)` for [`Self::render`],
    /// so a 48 kHz sample mixed into dozens of slots is resampled once, not per mix.
    /// Shaped sources are held to [`MAX_SHAPED`] like `processed`.
    conformed: HashMap<(Source, u16), (Arc<AudioBuffer>, u64)>,
    /// Cached file classifications (`SourceKind::of_file`) so preview's `slot_handling`
    /// never re-opens sample files on every edit (D-219).
    kinds: HashMap<PathBuf, Option<SourceKind>>,
    /// The use clock of the two bounded caches.
    clock: u64,
}

impl SampleLibrary {
    pub fn new(project_dir: impl Into<PathBuf>, skin_dir: Option<PathBuf>) -> Self {
        let project_dir = project_dir.into();
        let trust = std::iter::once(&project_dir).collect();
        Self {
            project_dir,
            skin: skin_dir.as_deref().map(Lookup::new),
            skin_dir,
            trust,
            cache: HashMap::new(),
            processed: HashMap::new(),
            conformed: HashMap::new(),
            kinds: HashMap::new(),
            clock: 0,
        }
    }

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// The servers a sample path may be on (D-127), on top of the project folder's.
    pub fn set_trust(&mut self, mut trust: NetworkTrust) {
        trust.trust(&self.project_dir);
        if self.trust != trust {
            self.trust = trust;
            self.forget_failures();
        }
    }

    /// Whether a resolved sample path may be opened (D-127).
    pub fn allows(&self, path: &Path) -> bool {
        self.trust.allows(path)
    }

    pub fn skin_dir(&self) -> Option<&Path> {
        self.skin_dir.as_deref()
    }

    /// Changing the skin folder drops every cached skin sample.
    pub fn set_skin_dir(&mut self, skin_dir: Option<PathBuf>) {
        if self.skin_dir != skin_dir {
            self.skin = skin_dir.as_deref().map(Lookup::new);
            self.skin_dir = skin_dir;
            self.cache
                .retain(|s, _| !matches!(s, Source::Skin { .. } | Source::SkinSlider { .. }));
            self.conformed
                .retain(|(s, _), _| !matches!(s, Source::Skin { .. } | Source::SkinSlider { .. }));
            self.kinds.clear();
        }
    }

    /// Forgets everything, e.g. after sample files changed on disk.
    pub fn clear(&mut self) {
        self.cache.clear();
        self.processed.clear();
        self.conformed.clear();
        self.kinds.clear();
        self.forget_skin_listing();
    }

    fn forget_skin_listing(&mut self) {
        if let Some(skin) = &mut self.skin {
            skin.forget_listing();
        }
    }

    /// Seeds the cache with an already-decoded buffer so a pending import can preview
    /// its samples in memory without writing files into `samples/` before commit.
    pub fn insert(&mut self, source: Source, audio: Arc<AudioBuffer>) {
        if let Source::File { path, .. } = &source {
            // Shaped copies of a replaced file are stale.
            self.processed.retain(|(p, _), _| p != path);
            self.conformed
                .retain(|(s, _), _| !matches!(s, Source::File { path: p, .. } if p == path));
            let resolved = self.resolve_path(path);
            self.kinds.remove(&resolved);
        } else {
            self.conformed.retain(|(s, _), _| s != &source);
        }
        self.cache.insert(source, Ok(audio));
    }

    /// Forgets one file, decoded and shaped, e.g. after it changed on disk.
    pub fn forget_file(&mut self, path: &Path) {
        self.cache
            .retain(|s, _| !matches!(s, Source::File { path: p, .. } if p == path));
        self.processed.retain(|(p, _), _| p != path);
        self.conformed
            .retain(|(s, _), _| !matches!(s, Source::File { path: p, .. } if p == path));
        let resolved = self.resolve_path(path);
        self.kinds.remove(&resolved);
        self.kinds.remove(path);
    }

    /// Cached header-only classification of an already-resolved sample path (D-219).
    pub(crate) fn source_kind(&mut self, resolved: &Path) -> Option<SourceKind> {
        if let Some(&cached) = self.kinds.get(resolved) {
            return cached;
        }
        let kind = SourceKind::of_file(resolved);
        self.kinds.insert(resolved.to_path_buf(), kind);
        kind
    }

    /// A file shaped by `fx` and what shaping found (D-203): the decode is cached by
    /// path and the result by path and shaping.
    pub fn load_shaped(
        &mut self,
        path: &Path,
        fx: &SampleFxKey,
    ) -> Result<(Arc<AudioBuffer>, ProcessStats), RenderError> {
        let key = (path.to_path_buf(), *fx);
        let now = self.tick();
        if let Some((hit, used)) = self.processed.get_mut(&key) {
            *used = now;
            return Ok(hit.clone());
        }
        let raw = self.load(&Source::File {
            path: path.to_path_buf(),
            fx: None,
        })?;
        let (buf, stats) = hs_audio::fx::process(&raw, &fx_params(fx));
        let out = (Arc::new(buf), stats);
        self.processed.insert(key, (out.clone(), now));
        evict_lru(&mut self.processed, MAX_SHAPED, |_| true);
        Ok(out)
    }

    /// A project-relative (or absolute) sample path as a real path.
    pub fn resolve_path(&self, path: &Path) -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            hs_core::paths::join_stored(&self.project_dir, path)
        }
    }

    /// The skin file for a default sound, if the skin folder has one (D-30).
    pub fn skin_file(&self, set: SampleSet, sound: Hitsound) -> Result<PathBuf, RenderError> {
        let stem = sample_file_stem(set, sound, 1).unwrap_or_else(|| "auto".into());
        let skin = self
            .skin
            .as_ref()
            .ok_or_else(|| RenderError::NoSkinDir(stem.clone()))?;
        find_sample_in(skin, &stem).ok_or(RenderError::MissingSkinSample(stem))
    }

    /// Drops cached failures, so a file that has appeared since (a kit key just copied,
    /// a SoundFont note just rendered) loads on the next try.
    pub fn forget_failures(&mut self) {
        self.cache.retain(|_, loaded| loaded.is_ok());
        self.kinds.retain(|_, kind| kind.is_some());
        self.forget_skin_listing();
    }

    /// The decoded audio of one source, at its native rate and layout.
    pub fn load(&mut self, source: &Source) -> Result<Arc<AudioBuffer>, RenderError> {
        if let Source::File { path, fx: Some(fx) } = source {
            // D-203: shaped from the raw decode, which `allows` guards (D-127).
            return self.load_shaped(path, fx).map(|(buf, _)| buf);
        }
        if let Some(hit) = self.cache.get(source) {
            return hit.clone();
        }
        let loaded = match source {
            Source::Silent => Ok(AudioBuffer::silent(RENDER_RATE, 1, 0)),
            Source::Skin { set, sound } => self
                .skin_file(*set, *sound)
                .and_then(|p| decode_file(&p).map_err(|e| RenderError::Decode(e.to_string()))),
            Source::SkinSlider { set, sound } => {
                let stem = sound.stem(*set, 1).unwrap_or_default();
                let path = self
                    .skin
                    .as_ref()
                    .ok_or_else(|| RenderError::NoSkinDir(stem.clone()))
                    .and_then(|skin| {
                        find_sample_in(skin, &stem).ok_or(RenderError::MissingSkinSample(stem))
                    });
                path.and_then(|p| decode_file(&p).map_err(|e| RenderError::Decode(e.to_string())))
            }
            Source::File { path, .. } => {
                let path = self.resolve_path(path);
                if self.allows(&path) {
                    decode_file(&path).map_err(|e| RenderError::Decode(e.to_string()))
                } else {
                    Err(RenderError::Untrusted(hs_core::paths::untrusted_message(
                        &path,
                    )))
                }
            }
        }
        .map(Arc::new);
        self.cache.insert(source.clone(), loaded.clone());
        loaded
    }

    /// Mixes the sources of one sample slot into the audio of its file: every source
    /// at its baked gain, 44.1 kHz, stereo only if a source is stereo.
    pub fn render(&mut self, mixes: &BTreeSet<SourceMix>) -> Result<AudioBuffer, RenderError> {
        let mut inputs: Vec<(&Source, Arc<AudioBuffer>, f32)> = Vec::new();
        for mix in mixes {
            if mix.source == Source::Silent {
                continue;
            }
            inputs.push((
                &mix.source,
                self.load(&mix.source)?,
                f32::from(mix.gain_pct) / 100.0,
            ));
        }
        let channels = if inputs.iter().any(|(_, b, _)| b.channels >= 2) {
            2
        } else {
            1
        };
        let mut conformed: Vec<(Arc<AudioBuffer>, f32)> = Vec::with_capacity(inputs.len());
        for (source, buf, gain) in inputs {
            if buf.frames() == 0 {
                continue;
            }
            let ready = if buf.sample_rate == RENDER_RATE && buf.channels == channels {
                buf
            } else if let Some((cached, used)) = self.conformed.get_mut(&(source.clone(), channels))
            {
                self.clock += 1;
                *used = self.clock;
                Arc::clone(cached)
            } else {
                let c = Arc::new(
                    conform(&buf, RENDER_RATE, channels)
                        .map_err(|e| RenderError::Decode(e.to_string()))?,
                );
                let now = self.tick();
                self.conformed
                    .insert((source.clone(), channels), (Arc::clone(&c), now));
                if is_shaped(source) {
                    evict_lru(&mut self.conformed, MAX_SHAPED, |(s, _)| is_shaped(s));
                }
                c
            };
            conformed.push((ready, gain));
        }
        if conformed.is_empty() {
            return Ok(AudioBuffer::silent(RENDER_RATE, 1, 0));
        }
        let refs: Vec<(&AudioBuffer, f32)> =
            conformed.iter().map(|(b, g)| (b.as_ref(), *g)).collect();
        hs_audio::offline_mix::mix(&refs).map_err(|e| RenderError::Decode(e.to_string()))
    }
}

/// A short human description of a slot's content, e.g. `kick.wav + skin soft-hitnormal 50%`.
pub fn describe(mixes: &BTreeSet<SourceMix>) -> String {
    let parts: Vec<String> = mixes
        .iter()
        .map(|m| {
            let name = match &m.source {
                Source::Silent => "silence".to_owned(),
                Source::Skin { set, sound } => {
                    format!(
                        "skin {}",
                        sample_file_stem(*set, *sound, 1).unwrap_or_default()
                    )
                }
                Source::SkinSlider { set, sound } => {
                    format!("skin {}", sound.stem(*set, 1).unwrap_or_default())
                }
                Source::File { path, fx } => {
                    let name = path.file_name().map_or_else(
                        || path.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    );
                    match fx {
                        Some(fx) => format!("{name} (shaped, gain {}%)", fx.gain_pct),
                        None => name,
                    }
                }
            };
            if m.gain_pct == 100 {
                name
            } else {
                format!("{name} {}%", m.gain_pct)
            }
        })
        .collect();
    parts.join(" + ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_saved_on_windows_loads_its_backslash_sample_paths() {
        // D-165: `samples\kits\Piano\C4.wav` is a path on every OS, not one file name.
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("samples").join("kits").join("Piano");
        std::fs::create_dir_all(&folder).unwrap();
        let tone = AudioBuffer::silent(44_100, 1, 4410);
        std::fs::write(folder.join("C4.wav"), crate::wav::encode_pcm16(&tone)).unwrap();

        let mut library = SampleLibrary::new(dir.path(), None);
        let stored = PathBuf::from(r"samples\kits\Piano\C4.wav");
        assert_eq!(library.resolve_path(&stored), folder.join("C4.wav"));
        let source = Source::File {
            path: stored,
            fx: None,
        };
        assert_eq!(library.load(&source).unwrap().frames(), 4410);
        // Forward slashes, as a project made elsewhere may have them, resolve the same.
        let slashes = PathBuf::from("samples/kits/Piano/C4.wav");
        assert_eq!(library.resolve_path(&slashes), folder.join("C4.wav"));
    }

    #[test]
    fn a_shaped_file_is_decoded_once_and_shaped_per_key() {
        // D-203: changing the shaping never decodes the file again.
        let dir = tempfile::tempdir().unwrap();
        let tone = AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: (0..4410)
                .map(|i| if i % 2 == 0 { 0.4 } else { -0.4 })
                .collect(),
        };
        std::fs::write(dir.path().join("kick.wav"), crate::wav::encode_pcm16(&tone)).unwrap();
        let mut library = SampleLibrary::new(dir.path(), None);
        let shaped = |gain: f32| Source::File {
            path: "kick.wav".into(),
            fx: hs_core::SampleFx {
                gain,
                ..hs_core::SampleFx::default()
            }
            .to_key(),
        };
        let raw = library.load(&shaped(1.0)).unwrap();
        let loud = library.load(&shaped(2.0)).unwrap();
        assert!((raw.peak() - 0.4).abs() < 1e-3);
        assert!((loud.peak() - 0.8).abs() < 1e-3);
        // Gone from disk: shaped copies still come from the one cached decode.
        std::fs::remove_file(dir.path().join("kick.wav")).unwrap();
        let hard = library.load(&shaped(3.0)).unwrap();
        assert!((hard.peak() - 1.0).abs() < 1e-6, "clipped at full scale");
        let Source::File { fx: Some(key), .. } = shaped(3.0) else {
            unreachable!()
        };
        let (_, stats) = library.load_shaped(Path::new("kick.wav"), &key).unwrap();
        assert!(stats.clipped && (stats.pre_clip_peak - 1.2).abs() < 1e-3);
        // A file replaced in memory drops its shaped copies.
        library.insert(
            Source::File {
                path: "kick.wav".into(),
                fx: None,
            },
            Arc::new(AudioBuffer::silent(44_100, 1, 10)),
        );
        assert_eq!(library.load(&shaped(2.0)).unwrap().peak(), 0.0);
        library.forget_file(Path::new("kick.wav"));
        assert!(library.load(&shaped(2.0)).is_err());
    }

    #[test]
    fn shaped_results_are_capped_and_the_least_recently_used_go_first() {
        // D-203: a gain drag makes a new shaping per step. The caches stay bounded,
        // the one decode stays, and the shaping still in use survives.
        let dir = tempfile::tempdir().unwrap();
        let tone = AudioBuffer {
            sample_rate: 22_050,
            channels: 1,
            samples: (0..441)
                .map(|i| if i % 2 == 0 { 0.4 } else { -0.4 })
                .collect(),
        };
        std::fs::write(dir.path().join("kick.wav"), crate::wav::encode_pcm16(&tone)).unwrap();
        let mut library = SampleLibrary::new(dir.path(), None);
        let shaped = |gain_pct: u16| Source::File {
            path: "kick.wav".into(),
            fx: Some(SampleFxKey {
                gain_pct,
                soft_clip: false,
                start_ms: 0,
                end_ms: None,
                fade_out_ms: 0,
                anti_click_in: false,
                speed_pct: 100,
                keep_pitch: false,
            }),
        };
        let render = |library: &mut SampleLibrary, gain_pct| {
            let mixes = BTreeSet::from([SourceMix {
                source: shaped(gain_pct),
                gain_pct: 100,
            }]);
            library.render(&mixes).unwrap()
        };
        let kept = 101;
        render(&mut library, kept);
        for gain_pct in 102..102 + 2 * MAX_SHAPED as u16 {
            render(&mut library, gain_pct);
            render(&mut library, kept);
        }
        assert_eq!(library.processed.len(), MAX_SHAPED);
        let shaped_conformed = library.conformed.keys().filter(|(s, _)| is_shaped(s));
        assert_eq!(shaped_conformed.count(), MAX_SHAPED);
        assert_eq!(library.cache.len(), 1, "the raw decode is kept");
        let Source::File { fx: Some(key), .. } = shaped(kept) else {
            unreachable!()
        };
        assert!(
            library
                .processed
                .contains_key(&(PathBuf::from("kick.wav"), key))
        );
        assert!(library.conformed.contains_key(&(shaped(kept), 1)));
        let Source::File {
            fx: Some(first), ..
        } = shaped(102)
        else {
            unreachable!()
        };
        assert!(
            !library
                .processed
                .contains_key(&(PathBuf::from("kick.wav"), first))
        );
    }

    #[test]
    fn the_skin_folder_is_listed_once_and_again_only_when_asked() {
        let skin = tempfile::tempdir().unwrap();
        std::fs::write(skin.path().join("Normal-HitClap.WAV"), "clap").unwrap();
        let mut library = SampleLibrary::new(skin.path(), Some(skin.path().to_path_buf()));
        let found = |library: &SampleLibrary, sound| {
            library
                .skin_file(SampleSet::Normal, sound)
                .ok()
                .and_then(|p| std::fs::read_to_string(p).ok())
        };
        assert_eq!(found(&library, Hitsound::Clap).as_deref(), Some("clap"));
        assert_eq!(found(&library, Hitsound::Clap).as_deref(), Some("clap"));
        // A disk that ignores case finds the file by its exact name, with no listing.
        let listed = library.skin.as_ref().unwrap().is_listed();
        std::fs::write(skin.path().join("Normal-HitFinish.OGG"), "finish").unwrap();
        if listed {
            // Listed once already, so a file that only differs in case is not seen yet.
            assert_eq!(found(&library, Hitsound::Finish), None);
            library.forget_failures();
            assert_eq!(found(&library, Hitsound::Finish).as_deref(), Some("finish"));
            library.clear();
            assert!(!library.skin.as_ref().unwrap().is_listed());
            assert_eq!(found(&library, Hitsound::Clap).as_deref(), Some("clap"));
            assert!(library.skin.as_ref().unwrap().is_listed());
        } else {
            assert_eq!(found(&library, Hitsound::Finish).as_deref(), Some("finish"));
        }
        // Another skin folder starts with no listing.
        let other = tempfile::tempdir().unwrap();
        library.set_skin_dir(Some(other.path().to_path_buf()));
        assert!(!library.skin.as_ref().unwrap().is_listed());
        assert_eq!(found(&library, Hitsound::Clap), None);
        library.set_skin_dir(None);
        assert!(matches!(
            library.skin_file(SampleSet::Normal, Hitsound::Clap),
            Err(RenderError::NoSkinDir(_))
        ));
    }

    #[test]
    fn skin_samples_are_found_in_any_case_and_osus_extension_order() {
        // D-166: the stem and the extension may be in any case, and `.wav` comes first.
        let dir = tempfile::tempdir().unwrap();
        for file in ["Soft-HitNormal.OGG", "drum-hitclap.mp3", "DRUM-HITCLAP.Wav"] {
            std::fs::write(dir.path().join(file), file).unwrap();
        }
        let name = |stem| {
            find_sample(dir.path(), stem)
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()))
        };
        assert_eq!(
            name("soft-hitnormal").as_deref(),
            Some("soft-hitnormal.ogg")
        );
        assert_eq!(name("Drum-HitClap").as_deref(), Some("drum-hitclap.wav"));
        assert_eq!(name("normal-hitwhistle"), None);
        // On a case-sensitive disk the file really is the one in the other case.
        let found = find_sample(dir.path(), "drum-hitclap").unwrap();
        assert_eq!(std::fs::read_to_string(found).unwrap(), "DRUM-HITCLAP.Wav");
    }

    #[test]
    fn a_sample_on_an_untrusted_server_is_not_opened() {
        // D-127: `.invalid` never resolves, so only a refusal returns `Untrusted`.
        let dir = tempfile::tempdir().unwrap();
        let mut library = SampleLibrary::new(dir.path(), None);
        let path = PathBuf::from(r"\\hitsounds-rs-test.invalid\share\kick.wav");
        let source = Source::File {
            path: path.clone(),
            fx: None,
        };
        assert!(matches!(
            library.load(&source),
            Err(RenderError::Untrusted(_))
        ));
        // A shaped copy is refused too: it is made from the raw file.
        let shaped = Source::File {
            path: path.clone(),
            fx: hs_core::SampleFx {
                gain: 2.0,
                ..hs_core::SampleFx::default()
            }
            .to_key(),
        };
        assert!(matches!(
            library.load(&shaped),
            Err(RenderError::Untrusted(_))
        ));
        library.set_trust(std::iter::once(&path).collect());
        assert!(library.allows(&path));
        assert!(library.allows(Path::new("samples/kick.wav")));
    }
}
