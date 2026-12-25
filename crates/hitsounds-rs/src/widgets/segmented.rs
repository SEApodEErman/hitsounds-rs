//! A row of mutually exclusive buttons in one well, such as the tools or a dock's tabs.

use super::{describe, text_width};
use crate::theme as t;
use eframe::egui::{Button, FontId, Frame, Margin, RichText, Ui, WidgetInfo, WidgetType, vec2};

pub struct Segment<'a, T> {
    pub value: T,
    pub icon: &'a str,
    pub label: &'a str,
    pub hint: &'a str,
    pub shortcut: &'a str,
    pub enabled: bool,
}

/// How much of a [`segmented`] row is drawn. A segment without an icon keeps its label
/// whatever this says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentFit {
    IconAndLabel,
    /// The words alone, where the icons don't fit beside them.
    LabelOnly,
    IconOnly,
}

impl SegmentFit {
    /// Most to least.
    const ALL: [Self; 3] = [Self::IconAndLabel, Self::LabelOnly, Self::IconOnly];

    /// Whether a segment with `icon` draws its icon and its label.
    fn parts(self, icon: &str) -> (bool, bool) {
        if icon.is_empty() {
            return (false, true);
        }
        (self != Self::LabelOnly, self != Self::IconOnly)
    }

    fn padding(self) -> f32 {
        if self == Self::IconOnly { 6.0 } else { 8.0 }
    }
}

/// The most of the row that fits in `room`: a translation can be far wider than the
/// English words, and a dock can be narrow (localization.md §15.3).
pub fn segment_fit<T>(ui: &Ui, segments: &[Segment<'_, T>], room: f32) -> SegmentFit {
    SegmentFit::ALL
        .into_iter()
        .find(|&fit| segmented_width(ui, segments, fit) <= room)
        .unwrap_or(SegmentFit::IconOnly)
}

/// The width [`segmented`] takes, so a caller can make room for it before drawing it:
/// a translated label can be far wider than the English one (localization.md §15.3).
pub fn segmented_width<T>(ui: &Ui, segments: &[Segment<'_, T>], fit: SegmentFit) -> f32 {
    let buttons: f32 = segments
        .iter()
        .map(|segment| {
            let (icon, label) = fit.parts(segment.icon);
            let icon = icon.then(|| {
                let font = FontId::new(t::ICON_SIZE, t::icon_family());
                text_width(ui, segment.icon, font)
            });
            let label =
                label.then(|| text_width(ui, segment.label, FontId::proportional(t::BODY_SIZE)));
            let content = match (icon, label) {
                (Some(icon), Some(label)) => icon + ui.spacing().icon_spacing + label,
                (Some(only), None) | (None, Some(only)) => only,
                (None, None) => 0.0,
            };
            (content + 2.0 * fit.padding()).max(t::CONTROL_HEIGHT)
        })
        .sum();
    let gaps = 2.0 * segments.len().saturating_sub(1) as f32;
    // The well's 2 px margin and hairline border, both sides.
    buttons + gaps + 2.0 * (2.0 + t::HAIRLINE)
}

/// A row of mutually exclusive buttons in one recessed well. Returns the newly picked value.
pub fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    current: T,
    segments: &[Segment<'_, T>],
    fit: SegmentFit,
) -> Option<T> {
    let mut picked = None;
    Frame::new()
        .fill(t::INSET)
        .stroke(t::stroke(t::EDGE))
        .corner_radius(t::CONTROL_RADIUS + 1)
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.spacing_mut().button_padding = vec2(fit.padding(), 3.0);
                for segment in segments {
                    let selected = segment.value == current;
                    let colour = if selected { t::ACCENT } else { t::MUTED };
                    let icon = t::icon(segment.icon).color(colour);
                    let label = RichText::new(segment.label).color(colour);
                    let parts = fit.parts(segment.icon);
                    let button = match parts {
                        (true, true) => Button::selectable(selected, (icon, label)),
                        (true, false) => Button::selectable(selected, icon),
                        (false, _) => Button::selectable(selected, label),
                    };
                    let response = ui.add_enabled(
                        segment.enabled,
                        button
                            .frame_when_inactive(false)
                            .min_size(vec2(t::CONTROL_HEIGHT, t::CONTROL_HEIGHT - 2.0)),
                    );
                    response.widget_info(|| {
                        WidgetInfo::selected(
                            WidgetType::Button,
                            segment.enabled,
                            selected,
                            segment.label,
                        )
                    });
                    // When only the icon shows, name the tab or tool in its tooltip too.
                    let hint = match (parts, segment.hint.is_empty()) {
                        ((true, false), true) => std::borrow::Cow::Borrowed(segment.label),
                        ((true, false), false) => {
                            std::borrow::Cow::Owned(format!("{} — {}", segment.label, segment.hint))
                        }
                        _ => std::borrow::Cow::Borrowed(segment.hint),
                    };
                    if describe(response, &hint, segment.shortcut).clicked() && !selected {
                        picked = Some(segment.value);
                    }
                }
            });
        });
    picked
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_phosphor::regular as icons;

    /// Every fit takes the width it says it does, and the most that fits is picked.
    #[test]
    fn a_row_drops_its_icons_then_its_words_to_fit() {
        let mut installed = false;
        let mut h = Harness::builder()
            .with_size(vec2(600.0, 200.0))
            .build_ui_state(
                move |ui, seen: &mut Vec<(SegmentFit, f32, f32)>| {
                    if !installed {
                        t::install(ui.ctx());
                        installed = true;
                        return;
                    }
                    seen.clear();
                    let segment = |value, icon, label| Segment {
                        value,
                        icon,
                        label,
                        hint: "",
                        shortcut: "",
                        enabled: true,
                    };
                    let segments = [
                        segment(0, icons::WAVEFORM, "Samples"),
                        segment(1, icons::REPEAT, "Patterns"),
                        segment(2, icons::STACK, "Templates"),
                    ];
                    let widths = SegmentFit::ALL.map(|fit| segmented_width(ui, &segments, fit));
                    assert!(widths[0] > widths[1] && widths[1] > widths[2], "{widths:?}");
                    for (fit, width) in SegmentFit::ALL.into_iter().zip(widths) {
                        let drawn = ui
                            .scope(|ui| segmented(ui, 0, &segments, fit))
                            .response
                            .rect
                            .width();
                        seen.push((fit, width, drawn));
                        for (room, wanted) in [
                            (width + 0.5, fit),
                            (width - 0.5, SegmentFit::ALL[(fit as usize + 1).min(2)]),
                        ] {
                            assert_eq!(segment_fit(ui, &segments, room), wanted, "in {room}");
                        }
                    }
                },
                Vec::new(),
            );
        h.run_steps(3);
        assert_eq!(h.state().len(), 3);
        for &(fit, width, drawn) in h.state() {
            assert!(
                (width - drawn).abs() < 1.5,
                "{fit:?}: {width} said, {drawn} drawn"
            );
        }
    }
}
