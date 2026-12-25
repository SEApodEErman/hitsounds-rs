use super::*;
use crate::{Channel, History};
use serde_json::json;

const PALETTE: [&str; 7] = [
    "#ED8B8F", "#F2BD76", "#79D6A6", "#7FB9F8", "#C4A1F2", "#E7A8D5", "#9ED4D8",
];

fn sample(path: &str) -> SampleSource {
    SampleSource::File { path: path.into() }
}

/// Soft and Drum groups of sample channels, an ungrouped one, and a Keys group that only
/// holds an instrument, over custom project-wide sounds.
fn project() -> Project {
    let mut p = Project::new("Song", "mapset");
    for (name, color, file) in [
        ("Hat", "#111111", Some("samples/hat.wav")),
        ("Clap", "#222222", None),
        ("Piano", "#333333", None),
        ("Kick", "#444444", Some("samples/kick.wav")),
        ("Ride", "#555555", Some("samples/hat.wav")),
    ] {
        let mut channel = if name == "Piano" {
            Channel::instrument(0, name, None)
        } else {
            Channel::new(0, name, SampleSet::Soft, Hitsound::Whistle)
        };
        channel.color = color.into();
        channel.volume = 0.8;
        if let Some(file) = file {
            channel.sample = sample(file);
            channel.sample_fx.gain = 1.5;
        }
        p.add_channel(channel);
    }
    p.channels[0].stacked = Stacked::Mix;
    p.channels[0].events = vec![500];
    p.channels[0].row_height = Some(60);
    for (name, channels) in [("Soft", vec![1, 2]), ("Keys", vec![3]), ("Drum", vec![4])] {
        let name = name.into();
        p.apply(&Edit::AddGroup { name, channels }).unwrap();
    }
    p.fallback = FallbackTarget::Channel(4);
    p.export.default_hitnormal = DefaultHitnormal {
        volume: Some(0.5),
        ..DefaultHitnormal::new(DefaultHitnormalSource::File {
            path: "samples/base.wav".into(),
        })
    };
    p.export.slider_samples.slide.soft = Some(Box::new(SliderSample::File {
        path: "samples/slide.wav".into(),
        volume: 0.7,
    }));
    p
}

fn round_trip(template: &Template) -> Template {
    let text = serde_json::to_string_pretty(template).unwrap();
    Template::from_value(serde_json::from_str(&text).unwrap()).unwrap()
}

fn apply(template: &Template, project: &mut Project, with_samples: bool) -> TemplateEdits {
    let edits = template.to_edits(project, &PALETTE, with_samples);
    project.apply(&edits.edit).unwrap();
    edits
}

#[test]
fn a_rack_survives_saving_and_adding() {
    let source = project();
    let (template, skipped) = Template::from_project(&source, "My rack", None);
    assert_eq!(skipped, 1, "the instrument is left out");
    assert_eq!(template.groups, ["Soft", "Drum"], "and its group with it");
    assert_eq!(round_trip(&template), template);

    let mut target = Project::new("Other", "elsewhere");
    target.add_channel(Channel::new(0, "Own", SampleSet::Drum, Hitsound::Normal));
    let edits = apply(&template, &mut target, true);
    assert_eq!(edits.first, 2);
    assert!(edits.default_hitnormal && edits.fallback && edits.sliders);
    let names: Vec<&str> = target.channels.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Own", "Hat", "Clap", "Kick", "Ride"]);
    for (added, name) in target.channels[1..]
        .iter()
        .zip(["Hat", "Clap", "Kick", "Ride"])
    {
        let from = source.channels.iter().find(|c| c.name == name).unwrap();
        assert_eq!(ChannelProps::from(added), ChannelProps::from(from));
        assert!(added.events.is_empty() && added.row_height.is_none());
        let group = |p: &Project, c: &Channel| c.group.map(|g| p.group(g).unwrap().name.clone());
        assert_eq!(group(&target, added), group(&source, from), "{name}");
    }
    let kick = target.channels[3].id;
    assert_eq!(target.fallback, FallbackTarget::Channel(kick));
    assert_eq!(
        target.export.default_hitnormal,
        source.export.default_hitnormal
    );
    assert_eq!(target.export.slider_samples, source.export.slider_samples);
}

#[test]
fn adding_is_one_undo_step() {
    let (template, _) = Template::from_project(&project(), "t", None);
    let mut target = Project::new("Other", "elsewhere");
    let before = target.clone();
    let mut history = History::default();
    history.record(target.clone());
    apply(&template, &mut target, true);
    assert_eq!(target.channels.len(), 4);
    assert!(history.undo(&mut target));
    assert_eq!(target, before);
}

#[test]
fn a_group_is_saved_without_the_project_wide_sounds() {
    let source = project();
    let soft = source.groups[0].id;
    let (template, skipped) = Template::from_project(&source, "Soft", Some(soft));
    assert_eq!(
        (template.groups.as_slice(), skipped),
        (&["Soft".into()][..], 0)
    );
    assert_eq!(template.channels.len(), 2);
    assert!(template.channels.iter().all(|c| c.group == Some(0)));
    assert!(template.default_hitnormal.is_none() && template.slider_samples.is_none());
    assert!(template.fallback.is_none());
    let keys = source.groups.iter().find(|g| g.name == "Keys").unwrap().id;
    let (empty, skipped) = Template::from_project(&source, "Keys", Some(keys));
    assert_eq!((empty.channels.len(), skipped), (0, 1));
    assert!(empty.check_names().is_err(), "there is nothing to save");
}

#[test]
fn one_channel_is_added_without_its_group_or_the_project_wide_sounds() {
    let (template, _) = Template::from_project(&project(), "My rack", None);
    let hat = template.single_channel(0).unwrap();
    assert_eq!(
        hat,
        Template {
            format_version: FORMAT_VERSION,
            name: "Hat".into(),
            groups: Vec::new(),
            channels: vec![TemplateChannel {
                props: template.channels[0].props.clone(),
                group: None,
            }],
            default_hitnormal: None,
            fallback: TemplateFallback::None,
            slider_samples: None,
        }
    );
    hat.check_names().unwrap();
    assert!(template.single_channel(template.channels.len()).is_none());

    let mut target = Project::new("Other", "elsewhere");
    let edits = apply(&hat, &mut target, true);
    assert!(!edits.default_hitnormal && !edits.fallback && !edits.sliders);
    assert_eq!(target.channels.len(), 1);
    assert_eq!(target.channels[0].sample, sample("samples/hat.wav"));
    assert!(target.groups.is_empty() && target.fallback.is_none());

    // Without its sample it keeps its slot and colour, on the skin's sound unshaped.
    apply(&hat, &mut target, false);
    let layout = &target.channels[1];
    assert_eq!(layout.color, "#111111");
    assert_eq!(layout.sample, SampleSource::SkinDefault);
    assert_eq!(layout.sample_fx, SampleFx::default());
}

#[test]
fn an_instrument_can_not_be_the_saved_fallback() {
    // The app refuses one, but a hand-edited project can hold it.
    let mut source = project();
    source.fallback = FallbackTarget::Channel(3);
    let (template, _) = Template::from_project(&source, "t", None);
    assert_eq!(template.fallback, TemplateFallback::None);
}

#[test]
fn without_samples_keeps_layout_and_channel_fallback() {
    let (template, _) = Template::from_project(&project(), "t", None);
    let mut target = Project::new("Other", "elsewhere");
    let edits = apply(&template, &mut target, false);
    assert!(!edits.default_hitnormal && edits.fallback && !edits.sliders);
    for channel in &target.channels {
        assert_eq!(channel.sample, SampleSource::SkinDefault);
        assert!(channel.sample_fx.is_default(), "D-203");
        assert_eq!(channel.volume, 0.8);
    }
    assert_eq!(target.channels[0].stacked, Stacked::Mix);
    assert_eq!(target.groups.len(), 2);
    assert_eq!(target.export, Project::new("", "").export);
    // Channel-based fallback is pure layout wiring, so it survives without samples (D-216).
    let kick = target.channels[2].id;
    assert_eq!(target.fallback, FallbackTarget::Channel(kick));

    // A DefaultHitnormal fallback is still skipped without samples.
    let mut dh_fallback = template.clone();
    dh_fallback.fallback = TemplateFallback::DefaultHitnormal;
    let mut blank = Project::new("Blank", "elsewhere");
    let edits = apply(&dh_fallback, &mut blank, false);
    assert!(!edits.default_hitnormal && !edits.fallback && !edits.sliders);
    assert!(blank.fallback.is_none());

    // A target with custom empty-object silence keeps its own setting.
    let mut silent = Project::new("Silent", "elsewhere");
    silent.export.default_hitnormal = DefaultHitnormal::new(DefaultHitnormalSource::Silent);
    let edits = apply(&template, &mut silent, false);
    assert!(!edits.fallback);
    assert!(silent.fallback.is_none());
}

#[test]
fn fallback_only_template_reports_fallback_without_default_hitnormal() {
    let mut source = project();
    source.export.default_hitnormal = DefaultHitnormal::default();
    let (template, _) = Template::from_project(&source, "t", None);
    let mut target = Project::new("Other", "elsewhere");
    let edits = apply(&template, &mut target, true);
    assert!(!edits.default_hitnormal && edits.fallback && edits.sliders);
}

#[test]
fn the_projects_own_sounds_are_kept() {
    let (template, _) = Template::from_project(&project(), "t", None);
    // Its own hitnormal keeps the fallback off too, and the other way round.
    let mut own_hitnormal = Project::new("Other", "elsewhere");
    own_hitnormal.export.default_hitnormal = DefaultHitnormal::new(DefaultHitnormalSource::Silent);
    let before = own_hitnormal.export.default_hitnormal.clone();
    let edits = apply(&template, &mut own_hitnormal, true);
    assert!(!edits.default_hitnormal && !edits.fallback && edits.sliders);
    assert_eq!(own_hitnormal.export.default_hitnormal, before);
    assert!(own_hitnormal.fallback.is_none());

    let mut own_fallback = Project::new("Other", "elsewhere");
    let id = own_fallback.add_channel(Channel::new(0, "A", SampleSet::Soft, Hitsound::Normal));
    own_fallback.fallback = FallbackTarget::Channel(id);
    let edits = apply(&template, &mut own_fallback, true);
    assert!(!edits.default_hitnormal && !edits.fallback);
    assert_eq!(own_fallback.fallback, FallbackTarget::Channel(id));
    assert_eq!(
        own_fallback.export.default_hitnormal,
        DefaultHitnormal::default()
    );

    let mut own_sliders = Project::new("Other", "elsewhere");
    own_sliders.export.slider_samples.tick.all = SliderSample::Silent;
    let before = own_sliders.export.slider_samples.clone();
    let edits = apply(&template, &mut own_sliders, true);
    assert!(edits.default_hitnormal && edits.fallback && !edits.sliders);
    assert_eq!(own_sliders.export.slider_samples, before);
}

#[test]
fn the_starter_kit_has_four_distinct_slots() {
    let kit = BuiltinTemplate::StarterDrumKit.template();
    kit.check_names().unwrap();
    let slots: Vec<_> = kit
        .channels
        .iter()
        .map(|c| (c.props.name.as_str(), c.props.sample_set, c.props.hitsound))
        .collect();
    assert_eq!(
        slots,
        [
            ("Kick", SampleSet::Drum, Hitsound::Normal),
            ("Snare", SampleSet::Normal, Hitsound::Clap),
            ("Hat", SampleSet::Soft, Hitsound::Whistle),
            ("Finish", SampleSet::Soft, Hitsound::Finish),
        ]
    );
}

/// D-155: the kit takes the palette's unused colours first, then goes round again.
#[test]
fn channels_without_a_colour_get_unused_ones_first() {
    let kit = Template::starter_drum_kit();
    let mut target = Project::new("Other", "elsewhere");
    let mut own = Channel::new(0, "Own", SampleSet::Soft, Hitsound::Normal);
    own.color = PALETTE[1].to_lowercase();
    target.add_channel(own);
    apply(&kit, &mut target, true);
    apply(&kit, &mut target, true);
    let colours: Vec<&str> = target.channels[1..]
        .iter()
        .map(|c| c.color.as_str())
        .collect();
    assert_eq!(
        colours,
        [0, 2, 3, 4, 5, 6, 0, 1].map(|i| PALETTE[i]),
        "in palette order, unused ones first"
    );
    // A template's own colours count as used, and are kept.
    let mut mixed = kit;
    mixed.channels[0].props.color = PALETTE[0].into();
    let mut target = Project::new("Other", "elsewhere");
    apply(&mixed, &mut target, true);
    let colours: Vec<&str> = target.channels.iter().map(|c| c.color.as_str()).collect();
    assert_eq!(colours, [0, 1, 2, 3].map(|i| PALETTE[i]));
}

#[test]
fn the_json_holds_only_what_was_set() {
    let kit = serde_json::to_value(Template::starter_drum_kit()).unwrap();
    let kick = &kit["channels"][0];
    assert!(kick["props"].get("kind").is_none() && kick["props"].get("instrument").is_none());
    for key in ["groups", "default_hitnormal", "fallback", "slider_samples"] {
        assert!(kit.get(key).is_none(), "{key}");
    }
    let (template, _) = Template::from_project(&project(), "t", None);
    let rack = serde_json::to_value(template).unwrap();
    assert_eq!(rack["fallback"], json!({ "channel": 2 }));
}

#[test]
fn a_newer_template_is_refused_even_if_it_does_not_read() {
    let newer = json!({ "format_version": 2, "racks": [] });
    let refused = Template::from_value(newer).unwrap_err();
    assert!(matches!(refused, TemplateError::TooNew { found: 2 }));
    let missing = Template::from_value(json!({ "name": "x", "channels": [] }));
    assert!(matches!(missing, Err(TemplateError::Json(_))));
}

#[test]
fn unsafe_and_damaged_templates_are_refused() {
    let good = serde_json::to_value(Template::from_project(&project(), "t", None).0).unwrap();
    Template::from_value(good.clone()).unwrap();
    let outside = "../../kick.wav";
    let file = |path: &str| json!({ "kind": "file", "path": path });
    for (pointer, value) in [
        ("/channels", json!([])),
        ("/channels/0/props/sample", file(outside)),
        ("/channels/0/props/sample", file(r"C:\Windows\kick.wav")),
        ("/channels/0/props/sample", file(r"\\server\share\kick.wav")),
        ("/channels/0/props/sample", file("samples/nul.wav")),
        ("/channels/0/props/sample_set", json!("auto")),
        ("/channels/0/group", json!(9)),
        ("/fallback", json!({ "channel": 4 })),
        ("/default_hitnormal/source/file/path", json!(outside)),
        ("/slider_samples/slide/soft/path", json!(outside)),
    ] {
        let mut bad = good.clone();
        *bad.pointer_mut(pointer).expect(pointer) = value.clone();
        assert!(
            matches!(Template::from_value(bad), Err(TemplateError::Unsafe(_))),
            "{pointer} = {value}"
        );
    }
    for (key, value) in [
        ("kind", json!("instrument")),
        (
            "instrument",
            json!({ "kind": "sound_font", "path": "a.sf2", "bank": 0, "preset": 0 }),
        ),
    ] {
        let mut bad = good.clone();
        bad["channels"][0]["props"][key] = value;
        assert!(Template::from_value(bad).is_err(), "{key}");
    }
}

#[test]
fn a_hand_edited_template_is_brought_into_range() {
    let mut value = serde_json::to_value(Template::starter_drum_kit()).unwrap();
    value["groups"] = json!(["Empty", "Drums", "Also empty"]);
    value["channels"][0]["group"] = json!(1);
    value["channels"][0]["props"]["volume"] = json!(7.0);
    value["channels"][0]["props"]["color"] = json!("red");
    value["channels"][0]["props"]["sample_fx"] = json!({ "gain": 99.0 });
    let template = Template::from_value(value).unwrap();
    assert_eq!(template.groups, ["Drums"], "a group always has a channel");
    assert_eq!(template.channels[0].group, Some(0));
    let props = &template.channels[0].props;
    assert_eq!((props.volume, props.sample_fx.gain), (1.0, 4.0));
    assert_eq!(props.color, "", "not a colour, so one is picked");
}

#[test]
fn every_file_can_be_moved() {
    let (mut template, _) = Template::from_project(&project(), "t", None);
    let names = |t: &Template| -> Vec<String> {
        t.files()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    };
    let all = ["hat.wav", "kick.wav", "hat.wav", "base.wav", "slide.wav"];
    assert_eq!(names(&template), all);
    template
        .map_files(|p| Ok::<_, ()>(Path::new("moved").join(p.file_name().unwrap())))
        .unwrap();
    assert_eq!(names(&template), all);
    assert!(template.files().all(|p| p.starts_with("moved")));
    assert_eq!(template.map_files(|_| Err("gone")), Err("gone"));
}
