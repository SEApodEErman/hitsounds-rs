//! Channel groups: named, foldable folders over a run of channels (D-177).
//!
//! A group never changes priority by itself. Priority is still the flat channel order
//! (D-09); a group only names a run of neighbouring channels in it, so its members are
//! always contiguous. Folding hides the members' rows in the editor and nothing else.

use crate::{Channel, ChannelId, Project};
use serde::{Deserialize, Serialize};

/// Stable identifier of a group; never reused within a project.
pub type GroupId = u32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelGroup {
    pub id: GroupId,
    pub name: String,
    /// The members' rows are hidden in the editor. Layout only, like a row's height.
    #[serde(default)]
    pub folded: bool,
}

impl Project {
    pub fn group(&self, id: GroupId) -> Option<&ChannelGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub fn group_mut(&mut self, id: GroupId) -> Option<&mut ChannelGroup> {
        self.groups.iter_mut().find(|g| g.id == id)
    }

    /// The members of a group as a range of the priority order; empty if it has none.
    pub fn group_run(&self, id: GroupId) -> std::ops::Range<usize> {
        let start = self.channels.iter().position(|c| c.group == Some(id));
        match start {
            Some(start) => {
                let len = self.channels[start..]
                    .iter()
                    .take_while(|c| c.group == Some(id))
                    .count();
                start..start + len
            }
            None => 0..0,
        }
    }

    /// Restores the group invariants after any change: a channel's group exists, each
    /// group's members are contiguous (gathered where the first of them is), a group
    /// with no members is gone, and `groups` lists groups top to bottom.
    pub fn tidy_groups(&mut self) {
        let known: std::collections::HashSet<GroupId> = self.groups.iter().map(|g| g.id).collect();
        for channel in &mut self.channels {
            if channel.group.is_some_and(|g| !known.contains(&g)) {
                channel.group = None;
            }
        }
        // Walk the order; the first member of a group brings every other member up
        // behind it, in their order.
        let mut placed: Vec<GroupId> = Vec::new();
        let mut order: Vec<Channel> = Vec::with_capacity(self.channels.len());
        let mut rest = std::mem::take(&mut self.channels);
        while !rest.is_empty() {
            let head = rest.remove(0);
            match head.group {
                Some(g) if !placed.contains(&g) => {
                    placed.push(g);
                    order.push(head);
                    let (members, others) = rest.into_iter().partition(|c| c.group == Some(g));
                    order.extend::<Vec<Channel>>(members);
                    rest = others;
                }
                _ => order.push(head),
            }
        }
        self.channels = order;
        self.groups.retain(|g| placed.contains(&g.id));
        self.groups
            .sort_by_key(|g| placed.iter().position(|&p| p == g.id));
        let last = self.groups.iter().map(|g| g.id).max().unwrap_or_default();
        self.next_group_id = self.next_group_id.max(last.saturating_add(1)).max(1);
    }

    /// The group a channel at `index` belongs to after it moved there (D-177): the group
    /// it sits strictly inside, else its own if a member is still next to it, else none.
    /// The group a channel would be in after [`crate::Edit::MoveChannel`] to `to`, as
    /// [`Project::settle_moved_channel`] decides it, without moving it: for the rack's
    /// drop hint (D-191).
    pub fn group_after_move(&self, id: ChannelId, to: usize) -> Option<GroupId> {
        let from = self.priority(id)?;
        let mut groups: Vec<Option<GroupId>> = self.channels.iter().map(|c| c.group).collect();
        let own = groups.remove(from);
        let at = to.min(groups.len());
        let above = at
            .checked_sub(1)
            .and_then(|i| groups.get(i).copied().flatten());
        let below = groups.get(at).copied().flatten();
        if above.is_some() && above == below {
            above
        } else if own.is_some() && (above == own || below == own) {
            own
        } else {
            None
        }
    }

    pub(crate) fn settle_moved_channel(&mut self, index: usize) {
        let group_at =
            |i: Option<usize>| i.and_then(|i| self.channels.get(i)).and_then(|c| c.group);
        let above = group_at(index.checked_sub(1));
        let below = group_at(Some(index + 1));
        let own = self.channels[index].group;
        self.channels[index].group = if above.is_some() && above == below {
            above
        } else if own.is_some() && (above == own || below == own) {
            own
        } else {
            None
        };
    }

    /// Makes a group of `channels`, gathered where the highest of them is.
    pub(crate) fn add_group(&mut self, name: &str, channels: &[ChannelId]) -> Option<GroupId> {
        if channels.is_empty() || channels.iter().any(|&id| self.channel(id).is_none()) {
            return None;
        }
        let id = self.next_group_id.max(1);
        self.next_group_id = id + 1;
        self.groups.push(ChannelGroup {
            id,
            name: name.to_string(),
            folded: false,
        });
        for channel in &mut self.channels {
            if channels.contains(&channel.id) {
                channel.group = Some(id);
            }
        }
        self.tidy_groups();
        Some(id)
    }

    /// Puts a channel in a group (at the end of its run) or takes it out (just below the
    /// run, so it doesn't land among the members).
    pub(crate) fn set_channel_group(&mut self, id: ChannelId, group: Option<GroupId>) {
        let Some(from) = self.priority(id) else {
            return;
        };
        let old = self.channels[from].group;
        if old == group {
            return;
        }
        let mut channel = self.channels.remove(from);
        channel.group = group;
        let to = match (group, old) {
            (Some(g), _) => {
                let run = self.group_run(g);
                if run.is_empty() {
                    from.min(self.channels.len())
                } else {
                    run.end
                }
            }
            (None, Some(g)) => {
                let run = self.group_run(g);
                if run.is_empty() { from } else { run.end }
            }
            (None, None) => from,
        };
        self.channels.insert(to.min(self.channels.len()), channel);
        self.tidy_groups();
    }

    /// Moves a group's whole run so it starts at `to` of the order without its members.
    /// A spot inside another group's run moves to that run's end, so groups never split.
    pub(crate) fn move_group(&mut self, id: GroupId, to: usize) {
        let run = self.group_run(id);
        if run.is_empty() {
            return;
        }
        let members: Vec<Channel> = self.channels.drain(run).collect();
        let mut to = to.min(self.channels.len());
        if to > 0
            && let Some(g) = self.channels.get(to).and_then(|c| c.group)
            && self.channels[to - 1].group == Some(g)
        {
            to = self.group_run(g).end;
        }
        for (k, channel) in members.into_iter().enumerate() {
            self.channels.insert(to + k, channel);
        }
        self.tidy_groups();
    }
}

#[cfg(test)]
mod tests {
    use crate::{Channel, Edit, EditError, Project};
    use osu_format::{Hitsound, SampleSet};

    /// Channels named `a`, `b`, ... in order.
    fn project(n: usize) -> Project {
        let mut p = Project::new("t", "m");
        for i in 0..n {
            let name = ((b'a' + i as u8) as char).to_string();
            p.add_channel(Channel::new(0, name, SampleSet::Soft, Hitsound::Normal));
        }
        p
    }

    fn names(p: &Project) -> String {
        p.channels
            .iter()
            .map(|c| match c.group {
                Some(g) => format!("{}{g}", c.name),
                None => c.name.clone(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn id(p: &Project, name: &str) -> u32 {
        p.channels.iter().find(|c| c.name == name).unwrap().id
    }

    #[test]
    fn a_new_group_gathers_its_channels_under_the_highest() {
        let mut p = project(5);
        let (b, d) = (id(&p, "b"), id(&p, "d"));
        p.apply(&Edit::AddGroup {
            name: "Drums".into(),
            channels: vec![d, b],
        })
        .unwrap();
        assert_eq!(names(&p), "a b1 d1 c e");
        assert_eq!(p.group(1).unwrap().name, "Drums");
        assert_eq!(p.group_run(1), 1..3);
        assert_eq!(
            p.apply(&Edit::AddGroup {
                name: "x".into(),
                channels: vec![]
            }),
            Err(EditError::EmptyGroup)
        );
    }

    /// D-191: the drop hint's guess is what the move then does, for every channel and
    /// every place, around two groups.
    #[test]
    fn group_after_move_predicts_the_move() {
        let mut p = project(6);
        for (name, members) in [("G", ["b", "c"]), ("H", ["e", "f"])] {
            let channels = members.iter().map(|n| id(&p, n)).collect();
            p.apply(&Edit::AddGroup {
                name: name.into(),
                channels,
            })
            .unwrap();
        }
        let ids: Vec<u32> = p.channels.iter().map(|c| c.id).collect();
        for &channel in &ids {
            for to in 0..=ids.len() {
                let guess = p.group_after_move(channel, to);
                let mut moved = p.clone();
                moved.apply(&Edit::MoveChannel { id: channel, to }).unwrap();
                assert_eq!(
                    guess,
                    moved.channel(channel).unwrap().group,
                    "channel {channel} to {to}"
                );
            }
        }
    }

    #[test]
    fn moving_a_channel_joins_the_group_it_lands_inside_and_leaves_one_it_left() {
        let mut p = project(5);
        let ids: Vec<u32> = ["b", "c", "d"].iter().map(|n| id(&p, n)).collect();
        p.apply(&Edit::AddGroup {
            name: "G".into(),
            channels: ids,
        })
        .unwrap();
        assert_eq!(names(&p), "a b1 c1 d1 e");
        // Into the middle of the run: joins.
        p.apply(&Edit::MoveChannel {
            id: id(&p, "e"),
            to: 2,
        })
        .unwrap();
        assert_eq!(names(&p), "a b1 e1 c1 d1");
        // To the run's edge, still next to a member: stays.
        p.apply(&Edit::MoveChannel {
            id: id(&p, "d"),
            to: 1,
        })
        .unwrap();
        assert_eq!(names(&p), "a d1 b1 e1 c1");
        // Away from every member: leaves.
        p.apply(&Edit::MoveChannel {
            id: id(&p, "d"),
            to: 0,
        })
        .unwrap();
        assert_eq!(names(&p), "d a b1 e1 c1");
        // Just above the run, from outside: stays out.
        p.apply(&Edit::MoveChannel {
            id: id(&p, "d"),
            to: 1,
        })
        .unwrap();
        assert_eq!(names(&p), "a d b1 e1 c1");
    }

    #[test]
    fn a_channel_joins_at_the_runs_end_and_leaves_below_it() {
        let mut p = project(4);
        p.apply(&Edit::AddGroup {
            name: "G".into(),
            channels: vec![id(&p, "b"), id(&p, "c")],
        })
        .unwrap();
        p.apply(&Edit::SetChannelGroup {
            channel: id(&p, "a"),
            group: Some(1),
        })
        .unwrap();
        assert_eq!(names(&p), "b1 c1 a1 d");
        p.apply(&Edit::SetChannelGroup {
            channel: id(&p, "b"),
            group: None,
        })
        .unwrap();
        assert_eq!(names(&p), "c1 a1 b d");
        assert_eq!(
            p.apply(&Edit::SetChannelGroup {
                channel: id(&p, "b"),
                group: Some(9)
            }),
            Err(EditError::NoGroup(9))
        );
    }

    #[test]
    fn a_group_moves_as_one_block_and_never_splits_another() {
        let mut p = project(6);
        p.apply(&Edit::AddGroup {
            name: "G".into(),
            channels: vec![id(&p, "a"), id(&p, "b")],
        })
        .unwrap();
        p.apply(&Edit::AddGroup {
            name: "H".into(),
            channels: vec![id(&p, "d"), id(&p, "e")],
        })
        .unwrap();
        assert_eq!(names(&p), "a1 b1 c d2 e2 f");
        // Without G the order is c d e f; spot 2 is inside H, so G goes after it.
        p.apply(&Edit::MoveGroup { id: 1, to: 2 }).unwrap();
        assert_eq!(names(&p), "c d2 e2 a1 b1 f");
        p.apply(&Edit::MoveGroup { id: 1, to: 0 }).unwrap();
        assert_eq!(names(&p), "a1 b1 c d2 e2 f");
        assert_eq!(
            p.groups.iter().map(|g| g.id).collect::<Vec<_>>(),
            vec![1, 2]
        );
    }

    #[test]
    fn ungrouping_keeps_the_order_and_an_emptied_group_goes() {
        let mut p = project(3);
        p.apply(&Edit::AddGroup {
            name: "G".into(),
            channels: vec![id(&p, "b")],
        })
        .unwrap();
        p.apply(&Edit::RemoveGroup { id: 1 }).unwrap();
        assert_eq!(names(&p), "a b c");
        assert!(p.groups.is_empty());
        p.apply(&Edit::AddGroup {
            name: "G".into(),
            channels: vec![id(&p, "c")],
        })
        .unwrap();
        assert_eq!(p.groups[0].id, 2, "ids are never reused");
        p.apply(&Edit::RemoveChannel { id: id(&p, "c") }).unwrap();
        assert!(p.groups.is_empty());
    }

    #[test]
    fn renaming_and_folding() {
        let mut p = project(2);
        p.apply(&Edit::AddGroup {
            name: "G".into(),
            channels: vec![id(&p, "a")],
        })
        .unwrap();
        p.apply(&Edit::RenameGroup {
            id: 1,
            name: "Drums".into(),
        })
        .unwrap();
        assert_eq!(p.group(1).unwrap().name, "Drums");
        assert!(
            Edit::RenameGroup {
                id: 1,
                name: "x".into()
            }
            .undoable()
        );
        let fold = Edit::FoldGroup {
            id: 1,
            folded: true,
        };
        assert!(!fold.undoable(), "folding is layout, like a row's height");
        p.apply(&fold).unwrap();
        assert!(p.group(1).unwrap().folded);
        assert_eq!(
            p.apply(&Edit::FoldGroup {
                id: 7,
                folded: true
            }),
            Err(EditError::NoGroup(7))
        );
    }

    #[test]
    fn a_hand_edited_file_is_tidied_on_load() {
        let mut p = project(4);
        p.apply(&Edit::AddGroup {
            name: "G".into(),
            channels: vec![id(&p, "a"), id(&p, "b")],
        })
        .unwrap();
        let mut json = serde_json::to_value(&p).unwrap();
        // Members split apart, a member of an unknown group, and a group with no members.
        json["channels"][1]["group"] = serde_json::Value::Null;
        json["channels"][3]["group"] = 1.into();
        json["channels"][2]["group"] = 42.into();
        json["groups"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"id": 5, "name": "empty"}));
        let loaded = Project::from_value(json).unwrap();
        assert_eq!(names(&loaded), "a1 d1 b c");
        assert_eq!(loaded.groups.len(), 1);
        assert_eq!(loaded.next_group_id, 2);
    }
}
