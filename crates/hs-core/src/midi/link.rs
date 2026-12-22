//! A MIDI file that stays linked to the project (D-104, keysounds.md §12.12), and the
//! reload rule: apply only what changed in the file, and leave alone what the user
//! changed in the app.

use super::{ImportSettings, Mapping};
use crate::{ChannelId, Edit, Ms, Note, NoteKey, Project};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// One linked file, stored in the project so undo covers it (keysounds.md §12.12,
/// keysounds.md §12.15).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MidiLink {
    /// Relative to the project folder when inside it, else absolute.
    pub path: PathBuf,
    /// SHA-256 of the file as last imported.
    pub sha256: String,
    #[serde(flatten)]
    pub settings: ImportSettings,
    pub mapping: Vec<Mapping>,
    /// What the last import or reload produced.
    #[serde(default)]
    pub produced: Vec<Produced>,
}

/// An imported item: `[channel, time]` for a hit, `[channel, time, key, length,
/// volume]` for a note (keysounds.md §12.15).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Produced {
    Hit(ChannelId, Ms),
    Note(ChannelId, Ms, u8, Ms, f32),
}

impl Produced {
    pub fn channel(self) -> ChannelId {
        match self {
            Self::Hit(c, _) | Self::Note(c, ..) => c,
        }
    }

    pub fn time(self) -> Ms {
        match self {
            Self::Hit(_, t) | Self::Note(_, t, ..) => t,
        }
    }

    /// Its identity: channel, time, and key for a note (keysounds.md §12.12).
    fn id(self) -> (ChannelId, Ms, Option<u8>) {
        match self {
            Self::Hit(c, t) => (c, t, None),
            Self::Note(c, t, k, ..) => (c, t, Some(k)),
        }
    }

    pub fn from_note(channel: ChannelId, note: &Note) -> Self {
        Self::Note(channel, note.time, note.key, note.length, note.volume)
    }

    fn note(self) -> Option<Note> {
        match self {
            Self::Note(_, time, key, length, volume) => Some(Note {
                time,
                key,
                length,
                volume,
            }),
            Self::Hit(..) => None,
        }
    }
}

/// What a reload changes, and what it counts for the toast (keysounds.md §12.12).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReloadPlan {
    pub edits: Vec<Edit>,
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    /// Items the file changed that the user had changed too, left alone.
    pub kept: usize,
    /// Items for channels that were deleted, skipped.
    pub missing: usize,
}

impl ReloadPlan {
    pub fn is_empty(&self) -> bool {
        self.edits.is_empty()
    }
}

fn same_volume(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.0005
}

/// The difference between what the file produced last time (`old`) and now (`new`),
/// applied to `project` on the base layer (keysounds.md §12.12):
/// - gone from the file: removed if the project still has it exactly as imported;
/// - new in the file: added unless something is already there;
/// - same identity with a changed length or volume: updated if the project still has
///   the old value;
/// - anything the user moved, deleted or changed is left alone, and items of deleted
///   channels are skipped.
pub fn reload(project: &Project, old: &[Produced], new: &[Produced]) -> ReloadPlan {
    let old: BTreeMap<_, Produced> = old.iter().map(|p| (p.id(), *p)).collect();
    let new: BTreeMap<_, Produced> = new.iter().map(|p| (p.id(), *p)).collect();
    let mut plan = ReloadPlan::default();
    let mut remove_hits = Vec::new();
    let mut add_hits = Vec::new();
    let mut remove_notes: BTreeMap<ChannelId, Vec<NoteKey>> = BTreeMap::new();
    let mut add_notes: BTreeMap<ChannelId, Vec<Note>> = BTreeMap::new();
    let mut resize: BTreeMap<ChannelId, Vec<(NoteKey, Ms)>> = BTreeMap::new();
    let mut volumes: BTreeMap<ChannelId, Vec<(NoteKey, f32)>> = BTreeMap::new();
    let ids: std::collections::BTreeSet<_> = old.keys().chain(new.keys()).copied().collect();
    for id in ids {
        let (was, now) = (old.get(&id).copied(), new.get(&id).copied());
        let Some(channel) = project.channel(id.0) else {
            if was != now {
                plan.missing += 1;
            }
            continue;
        };
        match (was, now) {
            (Some(Produced::Hit(c, t)), None) => {
                if channel.events.binary_search(&t).is_ok() {
                    remove_hits.push((c, t));
                    plan.removed += 1;
                }
            }
            (None, Some(Produced::Hit(c, t))) => {
                if channel.events.binary_search(&t).is_err() {
                    add_hits.push((c, t));
                    plan.added += 1;
                }
            }
            (Some(was @ Produced::Note(c, ..)), None) => {
                let note = was.note().expect("a note");
                match channel.note(note.id()) {
                    Some(current)
                        if current.length == note.length
                            && same_volume(current.volume, note.volume) =>
                    {
                        remove_notes.entry(c).or_default().push(note.id());
                        plan.removed += 1;
                    }
                    Some(_) => plan.kept += 1,
                    None => {}
                }
            }
            (None, Some(now @ Produced::Note(c, ..))) => {
                let note = now.note().expect("a note");
                if channel.note(note.id()).is_none() {
                    add_notes.entry(c).or_default().push(note);
                    plan.added += 1;
                }
            }
            (Some(was @ Produced::Note(c, ..)), Some(now @ Produced::Note(..))) => {
                let (was, now) = (was.note().expect("a note"), now.note().expect("a note"));
                if now.length == was.length && same_volume(now.volume, was.volume) {
                    continue;
                }
                match channel.note(was.id()) {
                    Some(current)
                        if current.length == was.length
                            && same_volume(current.volume, was.volume) =>
                    {
                        if now.length != was.length {
                            resize.entry(c).or_default().push((now.id(), now.length));
                        }
                        if !same_volume(now.volume, was.volume) {
                            volumes.entry(c).or_default().push((now.id(), now.volume));
                        }
                        plan.changed += 1;
                    }
                    Some(_) => plan.kept += 1,
                    None => {}
                }
            }
            _ => {}
        }
    }
    if !remove_hits.is_empty() {
        plan.edits.push(Edit::RemoveEvents {
            diff: None,
            events: remove_hits,
        });
    }
    for (channel, notes) in remove_notes {
        plan.edits.push(Edit::RemoveNotes { channel, notes });
    }
    if !add_hits.is_empty() {
        plan.edits.push(Edit::AddEvents {
            diff: None,
            events: add_hits,
        });
    }
    for (channel, notes) in add_notes {
        plan.edits.push(Edit::AddNotes { channel, notes });
    }
    for (channel, notes) in resize {
        plan.edits.push(Edit::ResizeNotes { channel, notes });
    }
    for (channel, notes) in volumes {
        plan.edits.push(Edit::SetNoteVolumes { channel, notes });
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Channel;
    use osu_format::{Hitsound, SampleSet};

    fn note(time: Ms, key: u8, length: Ms, volume: f32) -> Note {
        Note {
            time,
            key,
            length,
            volume,
        }
    }

    /// A kick channel (1) with hits at 1000 and 2000, and a piano (2) with two notes,
    /// all as the last import produced them.
    fn imported() -> (Project, Vec<Produced>) {
        let mut p = Project::new("Synthetic", "mapset");
        let mut kick = Channel::new(0, "Kick", SampleSet::Normal, Hitsound::Normal);
        kick.events = vec![1000, 2000];
        p.add_channel(kick);
        let mut piano = Channel::instrument(0, "Piano", None);
        piano.add_notes([note(1000, 60, 500, 0.8), note(2000, 62, 500, 0.8)]);
        p.add_channel(piano);
        let produced = vec![
            Produced::Hit(1, 1000),
            Produced::Hit(1, 2000),
            Produced::Note(2, 1000, 60, 500, 0.8),
            Produced::Note(2, 2000, 62, 500, 0.8),
        ];
        (p, produced)
    }

    fn apply(mut p: Project, plan: &ReloadPlan) -> Project {
        p.apply(&Edit::Batch {
            edits: plan.edits.clone(),
        })
        .unwrap();
        p
    }

    #[test]
    fn removed_added_and_changed_items_follow_the_file() {
        let (p, old) = imported();
        let new = vec![
            Produced::Hit(1, 1000),
            Produced::Hit(1, 3000),
            Produced::Note(2, 1000, 60, 750, 0.5),
        ];
        let plan = reload(&p, &old, &new);
        assert_eq!(
            (plan.added, plan.removed, plan.changed, plan.kept),
            (1, 2, 1, 0)
        );
        let p = apply(p, &plan);
        assert_eq!(p.channels[0].events, [1000, 3000]);
        assert_eq!(p.channels[1].notes, [note(1000, 60, 750, 0.5)]);
        assert_eq!(p.channels[1].events, [1000]);
    }

    #[test]
    fn what_the_user_moved_deleted_or_changed_is_left_alone() {
        let (mut p, old) = imported();
        // The user moved the 2000 note to 2500, deleted the 2000 hit, and turned the
        // 1000 note down.
        p.apply(&Edit::MoveNotes {
            channel: 2,
            notes: vec![(2000, 62)],
            delta: 500,
            keys: 0,
        })
        .unwrap();
        p.apply(&Edit::RemoveEvents {
            diff: None,
            events: vec![(1, 2000)],
        })
        .unwrap();
        p.apply(&Edit::SetNoteVolumes {
            channel: 2,
            notes: vec![((1000, 60), 0.3)],
        })
        .unwrap();
        // The file now changes the 1000 note and drops the 2000 one.
        let new = vec![
            Produced::Hit(1, 1000),
            Produced::Hit(1, 2000),
            Produced::Note(2, 1000, 60, 900, 0.8),
        ];
        let plan = reload(&p, &old, &new);
        assert_eq!(plan.kept, 1, "the turned-down note keeps the user's volume");
        let p = apply(p, &plan);
        assert_eq!(
            p.channels[0].events,
            [1000],
            "the deleted hit stays deleted"
        );
        assert_eq!(
            p.channels[1].notes,
            [note(1000, 60, 500, 0.3), note(2500, 62, 500, 0.8)],
            "the moved note stays where the user put it"
        );
    }

    #[test]
    fn a_note_moved_in_the_app_and_in_the_file_can_end_up_twice() {
        let (mut p, old) = imported();
        p.apply(&Edit::MoveNotes {
            channel: 2,
            notes: vec![(2000, 62)],
            delta: 100,
            keys: 0,
        })
        .unwrap();
        let mut new = old.clone();
        new[3] = Produced::Note(2, 2200, 62, 500, 0.8);
        let p = apply(p.clone(), &reload(&p, &old, &new));
        let times: Vec<Ms> = p.channels[1].notes.iter().map(|n| n.time).collect();
        assert_eq!(times, [1000, 2100, 2200]);
    }

    #[test]
    fn items_of_a_deleted_channel_are_skipped_and_nothing_changes_nothing() {
        let (mut p, old) = imported();
        assert!(reload(&p, &old, &old).is_empty());
        p.apply(&Edit::RemoveChannel { id: 1 }).unwrap();
        let mut new = old.clone();
        new.push(Produced::Hit(1, 4000));
        let plan = reload(&p, &old, &new);
        assert_eq!(plan.missing, 1);
        assert!(plan.is_empty());
    }

    #[test]
    fn produced_items_serialize_as_the_drafts_arrays() {
        let json = serde_json::to_string(&[
            Produced::Hit(1, 1000),
            Produced::Note(9, 1000, 60, 480, 0.8),
        ])
        .unwrap();
        assert_eq!(json, "[[1,1000],[9,1000,60,480,0.8]]");
        let back: Vec<Produced> = serde_json::from_str(&json).unwrap();
        assert_eq!(back[1], Produced::Note(9, 1000, 60, 480, 0.8));
    }

    #[test]
    fn links_live_in_the_project_file_and_one_edit_adds_replaces_or_removes_one() {
        let (mut p, produced) = imported();
        let link = MidiLink {
            path: "midi/drums.mid".into(),
            sha256: "ab".into(),
            settings: super::super::ImportSettings::new(15.0),
            mapping: vec![super::super::Mapping {
                source: super::super::SourceKey::Drum {
                    track: 1,
                    channel: 10,
                    key: 36,
                },
                target: Some(1),
            }],
            produced,
        };
        p.apply(&Edit::SetMidiLink {
            index: None,
            link: Some(link.clone()),
        })
        .unwrap();
        let json = serde_json::to_value(&p).unwrap();
        let stored = &json["midi_links"][0];
        assert_eq!(
            stored["timing"]["mode"], "absolute",
            "settings sit beside the path"
        );
        assert_eq!(stored["grouping_leniency_ms"], 15.0);
        assert_eq!(stored["mapping"][0]["target"], 1);
        let back: Project = serde_json::from_value(json).unwrap();
        assert_eq!(back.midi_links, std::slice::from_ref(&link));
        let renamed = MidiLink {
            sha256: "cd".into(),
            ..link
        };
        p.apply(&Edit::SetMidiLink {
            index: Some(0),
            link: Some(renamed),
        })
        .unwrap();
        assert_eq!(p.midi_links[0].sha256, "cd");
        p.apply(&Edit::SetMidiLink {
            index: Some(0),
            link: None,
        })
        .unwrap();
        assert!(p.midi_links.is_empty());
        assert_eq!(
            p.apply(&Edit::SetMidiLink {
                index: Some(0),
                link: None
            }),
            Err(crate::EditError::NoLink(0))
        );
        // A project without links writes no `midi_links` key.
        assert!(
            serde_json::to_value(&p)
                .unwrap()
                .get("midi_links")
                .is_none()
        );
    }
}
