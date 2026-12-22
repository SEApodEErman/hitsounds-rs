//! App-wide settings (`settings.json` in the OS config dir): the skin sample folder
//! (D-40), the recent-projects list (D-41), the sample library folders (D-45) and the
//! drums model for separation (D-71), the listening levels (D-77), and the osu!
//! Songs folder and projects folder (D-82), whether to check for updates (D-84), and
//! whether slowed playback keeps the song's pitch (D-90), and the user's keyboard
//! shortcuts (D-92), and the interface language (D-150). Nothing here belongs to a
//! project.

use hs_core::paths::NetworkTrust;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_RECENT: usize = 12;
/// How many library samples and kits Recent keeps (D-198).
pub const MAX_LIBRARY_RECENT: usize = 30;

/// A saved MIDI mapping (keysounds.md §12.9): what each drum key and program became, so
/// a DAW kit layout carries over to the next song.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MidiMap {
    pub name: String,
    /// GM drum key → its channel.
    #[serde(default)]
    pub drums: BTreeMap<u8, DrumSound>,
    /// `bank:program` → its instrument channel.
    #[serde(default)]
    pub programs: BTreeMap<String, ProgramSound>,
}

/// A drum key's channel: matched by name to an existing sample channel, else made new
/// on this slot, playing a library sample or the skin's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrumSound {
    pub channel: String,
    pub sample_set: osu_format::SampleSet,
    pub hitsound: osu_format::Hitsound,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<PathBuf>,
}

/// A program's channel: matched by name to an existing instrument channel, else made
/// new with this kit folder or SoundFont preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProgramSound {
    pub channel: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kit: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soundfont: Option<(PathBuf, u16, u8)>,
}

/// How a program is keyed in a [`MidiMap`].
pub fn program_key(bank: u16, program: u8) -> String {
    format!("{bank}:{program}")
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RecentProject {
    /// The `project.json` path.
    pub file: PathBuf,
    pub name: String,
    pub mapset_dir: PathBuf,
    /// Unix time in milliseconds.
    pub opened_at: u64,
}

/// Listening levels, as osu!'s master, music and effect volume (D-77). They only
/// change what you hear in the app and never touch export (like D-14a). The volumes
/// are saved; the two mutes last for the session, so the app never opens silent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Levels {
    /// 0..=1, scales everything.
    pub master: f32,
    /// 0..=1, the song or drum stem.
    pub music: f32,
    /// 0..=1, hitsounds and sample auditions.
    pub effects: f32,
    #[serde(skip)]
    pub music_muted: bool,
    /// Mute all channels at once without touching their own mute and solo.
    #[serde(skip)]
    pub hits_muted: bool,
}

impl Default for Levels {
    /// Music at 60 % under full-scale hits, which is how preview always sounded.
    fn default() -> Self {
        Self {
            master: 1.0,
            music: 0.6,
            effects: 1.0,
            music_muted: false,
            hits_muted: false,
        }
    }
}

impl Levels {
    /// Linear gains for the song, scheduled hits and auditions.
    pub fn gains(&self) -> (f32, f32, f32) {
        let level = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let master = level(self.master);
        let effects = master * level(self.effects);
        let music = if self.music_muted {
            0.0
        } else {
            master * level(self.music)
        };
        let hits = if self.hits_muted { 0.0 } else { effects };
        (music, hits, effects)
    }

    fn sanitize(&mut self) {
        let defaults = Self::default();
        let clean = |v: f32, fallback: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                fallback
            }
        };
        self.master = clean(self.master, defaults.master);
        self.music = clean(self.music, defaults.music);
        self.effects = clean(self.effects, defaults.effects);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    /// Skin folder that supplies default samples for preview and export mixing (D-30, D-40).
    #[serde(default)]
    pub skin_dir: Option<PathBuf>,
    /// Most recent first.
    #[serde(default)]
    pub recent: Vec<RecentProject>,
    /// Folders browsed by the sample library (D-45).
    #[serde(default)]
    pub library: Vec<PathBuf>,
    /// Library samples and kit folders loaded onto a channel, newest first, at most
    /// [`MAX_LIBRARY_RECENT`] (D-198). Only paths under a library folder are kept, and
    /// they never count toward [`AppSettings::network_trust`] (D-127).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub library_recent: Vec<PathBuf>,
    /// Favourite library folders and samples, in the order added (D-198). Not in
    /// [`AppSettings::network_trust`] either (D-127).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub library_favourites: Vec<PathBuf>,
    /// None follows the Windows animation preference (D-54, D-55).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reduce_motion: Option<bool>,
    /// Interface scale on top of the Windows display scale (D-68). None = 100 %.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_scale: Option<f32>,
    /// The user's ONNX export of the HT-Demucs FT drums model (D-71).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub separation_model: Option<PathBuf>,
    /// Listening levels (D-77).
    #[serde(default)]
    pub levels: Levels,
    /// The osu! Songs folder the mapset picker lists (D-82). None = the one found in
    /// the standard osu! install, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub songs_dir: Option<PathBuf>,
    /// Where new projects are created without asking (D-82). None = ask each time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projects_dir: Option<PathBuf>,
    /// Check GitHub Releases for a newer version at startup (D-84). None = on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_checks: Option<bool>,
    /// Keep the song's pitch below 1x speed (D-90). None = on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_pitch: Option<bool>,
    /// A plain click on the Hit volume lane adds a point, without Ctrl (D-123).
    /// `None` is off: testers changed the curve by accident with stray clicks (D-89).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plain_click_volume: Option<bool>,
    /// Show the moments where channels of different sample sets merge: in the review
    /// (D-125), and on the rack rows and lanes (D-134).
    /// None = off: it is a heads-up, not a fault.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_clash_warnings: Option<bool>,
    /// A click or drag on the song overview moves only the view and leaves the
    /// playhead where it is (D-194, issue #4). None = off: the bar seeks (D-172).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overview_lock_playhead: Option<bool>,
    /// Changed keyboard shortcuts (D-92): action id to bindings such as `Ctrl+S`. Only
    /// actions that differ from the defaults are stored; an empty list means unbound.
    /// The app parses them, so this crate stays free of GUI types.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keybinds: BTreeMap<String, Vec<String>>,
    /// SoundFont files for instrument channels (D-100), each checked when added. Never
    /// bundled with the app.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub soundfonts: Vec<PathBuf>,
    /// The middle-C convention the user chose for a kit folder (D-99), when its names
    /// didn't give it away.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub kit_middle_c: BTreeMap<PathBuf, hs_core::instrument::MiddleC>,
    /// Saved MIDI mappings (keysounds.md §12.9).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub midi_maps: Vec<MidiMap>,
    /// The mapping last used, applied to the next import where its keys match.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_midi_map: Option<String>,
    /// Servers the user chose a file or folder on, in a dialog or from Explorer (D-127),
    /// lower-cased. A project may use network paths on these and on the servers of the
    /// folders above; any other network path counts as missing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trusted_servers: Vec<String>,
    /// The interface language as a BCP 47 tag such as `ja` (D-150). None = follow the
    /// Windows display language. The app maps the tag to a locale, so this crate stays
    /// free of locale handling (D-48).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

impl AppSettings {
    /// D-84: update checks are on unless turned off.
    pub fn checks_for_updates(&self) -> bool {
        self.update_checks.unwrap_or(true)
    }

    /// D-90: slowed playback keeps the pitch unless turned off.
    pub fn keeps_pitch(&self) -> bool {
        self.keep_pitch.unwrap_or(true)
    }

    /// D-123: adding a Hit volume point takes Ctrl+click unless turned off.
    pub fn plain_click_adds_volume(&self) -> bool {
        self.plain_click_volume.unwrap_or(false)
    }

    /// D-125: merged sample sets are listed only when asked for.
    pub fn warns_set_clashes(&self) -> bool {
        self.set_clash_warnings.unwrap_or(false)
    }

    /// D-194: the song overview seeks unless the playhead is locked.
    pub fn locks_overview_playhead(&self) -> bool {
        self.overview_lock_playhead.unwrap_or(false)
    }

    /// The servers a project may reach (D-127): those of every folder and file the
    /// user set here, and the ones they chose files on.
    pub fn network_trust(&self) -> NetworkTrust {
        let mut trust: NetworkTrust = self
            .skin_dir
            .iter()
            .chain(&self.library)
            .chain(&self.separation_model)
            .chain(&self.songs_dir)
            .chain(&self.projects_dir)
            .chain(&self.soundfonts)
            .chain(self.kit_middle_c.keys())
            .chain(self.recent.iter().map(|r| &r.file))
            .collect();
        for server in &self.trusted_servers {
            trust.trust_server(server);
        }
        trust
    }
}

pub struct Settings {
    path: Option<PathBuf>,
    pub value: AppSettings,
    /// Set when the settings file could not be read or written.
    pub warning: Option<crate::Notice>,
}

impl Settings {
    pub fn load(path: Option<PathBuf>) -> Self {
        let mut warning = None;
        let contents = path.as_deref().map(std::fs::read_to_string);
        let mut value = match contents {
            Some(Ok(text)) => serde_json::from_str(&text).unwrap_or_else(|e| {
                // Keep a backup of the unreadable file before a future save replaces it.
                if let Some(p) = path.as_deref() {
                    let backup = p.with_extension("json.bak");
                    let _ = std::fs::copy(p, backup);
                }
                warning = Some(crate::Notice::SettingsReset {
                    detail: e.to_string(),
                });
                AppSettings::default()
            }),
            Some(Err(e)) if e.kind() != std::io::ErrorKind::NotFound => {
                warning = Some(crate::Notice::SettingsUnreadable {
                    detail: e.to_string(),
                });
                AppSettings::default()
            }
            _ => AppSettings::default(),
        };
        value.ui_scale = value
            .ui_scale
            .filter(|s| s.is_finite())
            .map(|s| s.clamp(0.5, 3.0))
            .filter(|s| (s - 1.0).abs() > f32::EPSILON);
        value.levels.sanitize();
        Self {
            path,
            value,
            warning,
        }
    }

    fn update(&mut self, f: impl FnOnce(&mut AppSettings)) -> Result<(), String> {
        let mut next = self.value.clone();
        f(&mut next);
        self.save_value(&next)?;
        self.value = next;
        Ok(())
    }

    pub fn set_skin_dir(&mut self, dir: Option<PathBuf>) -> Result<(), String> {
        self.update(|v| v.skin_dir = dir.as_deref().map(plain))
    }

    pub fn set_separation_model(&mut self, model: Option<PathBuf>) -> Result<(), String> {
        self.update(|v| v.separation_model = model.as_deref().map(plain))
    }

    pub fn set_songs_dir(&mut self, dir: Option<PathBuf>) -> Result<(), String> {
        self.update(|v| v.songs_dir = dir.as_deref().map(plain))
    }

    pub fn set_projects_dir(&mut self, dir: Option<PathBuf>) -> Result<(), String> {
        self.update(|v| v.projects_dir = dir.as_deref().map(plain))
    }

    /// `true` is the default, so it is stored as `None`.
    pub fn set_update_checks(&mut self, on: bool) -> Result<(), String> {
        self.update(|v| v.update_checks = (!on).then_some(false))
    }

    pub fn set_keep_pitch(&mut self, on: bool) -> Result<(), String> {
        self.update(|v| v.keep_pitch = (!on).then_some(false))
    }

    pub fn set_plain_click_volume(&mut self, on: bool) -> Result<(), String> {
        self.update(|v| v.plain_click_volume = on.then_some(true))
    }

    pub fn set_set_clash_warnings(&mut self, on: bool) -> Result<(), String> {
        self.update(|v| v.set_clash_warnings = on.then_some(true))
    }

    pub fn set_overview_lock_playhead(&mut self, on: bool) -> Result<(), String> {
        self.update(|v| v.overview_lock_playhead = on.then_some(true))
    }

    /// Replaces the changed shortcuts (D-92). An empty map is every default key.
    pub fn set_keybinds(&mut self, keybinds: BTreeMap<String, Vec<String>>) -> Result<(), String> {
        if self.value.keybinds == keybinds {
            return Ok(());
        }
        self.update(|v| v.keybinds = keybinds)
    }

    /// `None` follows the Windows display language (D-150). A blank tag counts as `None`.
    pub fn set_language(&mut self, language: Option<String>) -> Result<(), String> {
        let clean = language
            .map(|tag| tag.trim().to_owned())
            .filter(|tag| !tag.is_empty());
        if self.value.language == clean {
            return Ok(());
        }
        self.update(|v| v.language = clean)
    }

    pub fn set_reduce_motion(&mut self, preference: Option<bool>) -> Result<(), String> {
        self.update(|v| v.reduce_motion = preference)
    }

    /// `None` or 1.0 is the default size. Values are clamped to 50-300 %.
    pub fn set_ui_scale(&mut self, scale: Option<f32>) -> Result<(), String> {
        let clean = scale
            .filter(|s| s.is_finite())
            .map(|s| s.clamp(0.5, 3.0))
            .filter(|s| (s - 1.0).abs() > f32::EPSILON);
        self.update(|v| v.ui_scale = clean)
    }

    /// Saves the volumes; the mutes are kept in memory only (D-77).
    pub fn set_levels(&mut self, mut levels: Levels) -> Result<(), String> {
        levels.sanitize();
        let saved = self.value.levels;
        if (saved.master, saved.music, saved.effects)
            == (levels.master, levels.music, levels.effects)
        {
            self.value.levels = levels;
            return Ok(());
        }
        self.update(|v| v.levels = levels)
    }

    /// Moves `project` to the top of the recent list.
    pub fn touch_recent(&mut self, file: &Path, name: &str, mapset_dir: &Path) {
        let (file, mapset_dir) = (plain(file), plain(mapset_dir));
        touch(&mut self.value.recent, &file, name, &mapset_dir, now_ms());
        self.save_or_warn();
    }

    /// D-40: adopt a format-1 skin path if this machine has no skin setting yet.
    pub fn remember_project(
        &mut self,
        file: &Path,
        project: &hs_core::Project,
        skin: Option<&Path>,
    ) {
        if self.value.skin_dir.is_none() {
            self.value.skin_dir = skin.map(plain);
        }
        self.touch_recent(file, &project.name, &project.mapset_dir);
    }

    pub fn add_library(&mut self, dir: &Path) -> Result<(), String> {
        let dir = plain(dir);
        let key = path_key(&dir);
        self.update(|v| {
            if !v.library.iter().any(|d| path_key(d) == key) {
                v.library.push(dir);
            }
        })
    }

    pub fn remove_library(&mut self, dir: &Path) -> Result<(), String> {
        let key = path_key(dir);
        self.update(|v| v.library.retain(|d| path_key(d) != key))
    }

    /// Puts a library sample or kit folder at the top of Recent (D-198). A path that
    /// isn't under a library folder, such as one chosen with *Choose file…*, is left
    /// out, so it can't push library samples off the list.
    pub fn touch_library_recent(&mut self, path: &Path) {
        let path = plain(path);
        if !self
            .value
            .library
            .iter()
            .any(|root| hs_core::paths::is_under(&path, &plain(root)))
        {
            return;
        }
        let key = path_key(&path);
        if self
            .value
            .library_recent
            .first()
            .is_some_and(|p| path_key(p) == key)
        {
            return;
        }
        let recent = &mut self.value.library_recent;
        recent.retain(|p| path_key(p) != key);
        recent.insert(0, path);
        recent.truncate(MAX_LIBRARY_RECENT);
        self.save_or_warn();
    }

    /// Takes one entry off Recent, or every entry with `None` (D-198).
    pub fn forget_library_recent(&mut self, path: Option<&Path>) -> Result<(), String> {
        let key = path.map(path_key);
        self.update(|v| match &key {
            Some(key) => v.library_recent.retain(|p| path_key(p) != *key),
            None => v.library_recent.clear(),
        })
    }

    /// Adds a library folder or sample to Favourites, or takes it off (D-198).
    pub fn toggle_library_favourite(&mut self, path: &Path) -> Result<(), String> {
        let path = plain(path);
        let key = path_key(&path);
        self.update(|v| {
            let before = v.library_favourites.len();
            v.library_favourites.retain(|p| path_key(p) != key);
            if v.library_favourites.len() == before {
                v.library_favourites.push(path);
            }
        })
    }

    /// Adds a SoundFont after checking that it reads and has a preset (D-100).
    pub fn add_soundfont(&mut self, file: &Path) -> Result<(), String> {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let font = hs_audio::soundfont::Font::read(&bytes)
            .map_err(|e| format!("{}: {e}", file.display()))?;
        if font.presets().is_empty() {
            return Err(format!("{} has no presets.", file.display()));
        }
        let file = plain(file);
        let key = path_key(&file);
        self.update(|v| {
            if !v.soundfonts.iter().any(|f| path_key(f) == key) {
                v.soundfonts.push(file);
            }
        })
    }

    pub fn remove_soundfont(&mut self, file: &Path) -> Result<(), String> {
        let key = path_key(file);
        self.update(|v| v.soundfonts.retain(|f| path_key(f) != key))
    }

    /// Saves a MIDI mapping under its name, replacing one of the same name, and makes
    /// it the one the next import uses (keysounds.md §12.9).
    pub fn save_midi_map(&mut self, map: MidiMap) -> Result<(), String> {
        self.update(|v| {
            v.last_midi_map = Some(map.name.clone());
            match v.midi_maps.iter_mut().find(|m| m.name == map.name) {
                Some(old) => *old = map,
                None => v.midi_maps.push(map),
            }
        })
    }

    /// The saved mapping an import should start from.
    pub fn last_midi_map(&self) -> Option<&MidiMap> {
        let name = self.value.last_midi_map.as_deref()?;
        self.value.midi_maps.iter().find(|m| m.name == name)
    }

    pub fn use_midi_map(&mut self, name: Option<&str>) -> Result<(), String> {
        self.update(|v| v.last_midi_map = name.map(str::to_owned))
    }

    /// Remembers which octave name is middle C for a kit folder (D-99).
    pub fn set_kit_middle_c(
        &mut self,
        kit: &Path,
        middle_c: hs_core::instrument::MiddleC,
    ) -> Result<(), String> {
        let kit = plain(kit);
        let key = path_key(&kit);
        self.update(|v| {
            v.kit_middle_c
                .retain(|existing, _| path_key(existing) != key);
            v.kit_middle_c.insert(kit, middle_c);
        })
    }

    pub fn kit_middle_c(&self, kit: &Path) -> Option<hs_core::instrument::MiddleC> {
        let key = path_key(kit);
        self.value
            .kit_middle_c
            .iter()
            .find(|(existing, _)| path_key(existing) == key)
            .map(|(_, &mc)| mc)
    }

    /// Trusts the server of a path the user chose (D-127). Local paths change nothing.
    /// A failed save is only a warning: the trust still holds until the app closes.
    pub fn trust_chosen(&mut self, path: &Path) {
        let Some(server) = hs_core::paths::network_server(path) else {
            return;
        };
        if !self.value.trusted_servers.contains(&server) {
            self.value.trusted_servers.push(server);
            self.save_or_warn();
        }
    }

    pub fn forget_recent(&mut self, file: &Path) -> Result<(), String> {
        let key = path_key(file);
        self.update(|v| v.recent.retain(|r| path_key(&r.file) != key))
    }

    /// Recent-list updates are a convenience, so a failed write is only a warning.
    fn save_or_warn(&mut self) {
        if let Err(e) = self.save_value(&self.value) {
            self.warning = Some(crate::Notice::Other(e));
        }
    }

    fn save_value(&self, value: &AppSettings) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Err("No app config folder is available, so settings can't be saved.".into());
        };
        let write = || -> std::io::Result<()> {
            let dir = path.parent().unwrap_or(Path::new("."));
            std::fs::create_dir_all(dir)?;
            let json = serde_json::to_string_pretty(value).map_err(std::io::Error::other)?;
            let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
            tmp.write_all(json.as_bytes())?;
            tmp.as_file().sync_all()?;
            tmp.persist(path).map_err(|e| e.error)?;
            Ok(())
        };
        write().map_err(|e| format!("App settings could not be saved: {e}"))
    }
}

/// The stored interface language (D-150), read before the window opens so the first
/// frame is already in the right language. Unlike [`Settings::load`] it never warns
/// or backs up an unreadable file; the full load does that a moment later.
pub fn peek_language(path: &Path) -> Option<String> {
    #[derive(Deserialize)]
    struct Peek {
        #[serde(default)]
        language: Option<String>,
    }
    let text = std::fs::read_to_string(path).ok()?;
    // Cleaned the way `set_language` stores it.
    serde_json::from_str::<Peek>(&text)
        .ok()?
        .language
        .map(|tag| tag.trim().to_owned())
        .filter(|tag| !tag.is_empty())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Drops the Windows verbatim prefix that `canonicalize` adds (`\\?\C:\...`), so one
/// project never appears twice under two spellings of its path.
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    let plain = hs_core::paths::strip_verbatim(&text);
    if plain == text {
        path.to_path_buf()
    } else {
        PathBuf::from(plain)
    }
}

/// Equal keys are one file, with case ignored on Windows only (D-165). The verbatim
/// prefix goes on every OS, since settings may hold a path from a Windows profile.
fn path_key(path: &Path) -> String {
    hs_core::paths::host_key(&plain(path))
}

fn touch(recent: &mut Vec<RecentProject>, file: &Path, name: &str, mapset_dir: &Path, at: u64) {
    let key = path_key(file);
    recent.retain(|r| path_key(&r.file) != key);
    recent.insert(
        0,
        RecentProject {
            file: file.to_path_buf(),
            name: name.to_owned(),
            mapset_dir: mapset_dir.to_path_buf(),
            opened_at: at,
        },
    );
    recent.truncate(MAX_RECENT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_moves_to_front_and_caps_length() {
        let mut recent = Vec::new();
        for i in 0..20 {
            touch(
                &mut recent,
                Path::new(&format!("p{i}/project.json")),
                "n",
                Path::new("m"),
                i,
            );
        }
        assert_eq!(recent.len(), MAX_RECENT);
        assert_eq!(recent[0].file, Path::new("p19/project.json"));
        touch(
            &mut recent,
            Path::new("p15/project.json"),
            "renamed",
            Path::new("m"),
            99,
        );
        assert_eq!(recent.len(), MAX_RECENT);
        assert_eq!(recent[0].name, "renamed");
        assert_eq!(
            recent
                .iter()
                .filter(|r| r.file == Path::new("p15/project.json"))
                .count(),
            1
        );
    }

    #[test]
    fn verbatim_paths_dedupe_with_plain_ones() {
        assert_eq!(
            plain(Path::new(r"\\?\C:\a\project.json")),
            Path::new(r"C:\a\project.json")
        );
        assert_eq!(
            plain(Path::new(r"\\?\UNC\srv\share\p.json")),
            Path::new(r"\\srv\share\p.json")
        );
        // `UNC` in any case, which a Windows API may hand back.
        assert_eq!(
            plain(Path::new(r"\\?\unc\srv\share\p.json")),
            Path::new(r"\\srv\share\p.json")
        );
        assert_eq!(
            plain(Path::new(r"\\?\Unc\srv\share\p.json")),
            Path::new(r"\\srv\share\p.json")
        );
        assert_eq!(plain(Path::new("a/b.json")), Path::new("a/b.json"));
        assert_eq!(
            path_key(Path::new(r"\\?\unc\srv\share\p.json")),
            path_key(Path::new(r"\\srv\share\p.json"))
        );
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::load(Some(dir.path().join("settings.json")));
        settings.touch_recent(Path::new(r"C:\a\project.json"), "A", Path::new("m"));
        settings.touch_recent(
            Path::new(r"\\?\C:\a\project.json"),
            "A",
            Path::new(r"\\?\C:\m"),
        );
        assert_eq!(settings.value.recent.len(), 1);
        assert_eq!(settings.value.recent[0].mapset_dir, Path::new(r"C:\m"));
        settings
            .forget_recent(Path::new(r"\\?\C:\a\project.json"))
            .unwrap();
        assert!(settings.value.recent.is_empty());
    }

    #[test]
    fn library_recent_keeps_library_files_only_and_favourites_toggle() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut settings = Settings::load(Some(path.clone()));
        let library = dir.path().join("Samples");
        settings.add_library(&library).unwrap();
        // D-198: a file from elsewhere doesn't push library samples off Recent.
        settings.touch_library_recent(&dir.path().join("Downloads").join("kick.wav"));
        assert!(settings.value.library_recent.is_empty());
        for n in 0..MAX_LIBRARY_RECENT + 5 {
            settings.touch_library_recent(&library.join(format!("{n}.wav")));
        }
        assert_eq!(settings.value.library_recent.len(), MAX_LIBRARY_RECENT);
        settings.touch_library_recent(&library.join("10.wav"));
        assert_eq!(settings.value.library_recent[0], library.join("10.wav"));
        assert_eq!(
            settings
                .value
                .library_recent
                .iter()
                .filter(|p| p.ends_with("10.wav"))
                .count(),
            1
        );
        settings
            .forget_library_recent(Some(&library.join("10.wav")))
            .unwrap();
        assert!(
            !settings
                .value
                .library_recent
                .contains(&library.join("10.wav"))
        );
        settings.forget_library_recent(None).unwrap();
        assert!(settings.value.library_recent.is_empty());

        let pack = library.join("Pack");
        settings.toggle_library_favourite(&pack).unwrap();
        settings
            .toggle_library_favourite(&library.join("a.wav"))
            .unwrap();
        assert_eq!(
            settings.value.library_favourites,
            [pack.clone(), library.join("a.wav")]
        );
        settings.toggle_library_favourite(&pack).unwrap();
        assert_eq!(settings.value.library_favourites, [library.join("a.wav")]);
        let back = Settings::load(Some(path));
        assert_eq!(back.value.library_favourites, [library.join("a.wav")]);
    }

    #[test]
    fn settings_round_trip_through_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("settings.json");
        let mut settings = Settings::load(Some(path.clone()));
        assert!(settings.warning.is_none());
        settings
            .set_skin_dir(Some("C:/skins/default".into()))
            .unwrap();
        settings.touch_recent(Path::new("a/project.json"), "A", Path::new("songs/a"));
        settings.set_ui_scale(Some(1.25)).unwrap();
        assert!(!settings.value.plain_click_adds_volume());
        settings.set_plain_click_volume(true).unwrap();
        assert!(!settings.value.locks_overview_playhead());
        settings.set_overview_lock_playhead(true).unwrap();
        settings
            .set_separation_model(Some(r"\\?\C:\models\drums.onnx".into()))
            .unwrap();
        assert_eq!(
            settings.value.separation_model.as_deref(),
            Some(Path::new(r"C:\models\drums.onnx"))
        );
        let back = Settings::load(Some(path));
        assert_eq!(back.value, settings.value);
        assert_eq!(back.value.ui_scale, Some(1.25));
        assert!(back.value.plain_click_adds_volume());
        assert!(back.value.locks_overview_playhead());
    }

    #[test]
    fn levels_keep_volumes_but_not_mutes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut settings = Settings::load(Some(path.clone()));
        let levels = Levels {
            master: 0.5,
            music: 0.25,
            effects: 0.8,
            music_muted: true,
            hits_muted: true,
        };
        settings.set_levels(levels).unwrap();
        assert_eq!(settings.value.levels, levels);
        let back = Settings::load(Some(path)).value.levels;
        assert_eq!((back.master, back.music, back.effects), (0.5, 0.25, 0.8));
        assert!(
            !back.music_muted && !back.hits_muted,
            "the app never opens muted"
        );
    }

    #[test]
    fn level_gains_multiply_by_master_and_hit_mute_keeps_auditions() {
        let levels = Levels {
            master: 0.5,
            music: 0.5,
            effects: 0.8,
            ..Levels::default()
        };
        assert_eq!(levels.gains(), (0.25, 0.4, 0.4));
        let muted = Levels {
            hits_muted: true,
            music_muted: true,
            ..levels
        };
        assert_eq!(muted.gains(), (0.0, 0.0, 0.4));
        let old: AppSettings = serde_json::from_str(r#"{"recent":[]}"#).unwrap();
        assert_eq!(old.levels, Levels::default());
    }

    #[test]
    fn default_ui_scale_is_not_stored() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::load(Some(dir.path().join("settings.json")));
        settings.set_ui_scale(Some(1.0)).unwrap();
        assert_eq!(settings.value.ui_scale, None);
        settings.set_ui_scale(Some(9.0)).unwrap();
        assert_eq!(settings.value.ui_scale, Some(3.0));
    }

    #[test]
    fn language_round_trips_and_is_omitted_when_following_windows() {
        let json = serde_json::to_string(&AppSettings::default()).unwrap();
        assert!(!json.contains("language"), "None is not stored: {json}");
        let chosen = AppSettings {
            language: Some("ja".into()),
            ..AppSettings::default()
        };
        let json = serde_json::to_string(&chosen).unwrap();
        assert!(json.contains(r#""language":"ja""#), "{json}");
        let back: AppSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.language.as_deref(), Some("ja"));
        let old: AppSettings = serde_json::from_str(r#"{"recent":[]}"#).unwrap();
        assert_eq!(old.language, None);

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(peek_language(&path), None, "no file yet");
        let mut settings = Settings::load(Some(path.clone()));
        settings.set_language(Some(" zh-CN ".into())).unwrap();
        assert_eq!(
            Settings::load(Some(path.clone())).value.language.as_deref(),
            Some("zh-CN")
        );
        assert_eq!(peek_language(&path).as_deref(), Some("zh-CN"));
        settings.set_language(Some(String::new())).unwrap();
        assert_eq!(settings.value.language, None);
        assert_eq!(peek_language(&path), None);
        std::fs::write(&path, r#"{"language":" ja "}"#).unwrap();
        assert_eq!(
            peek_language(&path).as_deref(),
            Some("ja"),
            "trimmed like a save"
        );
        std::fs::write(&path, r#"{"language":"  "}"#).unwrap();
        assert_eq!(peek_language(&path), None);
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(peek_language(&path), None);
        assert!(
            !path.with_extension("json.bak").exists(),
            "peeking has no side effects"
        );
    }

    #[test]
    fn corrupt_settings_reset_with_warning() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ not json").unwrap();
        let settings = Settings::load(Some(path));
        assert!(settings.warning.is_some());
        assert_eq!(settings.value, AppSettings::default());
    }

    #[test]
    fn keybinds_round_trip_through_settings_json() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut settings = Settings::load(Some(path.clone()));
        let keybinds = BTreeMap::from([
            ("save".to_owned(), vec!["Ctrl+S".to_owned()]),
            ("open_project".to_owned(), vec!["Cmd+O".to_owned()]),
            (
                "delete_selection".to_owned(),
                vec!["Backspace".to_owned(), "Delete".to_owned()],
            ),
            ("help".to_owned(), Vec::new()),
        ]);
        settings.set_keybinds(keybinds.clone()).unwrap();
        let reloaded = Settings::load(Some(path));
        assert_eq!(reloaded.value.keybinds, keybinds);
    }
}
