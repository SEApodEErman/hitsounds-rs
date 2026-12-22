//! The drum stem: importing one, the model that makes one, and separating the song.

use super::{Outcome, Reply, active, said};
use crate::{
    i18n,
    worker::{
        drums_model::{model_script_folder, runtime_path, write_model_scripts},
        state::State,
    },
};
use hs_session::{
    Session,
    separation::{self, SeparatedStem},
};
use std::path::{Path, PathBuf};

impl State {
    /// Asks for a drum stem and copies it into the project.
    pub(super) fn import_stem(&self, slot: &mut Option<Session>) -> Reply {
        let Some(path) = self
            .dialog(&i18n::t("worker-dialog-stem"))
            .add_filter(
                i18n::t("worker-filter-audio"),
                &["wav", "ogg", "mp3", "flac"],
            )
            .pick_file()
        else {
            return Ok(None);
        };
        active(slot)?.import_audio(&path, true)?;
        said("worker-stem-imported")
    }

    /// Sets the drums model file, asking for it if need be (D-71).
    pub(super) fn choose_model(&mut self, path: Option<PathBuf>) -> Reply {
        let path = match path {
            Some(path) => path,
            None => {
                let mut dialog = self
                    .dialog(&i18n::t("worker-dialog-model"))
                    .add_filter(i18n::t("worker-filter-onnx"), &["onnx"]);
                if let Some(dir) = self
                    .settings
                    .value
                    .separation_model
                    .as_deref()
                    .and_then(Path::parent)
                {
                    dialog = dialog.set_directory(dir);
                }
                let Some(path) = dialog.pick_file() else {
                    return Ok(None);
                };
                path
            }
        };
        separation::check_model(&path, &runtime_path())?;
        self.change_settings(|settings| settings.set_separation_model(Some(path)))?;
        said("worker-model-ready")
    }

    /// Gathers what a drum separation needs. The separation runs on its own thread.
    pub(super) fn prepare_separation(&self, slot: &mut Option<Session>) -> Reply {
        let model = self
            .settings
            .value
            .separation_model
            .clone()
            .ok_or_else(|| i18n::t("worker-model-missing"))?;
        let request = active(slot)?.separation_request(&model, &runtime_path())?;
        Ok(Some(Outcome::Separate(Box::new(request))))
    }
}

/// Writes the scripts that make the drums model, and shows them in the file manager (D-121).
pub(super) fn make_model_script() -> Reply {
    let folder = model_script_folder().ok_or_else(|| i18n::t("worker-no-app-data"))?;
    let script = write_model_scripts(&folder)
        .map_err(|detail| i18n::tf("worker-model-script-failed", &[("detail", detail.into())]))?;
    crate::platform::reveal(&script);
    Ok(Some(Outcome::Notice(crate::shortcuts::t(
        "worker-model-script",
    ))))
}

/// Makes a finished separation the project's stem (D-72).
pub(super) fn apply_separation(slot: &mut Option<Session>, stem: Box<SeparatedStem>) -> Reply {
    active(slot)?.apply_separation(&stem)?;
    let key = match (stem.reused, stem.scaled_db.is_some()) {
        (true, false) => "worker-stem-reused",
        (true, true) => "worker-stem-reused-quieter",
        (false, false) => "worker-stem-separated",
        (false, true) => "worker-stem-separated-quieter",
    };
    // One decimal, as a string: Fluent would drop a trailing ".0".
    let db = format!("{:.1}", -stem.scaled_db.unwrap_or_default());
    let text = i18n::tf(key, &[("db", db.into())]);
    Ok(Some(Outcome::Notice(text)))
}
