//! The hitsound import tab.

use super::{Outcome, Reply, active};
use crate::{i18n, theme, worker::state::State};
use hs_session::Session;
use std::path::PathBuf;

impl State {
    /// Opens the hitsound import tab on a difficulty, asking for it if need be (D-139).
    pub(super) fn start_hitsound_import(
        &mut self,
        slot: &mut Option<Session>,
        path: Option<PathBuf>,
    ) -> Reply {
        let start_dir = active(slot)?.project.mapset_dir.clone();
        let Some(path) = path.or_else(|| {
            self.dialog(&i18n::t("worker-dialog-hitsound-import"))
                .add_filter(i18n::t("worker-filter-osu"), &["osu"])
                .set_directory(&start_dir)
                .pick_file()
        }) else {
            return Ok(None);
        };
        let picked = self.picked.take();
        self.trust(picked, slot);
        // Validate and replace in one step so a bad .osu keeps any open import.
        active(slot)?.begin_hitsound_import(&path, theme::channel_default)?;
        Ok(None)
    }
}

/// Imports the pending hitsounds, and says what that made.
pub(super) fn commit_hitsounds(slot: &mut Option<Session>) -> Reply {
    let session = active(slot)?;
    let (inst_count, chan_count) = session.hs_import.as_ref().map_or((0, 0), |p| {
        let insts = p.plan.instruments.iter().filter(|i| !i.skipped).count();
        let new_total = p.new_ids(&session.project).len();
        (insts, new_total.saturating_sub(insts))
    });
    let added = session.commit_hitsound_import()?;
    let notice = if inst_count > 0 && chan_count > 0 {
        Some(i18n::tf(
            "worker-hs-imported-both",
            &[
                ("instruments", inst_count.into()),
                ("channels", chan_count.into()),
            ],
        ))
    } else if inst_count > 0 {
        Some(i18n::tf(
            "worker-hs-imported-instruments",
            &[("instruments", inst_count.into())],
        ))
    } else {
        None
    };
    Ok(Some(Outcome::SelectHits {
        hits: added,
        notice,
    }))
}
