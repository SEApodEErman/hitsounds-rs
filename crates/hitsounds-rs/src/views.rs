//! The shell around the workspace: title bar with the menus and the hint bar, status
//! bar, home page, dialogs and toasts (D-57, D-61).

use crate::{
    app::Intent,
    editor::Status,
    theme as t,
    widgets::Hint,
    worker::{ProjectView, Snapshot},
};
use eframe::egui::{self, Ui};
use std::path::Path;

mod app_settings;
mod dialogs;
mod help;
mod home;
mod keybinds;
mod menu_bar;
mod project_settings;
mod status_bar;
mod title_bar;
mod toast;
pub use app_settings::{SettingsTab, show_settings_tab};
pub use dialogs::{choose_audio_dialog, confirm_library_dialog, dialog, reset_modal_tabs};
pub use home::landing;
pub use status_bar::{activity, status};
pub use title_bar::title_bar;
pub use toast::{separation, toast};

pub type Emit<'a> = &'a mut dyn FnMut(Intent);

/// What the title bar needs to know to build the menus and the hint bar.
pub struct Shell<'a> {
    pub state: Option<&'a Snapshot>,
    pub available: bool,
    pub custom_frame: bool,
    /// The workspace summary while the editor is on screen (not on Home or in Export).
    pub editor: Option<Status>,
    pub exporting: bool,
    /// A drum separation is running (D-72).
    pub separating: bool,
    pub hint: &'a Hint,
}

impl Shell<'_> {
    fn project(&self) -> Option<&ProjectView> {
        self.state?.active.as_deref()
    }
}

pub fn path_label(ui: &mut Ui, path: &Path) {
    let path = path.to_string_lossy();
    let display = if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else {
        path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
    };
    #[cfg(feature = "film-capture")]
    let display = if crate::film_mode::on() {
        crate::film_mode::shown(&display)
    } else {
        display
    };
    ui.add(egui::Label::new(t::muted(&display)).truncate())
        .on_hover_text(display);
}

#[cfg(test)]
mod tests;
