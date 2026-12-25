//! Saving, changing, hearing and adding hitsound templates (D-216).

use super::{Outcome, Reply, active};
use crate::{
    editor::template_menu::shown_name,
    i18n, theme,
    worker::{TemplateSource, state::State},
};
use hs_core::{GroupId, SampleSource, Template};
use hs_session::{
    SavedSetup, Session,
    template_folder::{self, SavedTemplate},
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

impl State {
    /// Where templates are kept.
    fn templates_root(&self) -> Result<PathBuf, String> {
        self.templates_dir
            .clone()
            .ok_or_else(|| i18n::t("worker-no-templates-folder"))
    }

    /// Lists the templates folder again, for the next snapshot.
    pub(in crate::worker) fn list_templates(&mut self) {
        self.templates = self
            .templates_dir
            .as_deref()
            .map(|dir| Arc::new(template_folder::list(dir)))
            .unwrap_or_default();
    }

    /// Reads a saved template as it is on the disk now. When it can't be read any more,
    /// the list is brought up to date too.
    fn load_template(&mut self, dir: &Path) -> Result<SavedTemplate, String> {
        let root = self.templates_root()?;
        template_folder::load(&root, dir).inspect_err(|_| self.list_templates())
    }

    /// A template to add, and the folder its samples are in: the app's own have none.
    fn read_source(
        &mut self,
        source: TemplateSource,
    ) -> Result<(Template, Option<PathBuf>), String> {
        Ok(match source {
            TemplateSource::Builtin(kit) => (kit.template(), None),
            TemplateSource::Saved(dir) => (self.load_template(&dir)?.template, Some(dir)),
        })
    }

    pub(super) fn apply_template(
        &mut self,
        slot: &mut Option<Session>,
        source: TemplateSource,
        with_samples: bool,
    ) -> Reply {
        let (template, dir) = self.read_source(source)?;
        let added = active(slot)?.apply_template(
            &template,
            dir.as_deref(),
            with_samples,
            &theme::CHANNEL_COLORS,
        )?;
        // The app's own kit is known; what a saved template brought is said.
        let notice = dir.as_deref().map(|dir| {
            let name = shown_name(&template.name, dir);
            let key = if with_samples {
                "worker-template-added"
            } else {
                "worker-template-added-layout"
            };
            let mut parts = vec![i18n::tf(
                key,
                &[
                    ("template", name.as_str().into()),
                    ("count", added.channels.into()),
                ],
            )];
            if added.default_hitnormal {
                parts.push(i18n::t("worker-template-hitnormal"));
            }
            if added.fallback {
                parts.push(i18n::t("worker-template-fallback"));
            }
            if added.sliders {
                parts.push(i18n::t("worker-template-sliders"));
            }
            parts.join(" · ")
        });
        Ok(Some(Outcome::TemplateAdded {
            first: added.first,
            notice,
        }))
    }

    /// Adds one channel of a template, as a template that holds nothing else.
    pub(super) fn apply_template_channel(
        &mut self,
        slot: &mut Option<Session>,
        source: TemplateSource,
        channel: usize,
        with_samples: bool,
    ) -> Reply {
        let (template, dir) = self.read_source(source)?;
        let Some(single) = template.single_channel(channel) else {
            // Its file was changed since it was listed.
            self.list_templates();
            return Err(i18n::t("worker-template-channel-gone"));
        };
        let notice = dir.as_deref().map(|dir| {
            let key = if with_samples {
                "worker-template-channel-added"
            } else {
                "worker-template-channel-added-layout"
            };
            i18n::tf(
                key,
                &[
                    ("channel", single.name.as_str().into()),
                    ("template", shown_name(&template.name, dir).into()),
                ],
            )
        });
        // A sample that can't be read is reported with the template the user knows.
        let single = Template {
            name: template.name,
            ..single
        };
        let added = active(slot)?.apply_template(
            &single,
            dir.as_deref(),
            with_samples,
            &theme::CHANNEL_COLORS,
        )?;
        Ok(Some(Outcome::TemplateAdded {
            first: added.first,
            notice,
        }))
    }

    pub(super) fn save_template(
        &mut self,
        slot: &mut Option<Session>,
        group: Option<GroupId>,
    ) -> Reply {
        let root = self.templates_root()?;
        let setup = active(slot)?.save_template(&root, group)?;
        self.list_templates();
        // The new row says it was saved; only what was left out needs words.
        let notice = (setup.instruments > 0).then(|| setup_notice("worker-template-saved", &setup));
        Ok(Some(Outcome::TemplateSaved {
            name: setup.saved.template.name,
            dir: setup.saved.dir,
            notice,
        }))
    }

    pub(super) fn update_template(&mut self, slot: &mut Option<Session>, dir: &Path) -> Reply {
        let root = self.templates_root()?;
        let updated = active(slot)?.update_template(&root, dir);
        self.list_templates();
        Ok(Some(Outcome::Notice(setup_notice(
            "worker-template-updated",
            &updated?,
        ))))
    }

    pub(super) fn rename_template(&mut self, dir: &Path, name: &str) -> Reply {
        let renamed = template_folder::rename(&self.templates_root()?, dir, name);
        self.list_templates();
        Ok(Some(Outcome::TemplateRenamed {
            old_dir: dir.to_path_buf(),
            new_dir: renamed?,
        }))
    }

    pub(super) fn delete_template(&mut self, dir: &Path) -> Reply {
        let name = self
            .templates
            .templates
            .iter()
            .find(|saved| saved.dir == dir)
            .map_or_else(
                || shown_name("", dir),
                |saved| shown_name(&saved.template.name, &saved.dir),
            );
        let deleted = template_folder::delete(&self.templates_root()?, dir);
        self.list_templates();
        deleted?;
        Ok(Some(Outcome::Notice(i18n::tf(
            "worker-template-deleted",
            &[("template", name.into())],
        ))))
    }

    /// Reads the folder again and says what was found, so a template that was put there
    /// but can't be read doesn't just stay away.
    pub(super) fn rescan_templates(&mut self) -> Reply {
        self.list_templates();
        let mut parts = vec![i18n::tf(
            "worker-templates-found",
            &[("count", self.templates.templates.len().into())],
        )];
        if !self.templates.skipped.is_empty() {
            let shown: Vec<&str> = self
                .templates
                .skipped
                .iter()
                .take(3)
                .map(String::as_str)
                .collect();
            let mut names = shown.join(", ");
            if self.templates.skipped.len() > 3 {
                names.push_str(", …");
            }
            parts.push(i18n::tf(
                "worker-templates-skipped",
                &[
                    ("count", self.templates.skipped.len().into()),
                    ("names", names.into()),
                ],
            ));
            return Ok(Some(Outcome::Warning(parts.join(" · "))));
        }
        Ok(Some(Outcome::Notice(parts.join(" · "))))
    }

    /// Plays a channel's sample with its volume and shaping (D-203). A channel on the
    /// skin's sample plays nothing (D-157).
    pub(super) fn audition_template(
        &mut self,
        slot: &mut Option<Session>,
        dir: &Path,
        channel: usize,
    ) -> Reply {
        let saved = self.load_template(dir)?;
        if let Some(channel) = saved.template.channels.get(channel)
            && let SampleSource::File { path } = &channel.props.sample
        {
            active(slot)?.audition_shaped_file(
                &saved.sample_path(path),
                channel.props.volume,
                &channel.props.sample_fx,
            )?;
        }
        Ok(None)
    }
}

/// What saving did, and how many instrument channels it left out.
fn setup_notice(key: &str, setup: &SavedSetup) -> String {
    let name = shown_name(&setup.saved.template.name, &setup.saved.dir);
    let mut parts = vec![i18n::tf(key, &[("template", name.as_str().into())])];
    if setup.instruments > 0 {
        parts.push(i18n::tf(
            "worker-template-left-out",
            &[("count", setup.instruments.into())],
        ));
    }
    parts.join(" · ")
}
