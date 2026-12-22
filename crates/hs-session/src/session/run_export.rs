//! Planning and running an export, and restoring a backup (D-149).

use super::{Session, err};
use crate::Notice;
use crate::mapset::Mapset;
use hs_export::{ExportPlan, ExportReport};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
pub struct CompletedExport {
    pub report: ExportReport,
    pub warning: Option<Notice>,
}

impl Session {
    pub fn plan_export(&mut self) -> &ExportPlan {
        self.clear_library();
        self.playback.clear_samples();
        let root = self.root().to_path_buf();
        let plan = hs_export::export::plan(&self.project, &root, &mut self.library);
        self.pending_export.insert(plan)
    }

    pub fn pending_export(&self) -> Result<&ExportPlan, String> {
        self.pending_export
            .as_ref()
            .ok_or_else(|| "The export preview is out of date. Generate it again.".into())
    }

    pub fn export(&mut self) -> Result<CompletedExport, String> {
        self.pending_export()?;
        self.save()?;
        let plan = self
            .pending_export
            .take()
            .ok_or("The export preview is out of date. Generate it again.")?;
        let report = hs_export::execute(&plan, self.root()).map_err(err)?;
        let schema_changed =
            plan.mode == hs_core::project::WriteMode::Direct && self.project.schema != plan.schema;
        let warning = if schema_changed {
            self.project.schema = plan.schema;
            self.save()
                .err()
                .map(|detail| Notice::SchemaNotSaved { detail })
        } else {
            None
        };
        Ok(CompletedExport { report, warning })
    }

    /// Direct-export backups stored in `<project>/backups/`, newest first (D-149).
    pub fn backups(&self) -> Vec<hs_export::BackupEntry> {
        hs_export::list_backups(self.root())
    }

    /// Restores one backup into the mapset and reloads the mapset state (D-149).
    pub fn restore_backup(&mut self, backup_id: &str) -> Result<hs_export::RestoreReport, String> {
        let report = hs_export::restore_backup(self.root(), &self.project.mapset_dir, backup_id)
            .map_err(err)?;
        self.refresh()?;
        Ok(report)
    }
}

/// Reads a mapset that has at least one standard or catch difficulty to hitsound.
pub(super) fn read_targets(dir: &Path) -> Result<Mapset, String> {
    let mapset = Mapset::read(dir)?;
    if mapset.reference().is_none() {
        return Err(format!(
            "No readable standard or catch difficulties were found in {}. {}",
            dir.display(),
            mapset
                .warnings
                .iter()
                .map(Notice::to_string)
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    Ok(mapset)
}

pub(super) fn same_contents(a: &Path, b: &Path) -> bool {
    crate::library_folders::same_bytes(a, b).unwrap_or(false)
}
