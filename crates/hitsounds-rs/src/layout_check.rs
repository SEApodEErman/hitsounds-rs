//! Layout checks shared by the multi-locale kittests (localization.md §15.3, §15.6):
//! every screen is drawn in all six languages at the default window size and at the
//! smallest one (D-63), and its controls must stay inside their container without running
//! into each other.

use crate::{i18n::Locale, theme as t};
use eframe::egui::{Rect, Vec2, vec2};
use egui_kittest::{
    Harness,
    kittest::{By, NodeT, Queryable},
};
use std::fmt::Write as _;

/// The two window sizes the audit covers: the default and the smallest (D-63).
pub const SIZES: [Vec2; 2] = [
    vec2(t::INITIAL_WIDTH, t::INITIAL_HEIGHT),
    vec2(t::MIN_WIDTH, t::MIN_HEIGHT),
];

/// Slack for sub-pixel rounding.
const EPS: f32 = 0.5;

/// One labelled widget as the accessibility tree reports it.
#[derive(Debug, Clone)]
pub struct Placed {
    pub role: eframe::egui::accesskit::Role,
    pub text: String,
    pub rect: Rect,
}

impl Placed {
    /// Takes input: overlapping another one would hide or steal clicks.
    pub fn control(&self) -> bool {
        use eframe::egui::accesskit::Role;
        matches!(
            self.role,
            Role::Button
                | Role::CheckBox
                | Role::RadioButton
                | Role::ComboBox
                | Role::Link
                | Role::TextInput
                | Role::Slider
                | Role::SpinButton
                | Role::Tab
        )
    }
}

/// Every widget in the harness that has a name and a place on screen.
pub fn placed<S>(harness: &Harness<'_, S>) -> Vec<Placed> {
    use eframe::egui::accesskit::Role;
    harness
        .query_all(By::new().predicate(|_| true))
        .filter_map(|node| {
            let ak = node.accesskit_node();
            if matches!(
                ak.role(),
                Role::Window | Role::GenericContainer | Role::ScrollView | Role::Unknown
            ) {
                return None;
            }
            let text = ak.label().or_else(|| ak.value()).unwrap_or_default();
            if text.trim().is_empty() {
                return None;
            }
            let rect = node.rect();
            (rect.is_finite() && rect.width() > 0.0 && rect.height() > 0.0).then(|| Placed {
                role: ak.role(),
                text,
                rect,
            })
        })
        .collect()
}

/// A failed check, with the language and window it happened in.
pub struct Problems {
    context: String,
    found: String,
}

impl Problems {
    pub fn new(screen: &str, locale: Locale, size: Vec2) -> Self {
        Self {
            context: format!("{screen} [{} @ {}×{}]", locale.tag(), size.x, size.y),
            found: String::new(),
        }
    }

    fn report(&mut self, problem: std::fmt::Arguments<'_>) {
        let _ = writeln!(self.found, "{}: {problem}", self.context);
    }

    /// Widgets that start within `room` must also end within it, side to side, so a
    /// long translation never runs out of its container. A widget scrolled out of view
    /// may sit above or below `room`.
    pub fn inside(&mut self, widgets: &[Placed], room: Rect, what: &str) {
        for w in widgets {
            let starts_in = w.rect.left() >= room.left() - EPS && w.rect.left() < room.right();
            let vertical = w.rect.bottom() > room.top() && w.rect.top() < room.bottom();
            if starts_in && vertical && w.rect.right() > room.right() + EPS {
                self.report(format_args!(
                    "{:?} {:?} runs {:.1} px past the {what} ({:?} in {:?})",
                    w.role,
                    w.text,
                    w.rect.right() - room.right(),
                    w.rect,
                    room,
                ));
            }
        }
    }

    /// Every widget stays inside the window side to side.
    pub fn on_screen(&mut self, widgets: &[Placed], window: Vec2) {
        for w in widgets {
            if w.rect.left() < -EPS || w.rect.right() > window.x + EPS {
                self.report(format_args!(
                    "{:?} {:?} is off screen at {:?}",
                    w.role, w.text, w.rect
                ));
            }
        }
    }

    /// No two controls in `room` cover each other.
    pub fn apart(&mut self, widgets: &[Placed], room: Rect) {
        let controls: Vec<_> = widgets
            .iter()
            .filter(|w| w.control() && room.contains_rect(w.rect.shrink(EPS)))
            .collect();
        for (i, a) in controls.iter().enumerate() {
            for b in &controls[i + 1..] {
                let shared = a.rect.intersect(b.rect);
                if shared.width() > 1.0 && shared.height() > 1.0 {
                    self.report(format_args!(
                        "{:?} {:?} and {:?} {:?} overlap ({:?} / {:?})",
                        a.role, a.text, b.role, b.text, a.rect, b.rect
                    ));
                }
            }
        }
    }

    /// Records a free-form failure.
    pub fn fail(&mut self, what: std::fmt::Arguments<'_>) {
        self.report(what);
    }

    /// The failures found, empty when the screen fits.
    pub fn into_report(self) -> String {
        self.found
    }
}

/// Runs `check` for every language and window size, each language on its own test
/// catalog so the shared locale never changes (D-150), and fails with every problem
/// found at once.
pub fn every_locale(mut check: impl FnMut(Locale, Vec2) -> String) {
    let mut report = String::new();
    for locale in Locale::ALL {
        for size in SIZES {
            report += &crate::i18n::with_test_locale(locale, || check(locale, size));
        }
    }
    assert!(report.is_empty(), "layout problems:\n{report}");
}
