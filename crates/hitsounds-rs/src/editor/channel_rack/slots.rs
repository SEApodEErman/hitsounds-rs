//! Sample sets, sounds and slots: their names, file names, and the picker for them.

use crate::editor::timeline::edit;
use crate::{i18n, theme as t, views::Emit, widgets};
use eframe::egui::{
    self, Popup, Response, Sense, StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2,
};
use hs_core::{Channel, ChannelProps, Edit, InstrumentSource, SampleSource};
use osu_format::{Hitsound, SampleSet};

pub const SETS: [SampleSet; 3] = [SampleSet::Normal, SampleSet::Soft, SampleSet::Drum];

/// What a channel sounds with: its sample file, or an instrument's kit or SoundFont.
pub fn sound_label(channel: &Channel) -> String {
    match &channel.instrument {
        _ if !channel.is_instrument() => sample_name(&channel.sample),
        None => i18n::t("rail-no-instrument"),
        Some(InstrumentSource::Kit(kit)) => {
            i18n::tf("rail-kit-named", &[("kit", kit.name.as_str().into())])
        }
        Some(InstrumentSource::SoundFont(sf)) => format!(
            "{} {}:{}",
            sf.path.file_stem().map_or_else(
                || i18n::t("channel-soundfont"),
                |stem| stem.to_string_lossy().into_owned()
            ),
            sf.bank,
            sf.preset
        ),
    }
}

pub fn sample_name(sample: &SampleSource) -> String {
    match sample {
        SampleSource::SkinDefault => i18n::t("rail-skin-sample"),
        SampleSource::File { path } => path
            .file_name()
            .and_then(|name| name.to_str())
            .map_or_else(|| i18n::t("rail-sample"), str::to_owned),
    }
}

/// An osu! sample set's name. These are osu! terms, kept as the game and the `.osu`
/// file spell them in every language (D-153).
pub fn set_name(set: SampleSet) -> &'static str {
    match set {
        SampleSet::Auto => "Auto",
        SampleSet::Normal => "Normal",
        SampleSet::Soft => "Soft",
        SampleSet::Drum => "Drum",
    }
}

/// An osu! hitsound's name, an osu! term kept in every language (D-153).
pub fn sound_name(sound: Hitsound) -> &'static str {
    match sound {
        Hitsound::Normal => "Normal",
        Hitsound::Whistle => "Whistle",
        Hitsound::Finish => "Finish",
        Hitsound::Clap => "Clap",
    }
}

pub fn slot_label(channel: &Channel) -> String {
    format!(
        "{} · {}",
        set_name(channel.sample_set),
        sound_name(channel.hitsound)
    )
}

/// The osu! sample file name a slot stands for, such as `soft-hitwhistle`.
pub fn slot_file(set: SampleSet, sound: Hitsound) -> String {
    format!(
        "{}-hit{}",
        set_name(set).to_lowercase(),
        sound_name(sound).to_lowercase()
    )
}

/// osu!'s slot matrix: sample sets down, sounds across. One click picks a slot. A cell
/// that other channels already use carries a dot in each of their colours and names them
/// on hover, in priority order (D-157). It never auditions skin defaults (D-157).
pub fn slot_matrix(ui: &mut Ui, channels: &[Channel], channel: &Channel, emit: Emit<'_>) -> bool {
    let mut picked = false;
    egui::Grid::new(("osu-slot-matrix", channel.id))
        .spacing(vec2(3.0, 3.0))
        .min_col_width(0.0)
        .show(ui, |ui| {
            ui.label("");
            for sound in Hitsound::ALL {
                ui.add_sized(
                    vec2(50.0, 14.0),
                    egui::Label::new(t::meta(sound_name(sound), t::MUTED)),
                );
            }
            ui.end_row();
            for set in SETS {
                ui.add_sized(
                    vec2(46.0, 22.0),
                    egui::Label::new(t::meta(set_name(set), t::MUTED)),
                );
                for sound in Hitsound::ALL {
                    let selected = channel.sample_set == set && channel.hitsound == sound;
                    let (cell, response) = ui.allocate_exact_size(vec2(50.0, 22.0), Sense::click());
                    let (fill, edge) = if selected {
                        (t::ACCENT_SURFACE, t::ACCENT)
                    } else if response.hovered() {
                        (t::HOVER, t::EDGE_STRONG)
                    } else {
                        (t::RAISED, t::EDGE)
                    };
                    ui.painter()
                        .rect(cell, t::SMALL, fill, t::stroke(edge), StrokeKind::Inside);
                    if selected {
                        ui.painter().circle_filled(cell.center(), 4.0, t::ACCENT);
                    }
                    let others = slot_sharers(channels, channel, set, sound);
                    for (i, other) in others.iter().take(3).enumerate() {
                        ui.painter().circle_filled(
                            pos2(cell.right() - 5.0 - i as f32 * 5.5, cell.bottom() - 5.0),
                            2.2,
                            t::channel_color(&other.color),
                        );
                    }
                    let mut description = slot_file(set, sound);
                    if !others.is_empty() {
                        let names: Vec<String> = others.iter().map(|o| o.name.clone()).collect();
                        description = i18n::tf(
                            "rail-slot-shared",
                            &[
                                ("file", description.into()),
                                ("channels", crate::notice_text::list(&names).into()),
                            ],
                        );
                    }
                    response.widget_info(|| {
                        WidgetInfo::selected(
                            WidgetType::RadioButton,
                            ui.is_enabled(),
                            selected,
                            description.clone(),
                        )
                    });
                    if widgets::describe(response, &description, "").clicked() && !selected {
                        let mut props = ChannelProps::from(channel);
                        props.sample_set = set;
                        props.hitsound = sound;
                        edit(
                            emit,
                            Edit::SetChannel {
                                id: channel.id,
                                props,
                            },
                        );
                        picked = true;
                    }
                }
                ui.end_row();
            }
        });
    picked
}

/// The other channels exported to a slot, in rack (priority) order (D-157).
pub(in crate::editor) fn slot_sharers<'a>(
    channels: &'a [Channel],
    channel: &Channel,
    set: SampleSet,
    sound: Hitsound,
) -> Vec<&'a Channel> {
    channels
        .iter()
        .filter(|other| {
            other.id != channel.id && other.sample_set == set && other.hitsound == sound
        })
        .collect()
}

/// The 2-letter slot code of a narrow rack row's pill, such as `D·N` for Drum Normal.
pub(in crate::editor) fn slot_code(set: SampleSet, sound: Hitsound) -> String {
    let set = match set {
        SampleSet::Auto => 'A',
        SampleSet::Normal => 'N',
        SampleSet::Soft => 'S',
        SampleSet::Drum => 'D',
    };
    let sound = match sound {
        Hitsound::Normal => 'N',
        Hitsound::Whistle => 'W',
        Hitsound::Finish => 'F',
        Hitsound::Clap => 'C',
    };
    format!("{set}·{sound}")
}

pub fn slot_popup(response: &Response, channels: &[Channel], channel: &Channel, emit: Emit<'_>) {
    Popup::menu(response).show(|ui| {
        ui.label(t::display(
            i18n::t("channel-hitsound-in-osu"),
            t::TITLE_SIZE,
        ));
        if slot_matrix(ui, channels, channel, emit) {
            ui.close();
        }
        widgets::help(ui, &i18n::t("rail-slot-help"));
    });
}
