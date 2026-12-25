//! The parts of one frame that `Studio::update` puts together.

use super::{Dialog, Studio, text_has_focus};
use crate::{
    editor::Status,
    i18n, mapset_picker,
    palette::Offer,
    platform, theme as t, update,
    views::{self, Emit},
    worker::Job,
};
use eframe::egui::{self, Align, Context, Frame, Layout, vec2};
use std::time::Duration;

impl Studio {
    /// Files dropped on the window: a MIDI file or a difficulty is imported, and the rest
    /// go to whatever they were dropped on.
    pub(super) fn take_drops(&mut self, ctx: &Context, now: f64) {
        // keysounds.md §12.9: a .mid dropped on the window opens the import tab.
        let (hovering, dropped) = ctx.input(|i| {
            (
                !i.raw.hovered_files.is_empty(),
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|file| file.path.clone())
                    .collect::<Vec<_>>(),
            )
        });
        let is_midi = |path: &std::path::Path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("mid") || e.eq_ignore_ascii_case("midi"))
        };
        let (midi, others): (Vec<_>, Vec<_>) = dropped.into_iter().partition(|p| is_midi(p));
        // hitsound-import.md §13.4: a dropped .osu imports its hitsounds into the open
        // project, or starts a new project from it when none is open.
        let is_osu = |path: &std::path::Path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("osu"))
        };
        let (osu, others): (Vec<_>, Vec<_>) = others.into_iter().partition(|p| is_osu(p));
        if let Some(path) = osu.into_iter().next()
            && self.ready()
            && self.dialog.is_none()
            && self.export.is_none()
        {
            let job = if self.active().is_some() {
                Job::HitsoundImport(Some(path))
            } else {
                Job::ImportHitsounds(Some(path))
            };
            self.start(job, now);
        }
        // Pasted files are used only when no text field has focus (`take_files`); in a
        // field the platform leaves the text paste alone.
        platform::watch_paste(ctx, text_has_focus(ctx));
        self.take_files(ctx, hovering, others, now);
        if let Some(path) = midi.into_iter().next() {
            if self.active().is_some()
                && self.ready()
                && self.dialog.is_none()
                && self.export.is_none()
            {
                self.start(Job::ImportMidi(Some(path)), now);
            } else if self.active().is_none() && self.dialog.is_none() {
                self.announce(i18n::t("app-drop-midi-no-project"), true, now);
            }
        }
    }

    /// Turns animations off for people who ask for less motion, in the app or in their
    /// system. Returns whether they are off.
    pub(super) fn apply_motion(&mut self, ctx: &Context) -> bool {
        let reduced = self
            .state
            .as_ref()
            .and_then(|s| s.settings.reduce_motion)
            .unwrap_or_else(platform::reduce_motion);
        if self.reduced != reduced {
            self.reduced = reduced;
            ctx.style_mut(|style| {
                style.animation_time = if reduced { 0.0 } else { t::FEEDBACK_SECONDS };
                style.scroll_animation = if reduced {
                    egui::style::ScrollAnimation::none()
                } else {
                    Default::default()
                };
            });
        }
        reduced
    }

    /// Moves the playhead with the audio. While the worker holds the session, it runs on
    /// by itself.
    pub(super) fn follow_clock(&mut self, ctx: &Context, now: f64) {
        if self.active().is_none() {
            return;
        }
        if let Some(clock) = self.worker.clock() {
            // D-206: a pattern loop's clock runs inside the loop, so the song's
            // playhead holds still meanwhile.
            match self.worker.pattern_loop() {
                Ok(Some(looping)) => {
                    self.editor.set_pattern_loop(Some(looping));
                    self.clock.playing = false;
                    ctx.request_repaint();
                }
                Ok(None) => {
                    self.editor.set_pattern_loop(None);
                    self.clock = clock;
                }
                Err(()) => self.clock = clock,
            }
        } else {
            if self.clock.playing {
                self.clock.position_ms = (self.clock.position_ms
                    + (now - self.last_frame).max(0.0) * 1000.0 * self.clock.rate)
                    .min(self.clock.length_ms);
            }
            if self.ready() {
                ctx.request_repaint_after(Duration::from_millis(16));
            }
        }
        if self.clock.playing || now < self.settle_until {
            ctx.request_repaint();
        }
    }

    /// The home page, or the loading screen before the worker's first answer.
    pub(super) fn show_home(&self, ctx: &Context, entrance: f32, reduced: bool, emit: Emit<'_>) {
        let ready = self.ready();
        egui::CentralPanel::default()
            .frame(Frame::new().fill(t::BASE))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("home-page")
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        let width =
                            (ui.available_width() - t::PAGE_MARGIN * 2.0).min(t::PAGE_WIDTH);
                        ui.vertical_centered(|ui| {
                            ui.add_space(t::PAGE_MARGIN);
                            ui.allocate_ui_with_layout(
                                vec2(width, 0.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_width(width);
                                    match self.state.as_ref() {
                                        Some(state) => views::landing(
                                            ui, &self.logo, state, ready, entrance, emit,
                                        ),
                                        None => {
                                            ui.vertical_centered(|ui| {
                                                ui.add_space(t::SECTION);
                                                ui.image((
                                                    self.logo.id(),
                                                    vec2(t::HERO_SIZE, t::HERO_SIZE),
                                                ));
                                                ui.label(t::display(
                                                    "hitsounds-rs",
                                                    t::HEADING_SIZE,
                                                ));
                                                if self.offline {
                                                    ui.label(t::muted(i18n::t(
                                                        "app-settings-unavailable",
                                                    )));
                                                } else {
                                                    // D-56: the startup line is separate from the loading status.
                                                    ui.label(t::muted(i18n::t(self.startup_line)));
                                                    ui.add_space(t::GAP);
                                                    views::activity(ui, reduced);
                                                }
                                            });
                                        }
                                    }
                                },
                            );
                            ui.add_space(t::PAGE_MARGIN);
                        });
                    });
            });
    }

    pub(super) fn show_dialog(
        &mut self,
        ctx: &Context,
        status: Option<Status>,
        reduced: bool,
        emit: Emit<'_>,
    ) {
        if self.dialog == Some(Dialog::Palette) {
            let offer = Offer {
                project: self.state.as_ref().and_then(|s| s.active.as_deref()),
                ready: self.ready(),
                exporting: self.export.is_some(),
                playing: self.clock.playing,
                separating: self.separation.is_some(),
                larger: t::step_scale(ctx, self.ui_scale(), true),
                smaller: t::step_scale(ctx, self.ui_scale(), false),
                levels: self
                    .state
                    .as_ref()
                    .map(|s| s.settings.levels)
                    .unwrap_or_default(),
                templates: self
                    .state
                    .as_ref()
                    .map_or(&[], |s| s.templates.templates.as_slice()),
                editor: status,
            };
            self.palette.show(ctx, &offer, reduced, emit);
        } else if self.dialog == Some(Dialog::Mapsets)
            && let available = self.ready()
            && let Some(picker) = self.picker.as_mut()
        {
            let songs_dir = self.state.as_ref().and_then(|s| s.songs_dir.clone());
            if let Some(root) = &songs_dir {
                let refresh = picker.take_refresh();
                self.songs
                    .ensure(root, crate::worker::songs_cache(), refresh, ctx);
            }
            let projects_dir = self
                .state
                .as_ref()
                .filter(|s| s.projects_ready)
                .and_then(|s| s.settings.projects_dir.clone());
            let env = mapset_picker::Env {
                songs: &self.songs,
                songs_dir: songs_dir.as_deref(),
                projects_dir: projects_dir.as_deref(),
                available,
            };
            picker.show(ctx, &env, emit);
        } else if self.dialog == Some(Dialog::ChooseAudio)
            && let available = self.ready()
            && let Some((prompt, selected)) = self.audio_choice.as_mut()
        {
            views::choose_audio_dialog(ctx, prompt, selected, available, emit);
        } else if self.dialog == Some(Dialog::ConfirmLibrary)
            && let Some((path, home, _)) = &self.library_confirm
        {
            views::confirm_library_dialog(ctx, path, *home, self.ready(), emit);
        } else if let Some(dialog) = self.dialog {
            let updates = if dialog == Dialog::Settings {
                update::status()
            } else {
                update::Status::Idle
            };
            views::dialog(
                ctx,
                dialog,
                self.state.as_ref(),
                self.ready(),
                self.separation.is_some(),
                reduced,
                &self.logo,
                &updates,
                emit,
            );
        }
    }

    /// The cards in the corner: a running separation, and the toast above it.
    pub(super) fn show_cards(&mut self, ctx: &Context, now: f64, reduced: bool, emit: Emit<'_>) {
        let lift = self
            .separation_card(now)
            .map_or(0.0, |card| views::separation(ctx, &card, emit) + t::SPACE);
        if let Some(toast) = self.toast.as_ref() {
            let left = toast.since + t::TOAST_SECONDS - now;
            if toast.error || toast.action.is_some() || left > 0.0 {
                views::toast(ctx, toast, reduced, now, lift, emit);
                // A toast with an action outlives its timer, so `left` goes negative,
                // and `from_secs_f64` panics on a negative value (an abort in release).
                if !toast.error && left > 0.0 {
                    ctx.request_repaint_after(Duration::from_secs_f64(left));
                }
            } else {
                self.toast = None;
            }
        }
    }
}
