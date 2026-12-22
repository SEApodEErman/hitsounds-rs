//! Custom slider samples (D-142, D-144).

use super::{Reply, active};
use crate::{i18n, worker::state::State};
use hs_core::Edit;
use hs_session::Session;
use osu_format::SampleSet;
use std::path::PathBuf;

impl State {
    /// Sets the slide, whistle or tick sample of the whole mapset, or of one sample set (D-142).
    pub(super) fn use_slider_default(
        &mut self,
        slot: &mut Option<Session>,
        sound: hs_core::packing::SliderSound,
        set: Option<SampleSet>,
        path: Option<PathBuf>,
    ) -> Reply {
        let file = match path {
            Some(path) => path,
            None => {
                let Some(path) = self
                    .dialog(&i18n::t("worker-dialog-slider-sample"))
                    .add_filter(
                        i18n::t("worker-filter-audio"),
                        &["wav", "ogg", "mp3", "flac"],
                    )
                    .pick_file()
                else {
                    return Ok(None);
                };
                self.trust([&path], slot);
                path
            }
        };
        let session = active(slot)?;
        let rel = session.import_slider_sample(&file)?;
        let mut export = session.project.export.clone();
        let group = export.slider_samples.for_sound_mut(sound);
        let prev_vol = match set {
            None => match &group.all {
                hs_core::SliderSample::File { volume, .. } => *volume,
                _ => 1.0,
            },
            Some(s) => match group.get(s) {
                Some(hs_core::SliderSample::File { volume, .. }) => *volume,
                _ => 1.0,
            },
        };
        let next = hs_core::SliderSample::File {
            path: rel,
            volume: prev_vol,
        };
        match set {
            None => group.all = next,
            Some(s) => group.set(s, Some(next)),
        }
        session.edit(&Edit::SetExport { export })?;
        Ok(None)
    }

    /// Sets the slide or whistle sample of the chosen sliders in one difficulty (D-144).
    pub(super) fn use_slider_body(
        &mut self,
        slot: &mut Option<Session>,
        diff_file: String,
        slider_times: Vec<hs_core::Ms>,
        sound: hs_core::packing::SliderSound,
        path: Option<PathBuf>,
    ) -> Reply {
        if slider_times.is_empty() {
            return Ok(None);
        }
        let picked = match path {
            Some(path) => path,
            None => {
                let Some(path) = self
                    .dialog(&i18n::t("worker-dialog-slider-body-sample"))
                    .add_filter(
                        i18n::t("worker-filter-audio"),
                        &["wav", "ogg", "mp3", "flac"],
                    )
                    .pick_file()
                else {
                    return Ok(None);
                };
                self.trust([&path], slot);
                path
            }
        };
        let session = active(slot)?;
        let rel = session.import_slider_sample(&picked)?;
        let diff = session
            .project
            .diff(&diff_file)
            .ok_or_else(|| i18n::t("worker-diff-gone"))?;
        let times: std::collections::BTreeSet<hs_core::Ms> = slider_times.into_iter().collect();
        let mut removals: Vec<usize> = Vec::new();
        let mut additions: Vec<hs_core::Override> = Vec::new();
        for &slider_time in &times {
            let prev = diff
                .overrides
                .iter()
                .enumerate()
                .rev()
                .find_map(|(i, o)| match o {
                    hs_core::Override::SliderBody {
                        slider_time: t,
                        sample_set,
                        whistle,
                        slide,
                        whistle_sample,
                    } if *t == slider_time => Some((
                        i,
                        *sample_set,
                        *whistle,
                        slide.clone(),
                        whistle_sample.clone(),
                    )),
                    _ => None,
                });
            let (sample_set, mut whistle, mut slide, mut whistle_sample) =
                if let Some((idx, set, w, s, ws)) = prev {
                    removals.push(idx);
                    (set, w, s, ws)
                } else {
                    (SampleSet::Auto, false, None, None)
                };
            match sound {
                hs_core::packing::SliderSound::Whistle => {
                    let vol = match &whistle_sample {
                        Some(hs_core::SliderSample::File { volume, .. }) => *volume,
                        _ => 1.0,
                    };
                    whistle = true;
                    whistle_sample = Some(hs_core::SliderSample::File {
                        path: rel.clone(),
                        volume: vol,
                    });
                }
                _ => {
                    let vol = match &slide {
                        Some(hs_core::SliderSample::File { volume, .. }) => *volume,
                        _ => 1.0,
                    };
                    slide = Some(hs_core::SliderSample::File {
                        path: rel.clone(),
                        volume: vol,
                    });
                }
            }
            additions.push(hs_core::Override::SliderBody {
                slider_time,
                sample_set,
                whistle,
                slide,
                whistle_sample,
            });
        }
        removals.sort_unstable_by(|a, b| b.cmp(a));
        let mut edits: Vec<Edit> = removals
            .into_iter()
            .map(|index| Edit::RemoveOverride {
                file: diff_file.clone(),
                index,
            })
            .collect();
        edits.extend(additions.into_iter().map(|value| Edit::AddOverride {
            file: diff_file.clone(),
            value,
        }));
        session.edit(&Edit::Batch { edits })?;
        Ok(None)
    }
}
