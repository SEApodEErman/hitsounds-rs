//! Channel settings for an instrument channel: its kit (D-99) or SoundFont preset (D-100).

use super::{committed, shaping};
use crate::editor::channel_rack::soundfont_menu;
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets,
    worker::{Job, ProjectView, SoundFonts},
};
use eframe::egui::{Button, ComboBox, DragValue, Label, Ui, vec2};
use egui_phosphor::regular as icons;
use hs_core::{
    Channel, ChannelId, ChannelProps, InstrumentSource,
    instrument::{Kit, MiddleC, SoundFontPreset, VariantRule},
};

/// The Sound section of an instrument channel: its kit or SoundFont preset (D-99,
/// D-100), and the notes it has no sample for.
#[allow(clippy::too_many_arguments)] // Frame inputs are passed flat, as in the other views.
pub(super) fn instrument_sound(
    ui: &mut Ui,
    view: &ProjectView,
    soundfonts: &SoundFonts,
    library: Option<&hs_session::library_folders::Libraries>,
    channel: &Channel,
    props: &mut ChannelProps,
    emit: Emit<'_>,
) {
    widgets::section(ui, &i18n::t("channel-sound"), |ui| {
        match &channel.instrument {
            None => widgets::help(ui, &i18n::t("channel-no-sound")),
            Some(InstrumentSource::Kit(kit)) => kit_fields(ui, channel, kit, props, emit),
            Some(InstrumentSource::SoundFont(sf)) => {
                soundfont_fields(ui, sf, soundfonts, channel.id, props, emit)
            }
        }
        let missing = view.missing_keys.get(&channel.id).map_or(0, Vec::len);
        if missing > 0 {
            ui.add(
                Label::new(t::meta(
                    i18n::tf("channel-missing-keys", &[("count", missing.into())]),
                    t::WARNING,
                ))
                .wrap(),
            );
        }
        ui.horizontal_wrapped(|ui| {
            let label = i18n::t(
                if matches!(channel.instrument, Some(InstrumentSource::Kit(_))) {
                    "channel-change-kit"
                } else {
                    "channel-kit"
                },
            );
            // D-115: the library's kits, then a folder. Notes are kept either way.
            crate::editor::channel_rack::kit_menu(ui, library, Some(channel.id), &label, emit);
            soundfont_menu(
                ui,
                soundfonts,
                crate::editor::preset_picker::PresetFor::Channel(Some(channel.id)),
                &i18n::t("channel-soundfont-preset"),
                emit,
            );
        });
        // D-203: shaping works on one sample file, which an instrument doesn't have.
        shaping::file_only_note(ui);
    });
}

fn kit_fields(ui: &mut Ui, channel: &Channel, kit: &Kit, props: &mut ChannelProps, emit: Emit<'_>) {
    let folder = kit.library_path.file_name().map_or_else(
        || kit.name.clone(),
        |name| name.to_string_lossy().into_owned(),
    );
    widgets::field(ui, &i18n::t("channel-kit"), |ui| {
        ui.add(Label::new(folder).truncate())
            .on_hover_text(kit.library_path.display().to_string());
    });
    let keys: std::collections::BTreeSet<u8> = kit
        .variants
        .iter()
        .flat_map(|v| v.keys.keys().copied())
        .collect();
    widgets::field(ui, &i18n::t("channel-keys"), |ui| {
        let text = if kit.variants.len() > 1 {
            i18n::tf(
                "channel-keys-lengths",
                &[
                    ("count", keys.len().into()),
                    ("lengths", kit.variants.len().into()),
                ],
            )
        } else {
            i18n::tf("channel-keys-count", &[("count", keys.len().into())])
        };
        ui.label(text);
    });
    if let Some(current) = kit.middle_c {
        widgets::field(ui, &i18n::t("channel-middle-c"), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for middle_c in MiddleC::ALL {
                let label = format!("C{}", middle_c.octave());
                let button = ui.add(Button::selectable(current == middle_c, label));
                if button.clicked() && current != middle_c {
                    emit(Intent::Job(Job::KitMiddleC {
                        channel: channel.id,
                        middle_c,
                    }));
                }
            }
            ui.add_space(t::SMALL);
            // D-112: middle C when the kit has it, else the kit's C nearest it, so the
            // button always makes a sound to judge by.
            let has = crate::editor::piano_roll::sounding_keys(channel);
            let cs: Vec<u8> = has.iter().copied().filter(|k| k % 12 == 0).collect();
            let key = if has.contains(&60) {
                Some(60)
            } else {
                crate::editor::piano_roll::nearest(&cs, 60)
                    .or_else(|| crate::editor::piano_roll::nearest(&has, 60))
            };
            let tip = match key {
                Some(60) => i18n::t("channel-play-middle-c"),
                Some(key) => i18n::tf(
                    "channel-play-nearest-c",
                    &[
                        (
                            "note",
                            crate::editor::piano_roll::key_name(channel, key).into(),
                        ),
                        ("key", key.into()),
                    ],
                ),
                None => i18n::t("channel-no-keys"),
            };
            let play = ui
                .add_enabled_ui(key.is_some(), |ui| t::icon_button(ui, icons::PLAY, &tip))
                .inner;
            if let Some(key) = key
                && play.clicked()
            {
                emit(Intent::Job(Job::AuditionNote {
                    channel: channel.id,
                    key,
                    length: 1000,
                }));
            }
        });
        widgets::help(ui, &i18n::t("channel-middle-c-help"));
    } else {
        widgets::help(ui, &i18n::t("channel-midi-numbered"));
    }
    if kit.variants.len() > 1 {
        let text = |rule: &VariantRule| match rule {
            VariantRule::ByLength => i18n::t("channel-by-note-length"),
            VariantRule::Fixed { variant } => {
                let length = kit
                    .variants
                    .iter()
                    .find(|v| &v.name == variant)
                    .map_or(0, |v| v.length_ms);
                i18n::tf(
                    "channel-variant",
                    &[
                        ("variant", variant.as_str().into()),
                        ("length", length.into()),
                    ],
                )
            }
        };
        let mut rule = kit.variant_rule.clone();
        widgets::field(ui, &i18n::t("channel-length"), |ui| {
            ComboBox::from_id_salt("variant-rule")
                .selected_text(text(&rule))
                .width(ui.available_width() - 8.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut rule,
                        VariantRule::ByLength,
                        text(&VariantRule::ByLength),
                    );
                    for variant in &kit.variants {
                        let fixed = VariantRule::Fixed {
                            variant: variant.name.clone(),
                        };
                        let label = text(&fixed);
                        ui.selectable_value(&mut rule, fixed, label);
                    }
                });
        });
        widgets::help(ui, &i18n::t("channel-by-note-length-help"));
        if rule != kit.variant_rule {
            if let Some(InstrumentSource::Kit(current)) = &mut props.instrument {
                current.variant_rule = rule;
            } else {
                props.instrument = Some(InstrumentSource::Kit(Kit {
                    variant_rule: rule,
                    ..kit.clone()
                }));
            }
        }
    }
    // D-107: a kit note ends where the piano roll or MIDI says, like a SoundFont note.
    let mut cut = kit.cut_at_note_end;
    if ui
        .checkbox(&mut cut, i18n::t("channel-cut-at-end"))
        .changed()
    {
        if let Some(InstrumentSource::Kit(current)) = &mut props.instrument {
            current.cut_at_note_end = cut;
        } else {
            props.instrument = Some(InstrumentSource::Kit(Kit {
                cut_at_note_end: cut,
                ..kit.clone()
            }));
        }
    }
    widgets::help(
        ui,
        &i18n::t(if cut {
            "channel-cut-at-end-on"
        } else {
            "channel-cut-at-end-off"
        }),
    );
}

fn soundfont_fields(
    ui: &mut Ui,
    sf: &SoundFontPreset,
    soundfonts: &SoundFonts,
    channel: ChannelId,
    props: &mut ChannelProps,
    emit: Emit<'_>,
) {
    widgets::field(ui, &i18n::t("channel-soundfont"), |ui| {
        let name = sf.path.file_stem().map_or_else(
            || i18n::t("channel-soundfont"),
            |stem| stem.to_string_lossy().into_owned(),
        );
        ui.add(Label::new(name).truncate())
            .on_hover_text(sf.path.display().to_string());
    });
    let index = soundfonts.iter().position(|(path, _)| *path == sf.path);
    let listed = index.map(|i| &soundfonts[i]);
    let presets = listed.and_then(|(_, presets)| presets.as_ref().ok());
    let label = |bank: u16, preset: u8, name: &str| format!("{bank:03}:{preset:03}  {name}");
    widgets::field(ui, &i18n::t("channel-preset"), |ui| {
        match (index, presets) {
            (Some(index), Some(presets)) => {
                let current = presets
                    .iter()
                    .find(|p| p.bank == sf.bank && p.preset == sf.preset)
                    .map_or_else(
                        || label(sf.bank, sf.preset, ""),
                        |p| label(p.bank, p.preset, &p.name),
                    );
                // D-116: the searchable picker rather than a list of every preset.
                let button = ui.add(
                    Button::new(current)
                        .right_text(t::icon(icons::MAGNIFYING_GLASS).size(13.0))
                        .min_size(vec2(ui.available_width() - 8.0, 0.0)),
                );
                if widgets::describe(button, &i18n::t("channel-preset-hint"), "").clicked() {
                    emit(Intent::Editor(crate::editor::EditorAction::PickPreset(
                        index,
                        crate::editor::preset_picker::PresetFor::Channel(Some(channel)),
                    )));
                }
            }
            _ => {
                ui.label(label(sf.bank, sf.preset, ""));
            }
        }
    });
    match listed {
        None => widgets::help(ui, &i18n::t("channel-soundfont-not-listed")),
        Some((_, Err(error))) => {
            ui.add(Label::new(t::meta(error, t::WARNING)).wrap());
        }
        Some(_) => {}
    }
    widgets::field(ui, &i18n::t("channel-render-velocity"), |ui| {
        if let Some(velocity) = committed(ui, "render-velocity", sf.render_velocity, |ui, value| {
            ui.add(DragValue::new(value).range(1..=127))
        }) {
            props.instrument = Some(InstrumentSource::SoundFont(SoundFontPreset {
                render_velocity: velocity,
                ..sf.clone()
            }));
        }
    });
    widgets::help(ui, &i18n::t("channel-render-velocity-help"));
}
