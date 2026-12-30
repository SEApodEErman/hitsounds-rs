//! The dockable parts of the workspace: their names, icons and shortcuts.

use crate::{
    i18n,
    shortcuts::{self, Shortcut},
};
use egui_phosphor::regular as icons;

/// The dockable parts of the workspace, each with an FL-style function key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Browser,
    Channel,
    Review,
    Mixer,
    Piano,
}

impl Panel {
    pub const ALL: [Self; 5] = [
        Self::Browser,
        Self::Channel,
        Self::Review,
        Self::Mixer,
        Self::Piano,
    ];

    /// The Fluent key of the panel's name (D-151).
    fn label_key(self) -> &'static str {
        match self {
            Self::Browser => "panel-browser",
            Self::Channel => "panel-channel",
            Self::Review => "panel-review",
            Self::Mixer => "panel-mixer",
            Self::Piano => "panel-piano",
        }
    }

    /// The panel's name in the active language (D-151).
    pub fn label(self) -> String {
        i18n::t(self.label_key())
    }

    /// The panel's name in English, so an English palette search finds it (D-153).
    pub fn label_en(self) -> String {
        i18n::t_en(self.label_key())
    }

    /// The Fluent key of the panel's toolbar name (D-151).
    pub(super) fn short_key(self) -> &'static str {
        match self {
            Self::Browser => "panel-short-browser",
            Self::Channel => "panel-short-channel",
            Self::Review => "panel-short-review",
            Self::Mixer => "panel-short-mixer",
            Self::Piano => "panel-short-piano",
        }
    }

    pub fn short(self) -> String {
        i18n::t(self.short_key())
    }

    /// The shortcut that shows or hides it (D-61 defaults, rebindable by D-92).
    pub fn action(self) -> Shortcut {
        match self {
            Self::Channel => Shortcut::PanelChannel,
            Self::Review => Shortcut::PanelReview,
            Self::Browser => Shortcut::PanelBrowser,
            Self::Mixer => Shortcut::PanelMixer,
            Self::Piano => Shortcut::PanelPiano,
        }
    }

    pub fn shortcut(self) -> &'static str {
        shortcuts::label(self.action())
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Browser => icons::FOLDERS,
            Self::Channel => icons::SLIDERS_HORIZONTAL,
            Self::Review => icons::LIST_CHECKS,
            Self::Mixer => icons::FADERS,
            Self::Piano => icons::PIANO_KEYS,
        }
    }

    pub(super) fn summary(self) -> String {
        i18n::t(match self {
            Self::Browser => "panel-summary-browser",
            Self::Channel => "panel-summary-channel",
            Self::Review => "panel-summary-review",
            Self::Mixer => "panel-summary-mixer",
            Self::Piano => "panel-summary-piano",
        })
    }
}
