//! MIDI files that stay linked and are offered for reload when they change (D-104).

use super::{Session, open::resolved};
use crate::Notice;
use crate::midi_import::{ColourFor, PendingImport};
use crate::separation;
use hs_core::Edit;
use hs_core::paths::untrusted_message;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What reloading one linked MIDI file does or did (keysounds.md §12.12), for the toast.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LinkReport {
    pub index: usize,
    /// The file's name.
    pub name: String,
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    /// Items the file changed that the user had changed too, left alone.
    pub kept: usize,
    /// Items for deleted channels, skipped.
    pub missing: usize,
    /// Sources the link has no mapping for, such as a new drum key.
    pub new_sources: usize,
}

/// How long to wait before watching a linked file's folder is tried again.
const FIRST_RETRY: Duration = Duration::from_secs(2);
/// The longest that wait gets, for a folder that stays away.
const LAST_RETRY: Duration = Duration::from_secs(60);

/// The watcher on the folders of the linked MIDI files (D-104).
#[derive(Default)]
pub(super) struct LinkWatch {
    /// Held to keep watching: dropping it stops.
    _watcher: Option<RecommendedWatcher>,
    /// The files it was set up for.
    paths: Vec<PathBuf>,
    /// Set while a folder couldn't be watched, such as one on a drive that is away.
    retry: Option<Retry>,
}

/// When to try a folder again. Links are looked at after every edit, and setting up a
/// watcher starts a thread, so each failure in a row doubles the wait.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Retry {
    at: Instant,
    wait: Duration,
}

/// A link's file run through the stored import: its hash, the reload, and what it
/// produces now.
struct LinkRun {
    sha256: String,
    plan: hs_core::midi::ReloadPlan,
    produced: Vec<hs_core::midi::Produced>,
    new_sources: usize,
}

impl Session {
    /// Where a link's file is: its stored path, under the project folder when relative.
    pub fn link_path(&self, link: &hs_core::midi::MidiLink) -> PathBuf {
        if link.path.is_absolute() {
            link.path.clone()
        } else {
            hs_core::paths::join_stored(self.root(), &link.path)
        }
    }

    /// The bytes of a link's file, unless it is on a network server the user hasn't
    /// chosen (D-127).
    fn read_link(&self, path: &Path, name: &str) -> Result<Vec<u8>, String> {
        if !self.trust.allows(path) {
            return Err(untrusted_message(path));
        }
        std::fs::read(path).map_err(|e| format!("{name} can't be read: {e}"))
    }

    /// How a link stores `path`: relative to the project folder when inside it, else
    /// absolute, as `mapset_dir` is (keysounds.md §12.12).
    pub(super) fn link_store_path(&self, path: &Path) -> PathBuf {
        path.strip_prefix(self.root())
            .map_or_else(|_| path.to_path_buf(), Path::to_path_buf)
    }

    /// Watches the folders of the linked files, and calls the change callback with the
    /// file's path when one of them changes (D-104). Rebuilt only when the links do, or
    /// when a folder that couldn't be watched is due another try.
    pub(super) fn watch_links(&mut self) {
        self.watch_links_at(Instant::now());
    }

    fn watch_links_at(&mut self, now: Instant) {
        let paths: Vec<PathBuf> = self
            .project
            .midi_links
            .iter()
            .map(|l| self.link_path(l))
            .filter(|p| self.trust.allows(p))
            .collect();
        let same = paths == self.link_watch.paths;
        let retry = self.link_watch.retry.filter(|_| same);
        if same && retry.is_none_or(|r| now < r.at) {
            return;
        }
        // The old watcher goes before the new one starts.
        self.link_watch = LinkWatch::default();
        if paths.is_empty() {
            return;
        }
        let on_change = Arc::clone(&self.on_change);
        // Windows paths compare without case, slash style, or verbatim prefix (D-165).
        let key = |p: &Path| hs_core::paths::host_key(p);
        // macOS FSEvents reports the resolved path (`/private/var/…` for `/var/…`), so a
        // link is matched by its resolved path as well as by the one it is stored with
        // (the folder is watched under the stored path, which a Windows junction keeps).
        let wanted: Vec<String> = paths
            .iter()
            .flat_map(|p| [Some(key(p)), resolved(p).map(|c| key(&c))])
            .flatten()
            .collect();
        let fallback_path = paths[0].clone();
        let mut all_watched = true;
        let watch = notify::recommended_watcher(move |event: notify::Result<Event>| {
            let Ok(event) = event else { return };
            if matches!(event.kind, EventKind::Access(_)) {
                return;
            }
            if event.need_rescan() {
                on_change(&fallback_path);
                return;
            }
            if let Some(path) = event.paths.iter().find(|p| wanted.contains(&key(p))) {
                on_change(path);
            }
        })
        .map(|mut watcher| {
            let mut dirs: Vec<&Path> = paths.iter().filter_map(|p| p.parent()).collect();
            dirs.sort();
            dirs.dedup();
            for dir in dirs {
                // A missing folder is reported by the next check, and tried again later.
                if watcher.watch(dir, RecursiveMode::NonRecursive).is_err() {
                    all_watched = false;
                }
            }
            watcher
        });
        let watcher = watch.ok();
        let wait = retry.map_or(FIRST_RETRY, |r| (r.wait * 2).min(LAST_RETRY));
        self.link_watch = LinkWatch {
            retry: (watcher.is_none() || !all_watched).then_some(Retry {
                at: now + wait,
                wait,
            }),
            _watcher: watcher,
            paths,
        };
    }

    fn link_name(&self, index: usize) -> String {
        self.project
            .midi_links
            .get(index)
            .and_then(|l| l.path.file_name())
            .map_or_else(
                || "The MIDI file".into(),
                |n| n.to_string_lossy().into_owned(),
            )
    }

    /// Runs link `index`'s file through its stored settings and mapping, and works
    /// out what a reload changes (keysounds.md §12.12).
    fn run_link(&self, index: usize) -> Result<LinkRun, String> {
        use hs_core::midi::{self, Dest, Midi, Produced, Target};
        let link = self
            .project
            .midi_links
            .get(index)
            .ok_or("This MIDI link no longer exists.")?;
        let path = self.link_path(link);
        let name = self.link_name(index);
        let bytes = self.read_link(&path, &name)?;
        let sha256 = separation::sha256_bytes(&bytes);
        let midi = hs_audio::catch_panic::catch(&name, || Midi::parse(&bytes))?
            .map_err(|e| format!("{name}: {e}"))?;
        let mapping: std::collections::BTreeMap<_, _> = link
            .mapping
            .iter()
            .map(|m| {
                let target = match m.target {
                    Some(id) if self.project.channel(id).is_some() => Target::Channel(id),
                    _ => Target::Skip,
                };
                (m.source, target)
            })
            .collect();
        let new_sources = midi
            .sources(&link.settings.drum_tracks)
            .iter()
            .filter(|row| !mapping.contains_key(&row.key))
            .count();
        let priority: Vec<Dest> = self
            .project
            .channels
            .iter()
            .map(|c| Dest::Channel(c.id))
            .collect();
        let length = self.playback.length_ms();
        let song = if length > 0.0 { length } else { f64::MAX };
        let out = midi::import(
            &midi,
            &link.settings,
            &mapping,
            &priority,
            &self.base_redlines(),
            song,
        )
        .map_err(|e| format!("{name}: {e}"))?;
        let produced: Vec<Produced> = out
            .items
            .iter()
            .filter_map(|item| match item.dest {
                Dest::Channel(id) => Some(match item.note {
                    Some(note) => Produced::from_note(id, &note),
                    None => Produced::Hit(id, item.time),
                }),
                Dest::New(_) => None,
            })
            .collect();
        let plan = midi::reload(&self.project, &link.produced, &produced);
        Ok(LinkRun {
            sha256,
            plan,
            produced,
            new_sources,
        })
    }

    fn report(&self, index: usize, run: &LinkRun) -> LinkReport {
        LinkReport {
            index,
            name: self.link_name(index),
            added: run.plan.added,
            removed: run.plan.removed,
            changed: run.plan.changed,
            kept: run.plan.kept,
            missing: run.plan.missing,
            new_sources: run.new_sources,
        }
    }

    /// Looks at every linked file and reports those that changed since they were last
    /// imported (keysounds.md §12.12). A file whose hash is unchanged is ignored; one
    /// that is gone or doesn't parse leaves a warning and is tried again on its next
    /// change.
    pub fn check_links(&mut self) -> Vec<LinkReport> {
        let mut changed = Vec::new();
        for index in 0..self.project.midi_links.len() {
            let link = &self.project.midi_links[index];
            let path = self.link_path(link);
            if !self.trust.allows(&path) {
                self.link_warnings.insert(
                    index,
                    Notice::UntrustedLink {
                        path: path.display().to_string(),
                    },
                );
                continue;
            }
            let sha = match std::fs::read(&path) {
                Ok(bytes) => separation::sha256_bytes(&bytes),
                Err(_) => {
                    let name = self.link_name(index);
                    self.link_warnings
                        .insert(index, Notice::LinkMissing { name });
                    continue;
                }
            };
            if sha == link.sha256 {
                self.link_warnings.remove(&index);
                continue;
            }
            match self.run_link(index) {
                Ok(run) => {
                    self.link_warnings.remove(&index);
                    changed.push(self.report(index, &run));
                }
                Err(e) => {
                    self.link_warnings.insert(
                        index,
                        Notice::LinkFailed {
                            detail: e.to_string(),
                        },
                    );
                }
            }
        }
        changed
    }

    /// Reloads link `index` (keysounds.md §12.12): applies only what changed in its file,
    /// as one undo step with the updated link.
    pub fn reload_link(&mut self, index: usize) -> Result<LinkReport, String> {
        let run = self.run_link(index)?;
        let report = self.report(index, &run);
        let mut link = self.project.midi_links[index].clone();
        link.sha256 = run.sha256;
        link.produced = run.produced;
        let mut edits = run.plan.edits;
        edits.push(Edit::SetMidiLink {
            index: Some(index),
            link: Some(link),
        });
        self.edit(&Edit::Batch { edits })?;
        self.link_warnings.remove(&index);
        Ok(report)
    }

    /// Opens the import tab on link `index` with its stored settings (*Edit link
    /// settings*, and *Review* from the change toast). Applying it is a reload with the
    /// settings as they are then (keysounds.md §12.12).
    pub fn edit_link(&mut self, index: usize, colour: ColourFor) -> Result<(), String> {
        if self.hs_import.is_some() {
            return Err("Finish or cancel the hitsound import first.".into());
        }
        let link = self
            .project
            .midi_links
            .get(index)
            .ok_or("This MIDI link no longer exists.")?
            .clone();
        let path = self.link_path(&link);
        let name = self.link_name(index);
        let bytes = self.read_link(&path, &name)?;
        let sha256 = separation::sha256_bytes(&bytes);
        let mut pending = PendingImport::new(&path, &bytes, sha256, &self.project, None)?;
        pending.restore_link(&self.project, &link, index);
        self.import = Some(pending);
        self.import_colour = colour;
        self.sync_playback();
        Ok(())
    }

    /// Drops link `index`, keeping everything it imported (keysounds.md §12.12).
    pub fn unlink(&mut self, index: usize) -> Result<(), String> {
        self.edit(&Edit::SetMidiLink {
            index: Some(index),
            link: None,
        })?;
        self.link_warnings.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_folder_is_tried_less_and_less_often_until_it_is_back() {
        let root = tempfile::tempdir().unwrap();
        let mapset = root.path().join("mapset");
        std::fs::create_dir(&mapset).unwrap();
        std::fs::write(
            mapset.join("a.osu"),
            "osu file format v14\n\n[General]\nMode: 0\n\n[TimingPoints]\n0,500,4,2,0,70,1,0\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n",
        )
        .unwrap();
        let project = root.path().join("p");
        let mut session = Session::create(Arc::new(|_| {}), &mapset, &project, None).unwrap();
        let folder = root.path().join("away");
        session.project.midi_links.push(hs_core::midi::MidiLink {
            path: folder.join("song.mid"),
            sha256: String::new(),
            settings: hs_core::midi::ImportSettings::new(5.0),
            mapping: Vec::new(),
            produced: Vec::new(),
        });

        let start = Instant::now();
        session.watch_links_at(start);
        let mut retry = session.link_watch.retry.expect("the folder is missing");
        assert_eq!(retry.wait, FIRST_RETRY);
        for _ in 0..8 {
            // An edit in the meantime starts nothing.
            session.watch_links_at(retry.at - Duration::from_millis(1));
            assert_eq!(session.link_watch.retry, Some(retry));
            session.watch_links_at(retry.at);
            let next = session.link_watch.retry.expect("still missing");
            assert_eq!(next.wait, (retry.wait * 2).min(LAST_RETRY));
            assert_eq!(next.at, retry.at + next.wait);
            retry = next;
        }
        assert_eq!(retry.wait, LAST_RETRY);

        std::fs::create_dir(&folder).unwrap();
        session.watch_links_at(retry.at);
        assert_eq!(session.link_watch.retry, None);
        assert!(session.link_watch._watcher.is_some());

        // Another link is watched at once, whatever the last one was waiting for.
        std::fs::remove_dir(&folder).unwrap();
        session.project.midi_links[0].path = root.path().join("song.mid");
        session.watch_links_at(start);
        assert_eq!(session.link_watch.retry, None);
    }
}
