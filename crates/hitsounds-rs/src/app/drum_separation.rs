//! A drum separation while it runs (D-72): starting it, its progress card, and handing the
//! finished stem to the worker.

use super::Studio;
use crate::{i18n, worker::Job};
use eframe::egui::Context;
use hs_session::separation::{Separation, Stage};
use std::{sync::Arc, time::Duration};

/// A drum separation on its own thread (D-72) and what its progress card shows.
pub(super) struct Running {
    pub(super) job: Separation,
    /// When segments started, for the time estimate.
    segments_from: Option<f64>,
}

/// What the separation progress card shows.
pub struct SeparationCard {
    pub fraction: f32,
    pub detail: String,
    pub cancelling: bool,
}

impl Studio {
    pub(super) fn start_separation(
        &mut self,
        request: hs_session::separation::Request,
        ctx: &Context,
        now: f64,
    ) {
        let repaint = ctx.clone();
        match Separation::start(request, Arc::new(move || repaint.request_repaint())) {
            Ok(job) => {
                self.separation = Some(Running {
                    job,
                    segments_from: None,
                });
                self.toast = None;
            }
            Err(e) => self.announce(
                i18n::tf("app-separation-failed", &[("detail", e.to_string().into())]),
                true,
                now,
            ),
        }
    }

    /// D-121: the model script runs outside the app, so once it was written look for
    /// its file every two seconds, until that file is the model in use.
    pub(super) fn poll_made_model(&mut self, ctx: &Context, now: f64) {
        let (Some(state), Some(at)) = (self.state.as_mut(), self.made_model_at) else {
            return;
        };
        if state.made_model.is_some() && state.settings.separation_model == state.made_model {
            self.made_model_at = None;
            return;
        }
        if now >= at {
            self.made_model_at = Some(now + 2.0);
            let made = crate::worker::made_model();
            if made != state.made_model {
                state.made_model = made;
                ctx.request_repaint();
            }
        }
        ctx.request_repaint_after(Duration::from_secs(2));
    }

    /// Picks up a finished separation and hands it to the worker when it is free.
    pub(super) fn poll_separation(&mut self, now: f64) {
        if let Some(running) = self.separation.as_mut() {
            if let Some(Stage::Separating(p)) = running.job.stage()
                && p.total > 0
            {
                running.segments_from.get_or_insert(now);
            }
            if let Some(result) = running.job.take_result() {
                let cancelled = running.job.cancelling();
                self.separation = None;
                match result {
                    Ok(stem) => self.separated = Some(Box::new(stem)),
                    Err(_) if cancelled => {
                        self.announce(i18n::t("app-separation-cancelled"), false, now)
                    }
                    Err(error) => self.announce(error, true, now),
                }
            }
        }
        if self.separated.is_some() && self.ready() {
            let stem = self.separated.take().expect("checked above");
            if let Some(export) = self.export.as_mut() {
                export.invalidate();
            }
            self.start(Job::ApplySeparation(stem), now);
        }
    }

    pub(super) fn separation_card(&self, now: f64) -> Option<SeparationCard> {
        let running = self.separation.as_ref()?;
        let stage = running.job.stage()?;
        let detail = match stage {
            Stage::Preparing => i18n::t("app-separation-preparing"),
            Stage::Separating(p) if p.total > 0 => {
                let args = [
                    ("segment", (p.done + 1).min(p.total).into()),
                    ("total", p.total.into()),
                ];
                match running.segments_from.filter(|_| p.done > 0) {
                    Some(from) => {
                        let left = (now - from) / p.done as f64 * (p.total - p.done) as f64;
                        if left < 60.0 {
                            i18n::tf("app-separation-segment-soon", &args)
                        } else {
                            let [segment, total] = args;
                            i18n::tf(
                                "app-separation-segment-minutes",
                                &[segment, total, ("minutes", (left / 60.0).ceil().into())],
                            )
                        }
                    }
                    None => i18n::tf("app-separation-segment", &args),
                }
            }
            Stage::Separating(_) => i18n::t("app-separation-starting"),
            Stage::Writing => i18n::t("app-separation-writing"),
        };
        Some(SeparationCard {
            fraction: stage.fraction(),
            detail,
            cancelling: running.job.cancelling(),
        })
    }
}
