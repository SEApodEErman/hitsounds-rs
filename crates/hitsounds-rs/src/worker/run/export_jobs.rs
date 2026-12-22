//! The export page's preview.

use super::{Outcome, Reply, active};
use crate::{
    export_view::{ExportRequest, ExportReview, LineDiff},
    i18n,
};
use hs_core::{DiffProps, Edit};
use hs_session::Session;

/// Takes the export page's choices, then plans the export for its preview.
pub(super) fn build_export(slot: &mut Option<Session>, request: ExportRequest) -> Reply {
    let session = active(slot)?;
    let mut export = request.settings;
    // Project settings owns these (D-78, D-142); the export page only shows them.
    export.default_hitnormal = session.project.export.default_hitnormal.clone();
    export.slider_samples = session.project.export.slider_samples.clone();
    let mut edits = vec![Edit::SetExport { export }];
    // D-94: the export view's include switches are the difficulties' own.
    for (file, enabled) in request.included {
        if let Some(profile) = session.project.diff(&file)
            && profile.enabled != enabled
        {
            let mut props = DiffProps::from(profile);
            props.enabled = enabled;
            edits.push(Edit::SetDiff { file, props });
        }
    }
    session.edit(&Edit::Batch { edits })?;
    Ok(Some(Outcome::ExportPreview(Box::new(ExportReview::new(
        session.plan_export(),
    )))))
}

/// Compares one difficulty of the planned export with the file on disk.
pub(super) fn read_diff(slot: &mut Option<Session>, file: String) -> Reply {
    let diff = active(slot)?
        .pending_export()?
        .diffs
        .iter()
        .find(|diff| diff.file == file)
        .ok_or_else(|| i18n::t("worker-diff-not-in-preview"))?;
    Ok(Some(Outcome::ExportDiff(LineDiff::new(diff))))
}
