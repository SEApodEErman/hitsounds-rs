//! The timeline's rows from the top: one per channel at its own height (D-176), a header
//! above each group's members, whose rows a folded group hides (D-177), then the *Add
//! channel* row. The rack and the lanes both lay out from here, so they always line up.

use crate::theme as t;
use hs_core::{ChannelId, GroupId, Project};

/// What a row holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    /// The header of a group, above its members (D-177).
    Group(GroupId),
    /// The channel at this index of the priority order (D-09).
    Channel(usize),
    /// The *Add channel* row under the last channel.
    Add,
}

/// One row: what it holds, where it starts below the first row's top, and its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Row {
    pub slot: Slot,
    pub top: f32,
    pub height: f32,
}

impl Row {
    pub fn bottom(self) -> f32 {
        self.top + self.height
    }
}

/// The rows of one frame, built from the project and any row being resized.
#[derive(Clone, Debug, Default)]
pub(crate) struct Rows {
    rows: Vec<Row>,
    /// Channel index to its row.
    of_channel: Vec<Option<usize>>,
}

/// The height a channel's row is drawn at (D-176): its own, or the default row.
pub(crate) fn channel_height(height: Option<u16>) -> f32 {
    height.map_or(t::ROW_HEIGHT, f32::from)
}

impl Rows {
    /// `resizing` is a row being dragged to a new height, which shows before the edit
    /// that sets it is sent.
    pub fn new(project: &Project, resizing: Option<(ChannelId, f32)>) -> Self {
        let mut rows = Vec::with_capacity(project.channels.len() + 1);
        let mut of_channel = Vec::with_capacity(project.channels.len());
        let mut top = 0.0;
        for (index, channel) in project.channels.iter().enumerate() {
            let group = channel.group.and_then(|g| project.group(g));
            if let Some(group) = group
                && (index == 0 || project.channels[index - 1].group != Some(group.id))
            {
                rows.push(Row {
                    slot: Slot::Group(group.id),
                    top,
                    height: t::GROUP_ROW_HEIGHT,
                });
                top += t::GROUP_ROW_HEIGHT;
            }
            if group.is_some_and(|g| g.folded) {
                of_channel.push(None);
                continue;
            }
            let height = match resizing {
                Some((id, height)) if id == channel.id => height,
                _ => channel_height(channel.row_height),
            };
            of_channel.push(Some(rows.len()));
            rows.push(Row {
                slot: Slot::Channel(index),
                top,
                height,
            });
            top += height;
        }
        rows.push(Row {
            slot: Slot::Add,
            top,
            height: t::ROW_HEIGHT,
        });
        Self { rows, of_channel }
    }

    /// Every row from the top, ending with the *Add channel* row.
    #[cfg(test)]
    pub fn all(&self) -> &[Row] {
        &self.rows
    }

    /// The height of every row together.
    pub fn total(&self) -> f32 {
        self.rows.last().map_or(0.0, |row| row.bottom())
    }

    /// The row of the channel at `index` of the priority order.
    pub fn channel(&self, index: usize) -> Option<Row> {
        Some(self.rows[(*self.of_channel.get(index)?)?])
    }

    /// The first and last channels shown: a folded group's members aren't (D-177).
    pub fn shown_ends(&self) -> Option<(usize, usize)> {
        let mut shown = (0..self.of_channel.len()).filter(|&i| self.of_channel[i].is_some());
        let first = shown.next()?;
        Some((first, shown.next_back().unwrap_or(first)))
    }

    /// How many channels the layout was built from.
    pub fn channels(&self) -> usize {
        self.of_channel.len()
    }

    /// The *Add channel* row.
    pub fn add(&self) -> Option<Row> {
        self.rows
            .last()
            .copied()
            .filter(|row| row.slot == Slot::Add)
    }

    /// The row under `offset` points below the first row's top.
    pub fn at(&self, offset: f32) -> Option<Row> {
        if offset < 0.0 {
            return None;
        }
        let i = self.rows.partition_point(|row| row.bottom() <= offset);
        self.rows.get(i).copied()
    }

    /// The rows that reach into `from..until` points below the first row's top.
    pub fn within(&self, from: f32, until: f32) -> &[Row] {
        let start = self.rows.partition_point(|row| row.bottom() <= from);
        let end = self.rows.partition_point(|row| row.top < until);
        &self.rows[start..end.max(start)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hs_core::Channel;
    use osu_format::{Hitsound, SampleSet};

    fn project(heights: &[Option<u16>]) -> Project {
        let mut p = Project::new("t", "m");
        for &h in heights {
            let mut c = Channel::new(0, "c", SampleSet::Soft, Hitsound::Normal);
            c.row_height = h;
            p.add_channel(c);
        }
        p
    }

    #[test]
    fn rows_stack_at_their_own_heights() {
        let p = project(&[None, Some(60), None]);
        let rows = Rows::new(&p, None);
        let tops: Vec<(Slot, f32, f32)> = rows
            .all()
            .iter()
            .map(|r| (r.slot, r.top, r.height))
            .collect();
        assert_eq!(
            tops,
            vec![
                (Slot::Channel(0), 0.0, 30.0),
                (Slot::Channel(1), 30.0, 60.0),
                (Slot::Channel(2), 90.0, 30.0),
                (Slot::Add, 120.0, 30.0),
            ]
        );
        assert_eq!(rows.total(), 150.0);
        assert_eq!(rows.at(29.9).map(|r| r.slot), Some(Slot::Channel(0)));
        assert_eq!(rows.at(30.0).map(|r| r.slot), Some(Slot::Channel(1)));
        assert_eq!(rows.at(89.0).map(|r| r.slot), Some(Slot::Channel(1)));
        assert_eq!(rows.at(125.0).map(|r| r.slot), Some(Slot::Add));
        assert_eq!(rows.at(150.0), None);
        assert_eq!(rows.at(-1.0), None);
        let seen: Vec<Slot> = rows.within(35.0, 95.0).iter().map(|r| r.slot).collect();
        assert_eq!(seen, vec![Slot::Channel(1), Slot::Channel(2)]);
    }

    #[test]
    fn a_group_has_a_header_and_folding_hides_its_members() {
        let mut p = project(&[None, None, None, None]);
        let members = vec![p.channels[1].id, p.channels[2].id];
        p.apply(&hs_core::Edit::AddGroup {
            name: "G".into(),
            channels: members,
        })
        .unwrap();
        let g = t::GROUP_ROW_HEIGHT;
        let slots = |p: &Project| -> Vec<(Slot, f32)> {
            Rows::new(p, None)
                .all()
                .iter()
                .map(|r| (r.slot, r.top))
                .collect()
        };
        assert_eq!(
            slots(&p),
            vec![
                (Slot::Channel(0), 0.0),
                (Slot::Group(1), 30.0),
                (Slot::Channel(1), 30.0 + g),
                (Slot::Channel(2), 60.0 + g),
                (Slot::Channel(3), 90.0 + g),
                (Slot::Add, 120.0 + g),
            ]
        );
        p.apply(&hs_core::Edit::FoldGroup {
            id: 1,
            folded: true,
        })
        .unwrap();
        assert_eq!(
            slots(&p),
            vec![
                (Slot::Channel(0), 0.0),
                (Slot::Group(1), 30.0),
                (Slot::Channel(3), 30.0 + g),
                (Slot::Add, 60.0 + g),
            ]
        );
        let rows = Rows::new(&p, None);
        assert_eq!(rows.channel(1), None);
        assert_eq!(rows.channel(3).unwrap().top, 30.0 + g);
        assert_eq!(rows.shown_ends(), Some((0, 3)));
        // A folded group at the bottom: a drag past the lanes goes to the last one shown.
        p.apply(&hs_core::Edit::AddGroup {
            name: "H".into(),
            channels: vec![p.channels[3].id],
        })
        .unwrap();
        let last = p.groups.iter().map(|g| g.id).max().unwrap();
        p.apply(&hs_core::Edit::FoldGroup {
            id: last,
            folded: true,
        })
        .unwrap();
        assert_eq!(Rows::new(&p, None).shown_ends(), Some((0, 0)));
    }

    #[test]
    fn a_row_being_resized_shows_its_draft_height() {
        let p = project(&[None, None]);
        let id = p.channels[0].id;
        let rows = Rows::new(&p, Some((id, 48.0)));
        assert_eq!(rows.channel(0).unwrap().height, 48.0);
        assert_eq!(rows.channel(1).unwrap().top, 48.0);
    }
}
