//! Looping one pattern in the preview (D-206).

use super::{Session, err};
use hs_core::projection::Redline;
use hs_core::{DiffTimeline, Ms};

/// A pattern looping in preview (D-206).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PatternLoop {
    pub(super) pattern: hs_core::PatternId,
    /// Where the tempo was read, in song ms.
    pub(super) at_ms: f64,
    pub(super) beat_ms: f64,
    pub(super) length_ms: f64,
}

impl Session {
    /// Loops `pattern` in preview at the tempo of the red line at `bpm_at_ms` (the
    /// first red line, or 120 BPM, when there is none), through the same packing as
    /// an export (D-26, D-206): mute and solo, shaping, merges, *when stacked* rules and
    /// the default hitnormal all apply. The song pauses; [`Session::stop_pattern_loop`]
    /// or playing the song ends it.
    pub fn start_pattern_loop(
        &mut self,
        pattern: hs_core::PatternId,
        bpm_at_ms: f64,
    ) -> Result<(), String> {
        let resume = self.playback.clock().position_ms;
        let (hits, state) = self.pattern_loop_hits(pattern, bpm_at_ms)?;
        let export = self.shown().export.clone();
        self.playback
            .start_loop(hits, &mut self.library, &export, state.length_ms, resume)?;
        self.pattern_loop = Some(state);
        Ok(())
    }

    /// Ends a pattern loop and puts the song back where it was (D-206).
    pub fn stop_pattern_loop(&mut self) {
        self.pattern_loop = None;
        self.playback.stop_loop(true);
    }

    /// The pattern looping and the beat it is on, in `[0, beats)` (D-206).
    pub fn pattern_loop(&self) -> Option<(hs_core::PatternId, f64)> {
        let state = self.pattern_loop?;
        self.playback.loop_length_ms()?;
        let at = self
            .playback
            .clock()
            .position_ms
            .rem_euclid(state.length_ms);
        Some((state.pattern, at / state.beat_ms))
    }

    /// Lays a pattern loop again after an edit, or ends it when its pattern is gone.
    pub(super) fn refresh_pattern_loop(&mut self) {
        let Some(state) = self.pattern_loop else {
            return;
        };
        if self.playback.loop_length_ms().is_none() {
            self.pattern_loop = None;
            return;
        }
        match self.pattern_loop_hits(state.pattern, state.at_ms) {
            Ok((hits, fresh)) => {
                let export = self.shown().export.clone();
                if self
                    .playback
                    .refresh_loop(hits, &mut self.library, &export, fresh.length_ms)
                    .is_ok()
                {
                    self.pattern_loop = Some(fresh);
                }
            }
            Err(_) => self.stop_pattern_loop(),
        }
    }

    /// The tempo a pattern loop plays at: the red line at `at_ms`, else the first one,
    /// else 120 BPM, as one beat in ms.
    fn loop_beat_ms(&self, at_ms: f64) -> f64 {
        let lines = self.base_redlines();
        let pos = lines.partition_point(|r| r.time <= at_ms);
        lines
            .get(pos.saturating_sub(1))
            .map(|r| r.beat_length)
            .filter(|b| b.is_finite() && *b > 0.0)
            .unwrap_or(500.0)
    }

    /// The previewed hits of one pass of `pattern`, laid from 0 on a virtual project
    /// that holds only them (D-206), and the loop it makes.
    pub(super) fn pattern_loop_hits(
        &self,
        id: hs_core::PatternId,
        at_ms: f64,
    ) -> Result<(Vec<hs_export::PreviewHit>, PatternLoop), String> {
        let shown = self.shown();
        let pattern = shown
            .pattern(id)
            .ok_or("This pattern no longer exists.")?
            .clone();
        let beat_ms = self.loop_beat_ms(at_ms);
        let length_ms =
            f64::from(pattern.length) / f64::from(hs_core::pattern::TICKS_PER_BEAT) * beat_ms;
        let mut virtual_project = shown.clone();
        virtual_project.clips.clear();
        // The song's own curves are read at song times, which the loop doesn't have.
        virtual_project.volume = hs_core::VolumeEnvelope::default();
        for channel in &mut virtual_project.channels {
            channel.events.clear();
            channel.notes.clear();
            channel.level = hs_core::VolumeEnvelope::default();
        }
        let grid = hs_core::grid::BeatGrid::new(vec![Redline {
            time: 0.0,
            beat_length: beat_ms,
            meter: 4,
        }]);
        let end = length_ms.round() as Ms;
        for (channel, time) in pattern.lay(&virtual_project, 0, end, &grid) {
            if let Some(c) = virtual_project.channel_mut(channel) {
                c.add_event(time);
            }
        }
        // D-91: the base layer's hitnormals take the set the reference gives the song
        // where the loop's tempo was read.
        let sets = DiffTimeline {
            sample_sets: vec![(
                0.0,
                self.reference().map_or(osu_format::SampleSet::Auto, |d| {
                    d.timeline.point_set_at(at_ms.max(0.0) as Ms)
                }),
            )],
            ..DiffTimeline::default()
        };
        let hits = hs_export::preview_in_project(&virtual_project, None, Some(&sets), self.root())
            .map_err(err)?;
        Ok((
            hits,
            PatternLoop {
                pattern: id,
                at_ms,
                beat_ms,
                length_ms,
            },
        ))
    }
}
