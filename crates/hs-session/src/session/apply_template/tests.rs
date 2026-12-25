use super::*;
use crate::session::tests::{kick_session, mapset, tone_wav};
use hs_core::project::{DefaultHitnormal, DefaultHitnormalSource};
use hs_core::{Channel, ChannelProps, Edit, FallbackTarget, SampleSource, SliderSample};
use osu_format::{Hitsound, SampleSet};
use std::sync::Arc;

const PALETTE: [&str; 2] = ["#ED8B8F", "#F2BD76"];

/// A project with a Drums group holding Kick, a Piano, and custom project-wide sounds.
fn rack(root: &Path) -> Session {
    let (mut session, _) = kick_session(root);
    for (name, amp) in [("base.wav", 0.3), ("slide.wav", 0.2)] {
        std::fs::write(root.join(name), tone_wav(amp, 2000)).unwrap();
    }
    let base = session.import_audio_whole(&root.join("base.wav")).unwrap();
    let slide = session
        .import_slider_sample(&root.join("slide.wav"))
        .unwrap();
    let mut export = session.project.export.clone();
    export.default_hitnormal = DefaultHitnormal::new(DefaultHitnormalSource::File { path: base });
    export.slider_samples.slide.all = SliderSample::File {
        path: slide,
        volume: 0.5,
    };
    let kick = session.project.channels[0].id;
    let mut props = ChannelProps::from(&session.project.channels[0]);
    props.sample_fx.gain = 1.5;
    session
        .edit(&Edit::Batch {
            edits: vec![
                Edit::SetChannel { id: kick, props },
                Edit::AddGroup {
                    name: "Drums".into(),
                    channels: vec![kick],
                },
                Edit::AddChannel {
                    props: ChannelProps::from(&Channel::instrument(0, "Piano", None)),
                    index: None,
                    events: Vec::new(),
                    notes: Vec::new(),
                },
                Edit::SetFallback {
                    channel: FallbackTarget::Channel(kick),
                },
                Edit::SetExport { export },
            ],
        })
        .unwrap();
    session
}

fn empty_session(root: &Path) -> Session {
    std::fs::create_dir_all(root).unwrap();
    let dir = mapset(root, "2 C - D", &["Easy"]);
    Session::create(Arc::new(|_| {}), &dir, &root.join("p"), None).unwrap()
}

fn sample_files(session: &Session) -> Vec<String> {
    let mut names: Vec<String> = session
        .sample_names()
        .into_iter()
        .map(|n| n.to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_setup_is_saved_and_added_to_another_project() {
    let root = tempfile::tempdir().unwrap();
    let templates = root.path().join("templates");
    let source = rack(root.path());
    let setup = source.save_template(&templates, None).unwrap();
    assert_eq!(setup.instruments, 1, "the piano stays behind");
    let saved = setup.saved;
    assert_eq!(saved.template.name, source.project.name);

    let mut other = empty_session(&root.path().join("other"));
    let before = other.project.clone();
    let added = other
        .apply_template(&saved.template, Some(&saved.dir), true, &PALETTE)
        .unwrap();
    assert_eq!(
        added,
        AppliedTemplate {
            first: 1,
            channels: 1,
            default_hitnormal: true,
            fallback: true,
            sliders: true
        }
    );
    let (kick, from) = (&other.project.channels[0], &source.project.channels[0]);
    assert_eq!(ChannelProps::from(kick), ChannelProps::from(from));
    assert!(kick.events.is_empty());
    assert_eq!(other.project.groups[0].name, "Drums");
    assert_eq!(other.project.fallback, FallbackTarget::Channel(kick.id));
    assert_eq!(other.project.export, source.project.export);
    assert_eq!(sample_files(&other), ["base.wav", "kick.wav", "slide.wav"]);
    // The samples play from the project: the template can go.
    template_folder::delete(&templates, &saved.dir).unwrap();
    let path = match &other.project.channels[0].sample {
        SampleSource::File { path } => path.clone(),
        SampleSource::SkinDefault => panic!("a file"),
    };
    assert!(other.sample_wave(&path).is_some());

    other.step_history(false);
    assert_eq!(other.project.channels, before.channels);
    assert_eq!(other.project.export, before.export);
    assert!(!other.history.can_undo(), "it was one undo step");
}

#[test]
fn a_layout_copies_no_samples() {
    let root = tempfile::tempdir().unwrap();
    let source = rack(root.path());
    let saved = source
        .save_template(&root.path().join("templates"), None)
        .unwrap()
        .saved;
    let mut other = empty_session(&root.path().join("other"));
    let added = other
        .apply_template(&saved.template, Some(&saved.dir), false, &PALETTE)
        .unwrap();
    assert!(!added.default_hitnormal && added.fallback && !added.sliders);
    assert!(sample_files(&other).is_empty());
    let kick = &other.project.channels[0];
    assert_eq!(kick.sample, SampleSource::SkinDefault);
    assert!(kick.sample_fx.is_default());
    assert_eq!(other.project.fallback, FallbackTarget::Channel(kick.id));
}

/// The project-wide sounds a project has already keep the template's out, files and all.
/// One channel of a template brings its own sample and nothing else, as one undo step.
#[test]
fn one_channel_brings_only_its_own_sample() {
    let root = tempfile::tempdir().unwrap();
    let source = rack(root.path());
    let saved = source
        .save_template(&root.path().join("templates"), None)
        .unwrap()
        .saved;
    let kick = saved.template.single_channel(0).unwrap();
    let mut other = empty_session(&root.path().join("other"));
    let before = other.project.clone();
    let added = other
        .apply_template(&kick, Some(&saved.dir), true, &PALETTE)
        .unwrap();
    assert_eq!(added.channels, 1);
    assert!(!added.default_hitnormal && !added.fallback && !added.sliders);
    assert_eq!(sample_files(&other), ["kick.wav"]);
    assert_eq!(
        ChannelProps::from(&other.project.channels[0]),
        ChannelProps::from(&source.project.channels[0])
    );
    assert!(other.project.groups.is_empty());
    assert_eq!(other.project.export, before.export);
    other.step_history(false);
    assert_eq!(other.project.channels, before.channels);
    assert!(!other.history.can_undo(), "it was one undo step");
}

#[test]
fn sounds_that_are_not_used_are_not_copied() {
    let root = tempfile::tempdir().unwrap();
    let source = rack(root.path());
    let saved = source
        .save_template(&root.path().join("templates"), None)
        .unwrap()
        .saved;
    let mut other = empty_session(&root.path().join("other"));
    let mut export = other.project.export.clone();
    export.default_hitnormal = DefaultHitnormal::new(DefaultHitnormalSource::Silent);
    export.slider_samples.tick.all = SliderSample::Silent;
    other.edit(&Edit::SetExport { export }).unwrap();
    let added = other
        .apply_template(&saved.template, Some(&saved.dir), true, &PALETTE)
        .unwrap();
    assert!(!added.default_hitnormal && !added.fallback && !added.sliders);
    assert_eq!(sample_files(&other), ["kick.wav"]);
}

/// D-189: silence that was kept on purpose is kept again.
#[test]
fn kept_silence_is_not_trimmed_on_the_way() {
    let root = tempfile::tempdir().unwrap();
    let mut source = empty_session(root.path());
    let mut samples = vec![0.0f32; 4410];
    samples.extend(vec![0.5; 4410]);
    samples.extend(vec![0.0; 4410]);
    let audio = hs_audio::AudioBuffer {
        sample_rate: 44_100,
        channels: 1,
        samples,
    };
    let bytes = hs_export::wav::encode_pcm16(&audio);
    let file = root.path().join("late.wav");
    std::fs::write(&file, &bytes).unwrap();
    let path = source.import_audio_whole(&file).unwrap();
    let mut channel = Channel::new(0, "Late", SampleSet::Soft, Hitsound::Clap);
    channel.sample = SampleSource::File { path: path.clone() };
    source
        .edit(&Edit::AddChannel {
            props: ChannelProps::from(&channel),
            index: None,
            events: Vec::new(),
            notes: Vec::new(),
        })
        .unwrap();
    let saved = source
        .save_template(&root.path().join("templates"), None)
        .unwrap()
        .saved;
    let mut other = empty_session(&root.path().join("other"));
    other
        .apply_template(&saved.template, Some(&saved.dir), true, &PALETTE)
        .unwrap();
    assert_eq!(std::fs::read(other.root().join(path)).unwrap(), bytes);
}

/// D-212: one bad sample and the project is as it was, its `samples/` folder too.
#[test]
fn a_failed_copy_changes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let source = rack(root.path());
    let saved = source
        .save_template(&root.path().join("templates"), None)
        .unwrap()
        .saved;
    let mut other = empty_session(&root.path().join("other"));
    let own = root.path().join("own.wav");
    std::fs::write(&own, tone_wav(0.9, 500)).unwrap();
    other.import_audio_whole(&own).unwrap();
    let before = other.project.clone();
    let slide = saved.dir.join("samples").join("slide.wav");
    for damage in [Some(&b"not audio"[..]), None] {
        match damage {
            Some(bytes) => std::fs::write(&slide, bytes).unwrap(),
            None => std::fs::remove_file(&slide).unwrap(),
        }
        let error = other
            .apply_template(&saved.template, Some(&saved.dir), true, &PALETTE)
            .unwrap_err();
        assert!(error.contains("slide.wav"), "{error}");
        assert!(error.contains(&saved.template.name), "{error}");
        if damage.is_none() {
            assert!(error.contains("Missing sample"), "{error}");
            assert!(!error.contains("os error"), "{error}");
        }
        assert_eq!(other.project, before);
        assert!(!other.history.can_undo());
        assert_eq!(sample_files(&other), ["own.wav"]);
    }
}

#[test]
fn an_update_takes_the_setup_as_it_is_now() {
    let root = tempfile::tempdir().unwrap();
    let templates = root.path().join("templates");
    let mut source = rack(root.path());
    let saved = source.save_template(&templates, None).unwrap().saved;
    let id = source.project.channels[0].id;
    let mut props = ChannelProps::from(&source.project.channels[0]);
    props.name = "Boom".into();
    source.edit(&Edit::SetChannel { id, props }).unwrap();
    let updated = source.update_template(&templates, &saved.dir).unwrap();
    assert_eq!(updated.instruments, 1);
    assert_eq!(updated.saved.dir, saved.dir);
    assert_eq!(updated.saved.template.name, saved.template.name);
    assert_eq!(updated.saved.template.channels[0].props.name, "Boom");
}

#[test]
fn a_group_is_saved_under_its_name() {
    let root = tempfile::tempdir().unwrap();
    let templates = root.path().join("templates");
    let source = rack(root.path());
    let group = source.project.groups[0].id;
    let setup = source.save_template(&templates, Some(group)).unwrap();
    assert_eq!(setup.saved.template.name, "Drums");
    assert_eq!(setup.instruments, 0);
    assert!(setup.saved.template.slider_samples.is_none());
    assert!(source.save_template(&templates, Some(99)).is_err());
}

#[test]
fn a_rack_of_instruments_has_nothing_to_save() {
    let root = tempfile::tempdir().unwrap();
    let templates = root.path().join("templates");
    let mut session = empty_session(root.path());
    assert!(session.save_template(&templates, None).is_err());
    session
        .edit(&Edit::AddChannel {
            props: ChannelProps::from(&Channel::instrument(0, "Piano", None)),
            index: None,
            events: Vec::new(),
            notes: Vec::new(),
        })
        .unwrap();
    let error = session.save_template(&templates, None).unwrap_err();
    assert!(error.contains("instruments"), "{error}");
    assert!(!templates.exists());
}

/// The channels of a pending import are on screen but not in the project yet.
#[test]
fn nothing_is_saved_while_an_import_waits() {
    let root = tempfile::tempdir().unwrap();
    let templates = root.path().join("templates");
    let mut session = rack(root.path());
    let saved = session.save_template(&templates, None).unwrap().saved;
    let hitsounded = root.path().join("1 A - B").join("A - B (me) [Hard].osu");
    session
        .begin_hitsound_import(&hitsounded, |_| "#ffffff")
        .unwrap();
    for refused in [
        session.save_template(&templates, None),
        session.update_template(&templates, &saved.dir),
    ] {
        assert!(refused.unwrap_err().contains("import"));
    }
    session.cancel_hitsound_import();
    session.save_template(&templates, None).unwrap();
}

/// D-127: a sample on a server the user never chose isn't read to save it.
#[test]
fn samples_on_unknown_servers_are_not_saved() {
    let root = tempfile::tempdir().unwrap();
    let templates = root.path().join("templates");
    let mut session = rack(root.path());
    let id = session.project.channels[0].id;
    let mut props = ChannelProps::from(&session.project.channels[0]);
    props.sample = SampleSource::File {
        path: r"\\hs-test.invalid\share\kick.wav".into(),
    };
    session.edit(&Edit::SetChannel { id, props }).unwrap();
    let error = session.save_template(&templates, None).unwrap_err();
    assert!(error.contains("haven't chosen"), "{error}");
    assert!(!templates.exists());
}

/// D-155: the starter drum kit goes the same way, and has no files.
#[test]
fn a_built_in_template_needs_no_folder() {
    let root = tempfile::tempdir().unwrap();
    let mut session = empty_session(root.path());
    let kit = Template::starter_drum_kit();
    let added = session.apply_template(&kit, None, true, &PALETTE).unwrap();
    assert_eq!((added.first, added.channels), (1, 4));
    let colours: Vec<&str> = session
        .project
        .channels
        .iter()
        .map(|c| c.color.as_str())
        .collect();
    assert_eq!(colours, [PALETTE[0], PALETTE[1], PALETTE[0], PALETTE[1]]);
    session.step_history(false);
    assert!(session.project.channels.is_empty());
}
