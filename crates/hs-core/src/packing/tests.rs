use super::*;
use crate::project::DefaultHitnormalSource;

#[test]
fn set_clashes_name_the_top_channel_and_the_ones_merged_into_its_set() {
    use crate::{Channel, ProjectedHit};
    let mut p = Project::new("t", ".");
    for (name, set, sound) in [
        ("Kick", SampleSet::Normal, Hitsound::Normal),
        ("Pad", SampleSet::Soft, Hitsound::Normal),
        ("Clap", SampleSet::Drum, Hitsound::Clap),
        ("Hat", SampleSet::Soft, Hitsound::Whistle),
        ("Kick 2", SampleSet::Normal, Hitsound::Normal),
    ] {
        p.add_channel(Channel::new(0, name, set, sound));
    }
    let ids: Vec<ChannelId> = p.channels.iter().map(|c| c.id).collect();
    // Events sit at times of their own (`time * 10 - 1`), not the object's time.
    let hit = |time: Ms, rows: &[usize]| ProjectedHit {
        time,
        target: Target::Edge(time as usize),
        channels: rows.iter().map(|&r| ids[r]).collect(),
        kind: HitKind::Matched,
        events: rows.iter().map(|&r| (ids[r], time * 10 - 1)).collect(),
    };
    let projection = Projection {
        hits: vec![
            hit(1, &[1, 0]),       // soft hitnormal under a normal one: merged
            hit(2, &[3, 2]),       // soft whistle under a drum clap: merged
            hit(3, &[1, 2]),       // soft hitnormal, drum clap: two kinds, no clash
            hit(4, &[0, 4]),       // two normal hitnormals: the same set
            hit(5, &[4, 1, 3, 2]), // both kinds at once
        ],
        warnings: Vec::new(),
    };
    let clashes = set_clashes(&p, &projection);
    let summary: Vec<_> = clashes
        .iter()
        .map(|c| (c.time, c.additions, c.winner, c.merged.clone()))
        .collect();
    assert_eq!(
        summary,
        [
            (1, false, ids[0], vec![ids[1]]),
            (2, true, ids[2], vec![ids[3]]),
            (5, false, ids[1], vec![ids[4]]),
            (5, true, ids[2], vec![ids[3]]),
        ]
    );
    // Only the merged channels' events, for the editor's marks (D-134).
    let events: Vec<_> = clashes.iter().map(|c| c.events.clone()).collect();
    assert_eq!(
        events,
        [
            vec![(ids[1], 9)],
            vec![(ids[3], 19)],
            vec![(ids[4], 49)],
            vec![(ids[3], 49)]
        ]
    );
}

/// Kick (drum hitnormal), snare (normal hitclap) and hat (drum hitwhistle), with the
/// hat's *when stacked* rule, and hits at 1: kick + hat, 2: snare + hat, 3: hat alone,
/// 4: kick + snare + hat (D-178).
fn drum_kit(hat: Stacked) -> (Project, Projection) {
    use crate::{Channel, ProjectedHit};
    let mut p = Project::new("t", ".");
    for (name, set, sound, file) in [
        ("Kick", SampleSet::Drum, Hitsound::Normal, "kick.wav"),
        ("Snare", SampleSet::Normal, Hitsound::Clap, "snare.wav"),
        ("Hat", SampleSet::Drum, Hitsound::Whistle, "hat.wav"),
    ] {
        let mut c = Channel::new(0, name, set, sound);
        c.sample = SampleSource::File { path: file.into() };
        if name == "Hat" {
            c.stacked = hat;
        }
        p.add_channel(c);
    }
    let ids: Vec<ChannelId> = p.channels.iter().map(|c| c.id).collect();
    let hit = |time: Ms, rows: &[usize]| ProjectedHit {
        time,
        target: Target::Edge(time as usize),
        channels: rows.iter().map(|&r| ids[r]).collect(),
        kind: HitKind::Matched,
        events: rows.iter().map(|&r| (ids[r], time)).collect(),
    };
    let projection = Projection {
        hits: vec![
            hit(1, &[0, 2]),
            hit(2, &[1, 2]),
            hit(3, &[2]),
            hit(4, &[0, 1, 2]),
        ],
        warnings: Vec::new(),
    };
    (p, projection)
}

fn resolved(p: &Project, projection: &Projection) -> Vec<ResolvedPackage> {
    packages_for(p, projection)
        .iter()
        .map(|pkg| {
            resolve(
                pkg,
                &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
                SampleSet::Soft,
            )
        })
        .collect()
}

fn files(r: &ResolvedPackage, slot: &str) -> Vec<String> {
    r.requirement
        .slots
        .get(slot)
        .map_or_else(Vec::new, |mixes| {
            mixes
                .iter()
                .filter_map(|m| match &m.source {
                    Source::File { path, .. } => Some(path.display().to_string()),
                    _ => None,
                })
                .collect()
        })
}

#[test]
fn a_mixed_channel_joins_the_top_channels_sample_and_plays_its_own_slot_alone() {
    // The tester's case: hats absorbed into the kick or snare, Drum hitwhistle alone,
    // so the map still sounds right with beatmap hitsounds off.
    let (p, projection) = drum_kit(Stacked::Mix);
    let r = resolved(&p, &projection);
    // Kick + hat: one drum hitnormal holding both, no whistle.
    assert!(!r[0].whistle && !r[0].clap);
    assert_eq!(files(&r[0], "drum-hitnormal"), ["hat.wav", "kick.wav"]);
    assert!(!r[0].requirement.slots.contains_key("drum-hitwhistle"));
    // Snare + hat: the hat rides in the clap.
    assert!(r[1].clap && !r[1].whistle);
    assert_eq!(files(&r[1], "normal-hitclap"), ["hat.wav", "snare.wav"]);
    // Hat alone: its own Drum hitwhistle.
    assert!(r[2].whistle);
    assert_eq!(r[2].addition_set, SampleSet::Drum);
    assert_eq!(files(&r[2], "drum-hitwhistle"), ["hat.wav"]);
    // Kick + snare + hat: into the top channel, the kick.
    assert!(r[3].clap && !r[3].whistle);
    assert_eq!(files(&r[3], "drum-hitnormal"), ["hat.wav", "kick.wav"]);
    assert_eq!(files(&r[3], "normal-hitclap"), ["snare.wav"]);
    // No set merge to warn about: the hat takes no set of its own there (D-125).
    assert!(set_clashes(&p, &projection).is_empty());
}

#[test]
fn a_dropped_channel_is_silent_under_a_higher_one_and_plays_alone() {
    let (p, projection) = drum_kit(Stacked::Drop);
    let r = resolved(&p, &projection);
    assert!(!r[0].whistle);
    assert_eq!(files(&r[0], "drum-hitnormal"), ["kick.wav"]);
    assert!(r[1].clap && !r[1].whistle);
    assert_eq!(files(&r[1], "normal-hitclap"), ["snare.wav"]);
    assert!(r[2].whistle);
    assert_eq!(files(&r[2], "drum-hitwhistle"), ["hat.wav"]);
}

#[test]
fn keep_is_the_hierarchy_merge_as_before() {
    // D-09: the hat whistles on every hit, in the set of the top addition.
    let (p, projection) = drum_kit(Stacked::Keep);
    let r = resolved(&p, &projection);
    assert!(r.iter().all(|r| r.whistle));
    assert_eq!(files(&r[1], "normal-hitwhistle"), ["hat.wav"]);
    assert_eq!(files(&r[0], "drum-hitwhistle"), ["hat.wav"]);
}

#[test]
fn stacked_hits_name_the_channel_they_went_under() {
    let (p, projection) = drum_kit(Stacked::Mix);
    let ids: Vec<ChannelId> = p.channels.iter().map(|c| c.id).collect();
    let marks: Vec<_> = stacked_hits(&p, &projection)
        .into_iter()
        .map(|h| (h.event, h.rule, h.under))
        .collect();
    assert_eq!(
        marks,
        [
            ((ids[2], 1), Stacked::Mix, ids[0]),
            ((ids[2], 2), Stacked::Mix, ids[1]),
            ((ids[2], 4), Stacked::Mix, ids[0]),
        ]
    );
    let (p, projection) = drum_kit(Stacked::Keep);
    assert!(stacked_hits(&p, &projection).is_empty());
}

#[test]
fn a_level_curve_sets_a_channels_share_inside_a_mix_and_its_lone_volume() {
    // D-179: the hat's level steps to 50 % at 8 ms, which the hits at 3 and 4 see 5 ms
    // ahead (D-171). Inside a mix with the kick its share halves; alone at 3 its
    // level sets the greenline, costing no new file.
    let (mut p, projection) = drum_kit(Stacked::Keep);
    p.channels[2].level = crate::VolumeEnvelope::new(vec![
        crate::VolumePoint {
            time: 0,
            volume: 100,
            curve: crate::Curve::Step,
        },
        crate::VolumePoint {
            time: 8,
            volume: 50,
            curve: crate::Curve::Step,
        },
    ]);
    let r = resolved(&p, &projection);
    let share = |r: &ResolvedPackage, slot: &str| {
        r.requirement.slots[slot]
            .iter()
            .map(|m| m.gain_pct)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        share(&r[0], "drum-hitwhistle"),
        [100],
        "before the point, full share"
    );
    assert_eq!(
        (r[2].volume, share(&r[2], "drum-hitwhistle")),
        (50, vec![100])
    );
    assert_eq!(
        share(&r[3], "normal-hitwhistle"),
        [50],
        "in a mix, half its share"
    );
    assert_eq!(
        r[3].volume, 100,
        "the loudest sample still sets the greenline"
    );
    assert!((p.channels[2].gain_at(2) - 1.0).abs() < 1e-6);
    assert!((p.channels[2].gain_at(3) - 0.5).abs() < 1e-6);
    let json = serde_json::to_value(&p).unwrap();
    assert_eq!(json["channels"][2]["level"].as_array().unwrap().len(), 2);
    assert!(
        json["channels"][0].get("level").is_none(),
        "no curve is not written"
    );
    assert_eq!(Project::from_value(json).unwrap(), p);
}

#[test]
fn stacked_rules_survive_the_project_file() {
    let (p, _) = drum_kit(Stacked::Mix);
    let json = serde_json::to_value(&p).unwrap();
    assert_eq!(json["channels"][2]["stacked"], "mix");
    assert!(
        json["channels"][0].get("stacked").is_none(),
        "keep is not written"
    );
    assert_eq!(Project::from_value(json).unwrap(), p);
}

fn sample(priority: usize, set: SampleSet, sound: Hitsound, file: &str) -> PackedSample {
    PackedSample {
        priority,
        set,
        sound,
        source: Source::File {
            path: file.into(),
            fx: None,
        },
        volume: 1.0,
    }
}

fn pkg(time: Ms, samples: Vec<PackedSample>) -> Package {
    Package {
        time,
        target: Target::Edge(0),
        samples,
        default_hitnormal: false,
    }
}

#[test]
fn lower_hitnormal_mixes_into_upper_set() {
    // normal-hitnormal is above soft-hitnormal: both end up in normal-hitnormal.
    let p = pkg(
        0,
        vec![
            sample(0, SampleSet::Normal, Hitsound::Normal, "kick.wav"),
            sample(1, SampleSet::Soft, Hitsound::Normal, "pad.wav"),
        ],
    );
    let r = resolve(
        &p,
        &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
        SampleSet::Auto,
    );
    assert_eq!(r.normal_set, SampleSet::Normal);
    let slot = &r.requirement.slots["normal-hitnormal"];
    assert_eq!(slot.len(), 2);
    assert!(!r.requirement.slots.contains_key("soft-hitnormal"));
}

#[test]
fn addition_clash_uses_top_addition_set() {
    // drum-hitclap above soft-hitwhistle: additions become drum, whistle goes to drum-hitwhistle.
    let p = pkg(
        0,
        vec![
            sample(0, SampleSet::Soft, Hitsound::Normal, "n.wav"),
            sample(1, SampleSet::Drum, Hitsound::Clap, "snare.wav"),
            sample(2, SampleSet::Soft, Hitsound::Whistle, "hat.wav"),
        ],
    );
    let r = resolve(
        &p,
        &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
        SampleSet::Auto,
    );
    assert_eq!(
        (r.normal_set, r.addition_set),
        (SampleSet::Soft, SampleSet::Drum)
    );
    assert!(r.clap && r.whistle && !r.finish);
    assert!(r.requirement.slots.contains_key("drum-hitwhistle"));
    assert!(r.requirement.slots.contains_key("drum-hitclap"));
}

#[test]
fn addition_only_gets_skin_normal_of_addition_set() {
    let p = pkg(
        0,
        vec![sample(0, SampleSet::Drum, Hitsound::Clap, "snare.wav")],
    );
    let r = resolve(
        &p,
        &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
        SampleSet::Auto,
    );
    assert_eq!(r.normal_set, SampleSet::Drum);
    let normal = &r.requirement.slots["drum-hitnormal"];
    assert!(!CustomIndex::needs_file("drum-hitnormal", normal));
}

#[test]
fn addition_only_with_several_additions_adds_one_skin_hitnormal() {
    // OQ-1: several additions at once must not stack hitnormals.
    let p = pkg(
        0,
        vec![
            sample(0, SampleSet::Drum, Hitsound::Clap, "snare.wav"),
            sample(1, SampleSet::Soft, Hitsound::Whistle, "hat.wav"),
            sample(2, SampleSet::Normal, Hitsound::Finish, "crash.wav"),
        ],
    );
    let r = resolve(
        &p,
        &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
        SampleSet::Auto,
    );
    let normal_slots: Vec<_> = r
        .requirement
        .slots
        .iter()
        .filter(|(k, _)| k.ends_with("-hitnormal"))
        .collect();
    assert_eq!(normal_slots.len(), 1);
    let (key, mixes) = normal_slots[0];
    assert_eq!(key, "drum-hitnormal");
    assert_eq!(mixes.len(), 1);
    assert!(
        !CustomIndex::needs_file(key, mixes),
        "plain skin hitnormal needs no file"
    );
}

#[test]
fn addition_only_takes_the_fixed_hitnormal_set() {
    // D-78: a normal-set crash over a soft-hitnormal project default.
    let p = pkg(
        0,
        vec![
            sample(0, SampleSet::Normal, Hitsound::Finish, "crash.wav"),
            sample(1, SampleSet::Soft, Hitsound::Clap, "snare.wav"),
        ],
    );
    let r = resolve(
        &p,
        &DefaultHitnormal::new(DefaultHitnormalSource::SkinSoft),
        SampleSet::Auto,
    );
    assert_eq!(
        (r.normal_set, r.addition_set),
        (SampleSet::Soft, SampleSet::Normal)
    );
    let normal = &r.requirement.slots["soft-hitnormal"];
    assert!(
        !CustomIndex::needs_file("soft-hitnormal", normal),
        "plain skin hitnormal needs no file"
    );
    assert!(!r.requirement.slots.contains_key("normal-hitnormal"));
    assert!(r.requirement.slots.contains_key("normal-hitfinish"));
    assert!(
        r.requirement.slots.contains_key("normal-hitclap"),
        "additions still share the top addition set"
    );
}

#[test]
fn addition_only_takes_the_difficultys_set() {
    // D-91: a lone drum clap on a soft greenline plays over soft-hitnormal.
    let p = pkg(
        0,
        vec![sample(0, SampleSet::Drum, Hitsound::Clap, "snare.wav")],
    );
    let r = resolve(
        &p,
        &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
        SampleSet::Soft,
    );
    assert_eq!(
        (r.normal_set, r.addition_set),
        (SampleSet::Soft, SampleSet::Drum)
    );
    let normal = &r.requirement.slots["soft-hitnormal"];
    assert!(
        !CustomIndex::needs_file("soft-hitnormal", normal),
        "plain skin hitnormal needs no file"
    );
    assert!(r.requirement.slots.contains_key("drum-hitclap"));

    // A real hitnormal channel still wins.
    let with_kick = pkg(
        0,
        vec![
            sample(0, SampleSet::Drum, Hitsound::Clap, "snare.wav"),
            sample(1, SampleSet::Normal, Hitsound::Normal, "kick.wav"),
        ],
    );
    let r = resolve(
        &with_kick,
        &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
        SampleSet::Soft,
    );
    assert_eq!(r.normal_set, SampleSet::Normal);

    // Without a difficulty (the base layer) it is the skin's hitnormal of the
    // additions' set (D-31).
    let r = resolve(
        &p,
        &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
        SampleSet::Auto,
    );
    assert_eq!(r.normal_set, SampleSet::Drum);
}

#[test]
fn a_fixed_hitnormal_set_leaves_real_hitnormals_alone() {
    let p = pkg(
        0,
        vec![
            sample(0, SampleSet::Normal, Hitsound::Finish, "crash.wav"),
            sample(1, SampleSet::Drum, Hitsound::Normal, "kick.wav"),
        ],
    );
    let r = resolve(
        &p,
        &DefaultHitnormal::new(DefaultHitnormalSource::SkinSoft),
        SampleSet::Auto,
    );
    assert_eq!(
        (r.normal_set, r.addition_set),
        (SampleSet::Drum, SampleSet::Normal)
    );
    let normal = &r.requirement.slots["drum-hitnormal"];
    assert_eq!(
        normal.len(),
        1,
        "no skin hitnormal is added under a real one"
    );
}

#[test]
fn compatible_requirements_share_an_index() {
    let a = resolve(
        &pkg(
            0,
            vec![sample(0, SampleSet::Soft, Hitsound::Normal, "kick.wav")],
        ),
        &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
        SampleSet::Auto,
    );
    let b = resolve(
        &pkg(
            10,
            vec![
                sample(0, SampleSet::Soft, Hitsound::Normal, "kick.wav"),
                sample(1, SampleSet::Soft, Hitsound::Clap, "snare.wav"),
            ],
        ),
        &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
        SampleSet::Auto,
    );
    let c = resolve(
        &pkg(
            20,
            vec![sample(0, SampleSet::Soft, Hitsound::Normal, "other.wav")],
        ),
        &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
        SampleSet::Auto,
    );
    let reqs: Vec<_> = [&a, &b, &c].iter().map(|r| r.requirement.clone()).collect();
    let schema = build_schema(&reqs, None, false, 1, &BTreeSet::new());
    assert_eq!(schema.len(), 2);
    let idx = assign(&[a, b, c], &schema).unwrap();
    assert_eq!(idx[0], idx[1]);
    assert_ne!(idx[1], idx[2]);
}

mod instruments {
    use super::*;
    use crate::instrument::{Kit, KitVariant, MiddleC, Note, VariantRule};
    use crate::{Channel, InstrumentSource, projection};

    fn piano() -> InstrumentSource {
        let keys = [(60, "C5.wav"), (64, "E5.wav"), (67, "G5.wav")];
        InstrumentSource::Kit(Kit {
            library_path: "lib/Piano".into(),
            name: "Piano".into(),
            middle_c: Some(MiddleC::C5),
            variants: vec![KitVariant {
                name: String::new(),
                length_ms: 900,
                keys: keys.iter().map(|&(k, f)| (k, f.to_string())).collect(),
            }],
            variant_rule: VariantRule::ByLength,
            cut_at_note_end: false,
        })
    }

    fn n(time: Ms, key: u8, volume: f32) -> Note {
        Note {
            time,
            key,
            length: 400,
            volume,
        }
    }

    /// Packages of the base layer with a Piano channel (volume 0.8) holding `notes`.
    fn packages(notes: Vec<Note>) -> Vec<Package> {
        let mut p = Project::new("t", ".");
        let mut c = Channel::instrument(0, "Piano", Some(piano()));
        c.volume = 0.8;
        c.add_notes(notes);
        p.add_channel(c);
        let (_, projection) = projection::base_view(&p, None);
        packages_for(&p, &projection)
    }

    fn file(sample: &PackedSample) -> String {
        match &sample.source {
            Source::File { path, .. } => path.file_name().unwrap().to_string_lossy().into_owned(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_chord_is_one_package_with_one_sample_per_note() {
        let pkgs = packages(vec![
            n(1000, 60, 1.0),
            n(1000, 64, 0.5),
            n(1000, 67, 0.5),
            n(2000, 60, 1.0),
        ]);
        assert_eq!(pkgs.len(), 2);
        let chord = &pkgs[0];
        assert_eq!(
            chord.samples.iter().map(file).collect::<Vec<_>>(),
            vec!["C5.wav", "E5.wav", "G5.wav"]
        );
        assert!(
            chord
                .samples
                .iter()
                .all(|s| (s.set, s.sound) == (SampleSet::Soft, Hitsound::Whistle))
        );
        assert_eq!(
            chord.samples.iter().map(|s| s.volume).collect::<Vec<_>>(),
            vec![0.8, 0.4, 0.4]
        );

        // All on the channel's slot, with the quieter notes at half the loudest.
        let r = resolve(
            chord,
            &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
            SampleSet::Soft,
        );
        assert_eq!(r.volume, 80);
        let whistle = &r.requirement.slots["soft-hitwhistle"];
        assert_eq!(
            whistle.iter().map(|m| m.gain_pct).collect::<Vec<_>>(),
            vec![100, 50, 50]
        );
    }

    #[test]
    fn gains_keep_the_exact_percent() {
        let pkgs = packages(vec![n(1000, 60, 1.0), n(1000, 64, 0.33)]);
        let r = resolve(
            &pkgs[0],
            &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
            SampleSet::Soft,
        );
        let gains: Vec<u8> = r.requirement.slots["soft-hitwhistle"]
            .iter()
            .map(|m| m.gain_pct)
            .collect();
        assert_eq!(gains, vec![100, 33]);
    }

    #[test]
    fn a_lone_note_sets_the_greenline_volume_and_needs_no_mix() {
        let quiet = packages(vec![n(1000, 60, 0.5)]);
        let loud = packages(vec![n(1000, 60, 1.0)]);
        let (rq, rl) = (
            resolve(
                &quiet[0],
                &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
                SampleSet::Soft,
            ),
            resolve(
                &loud[0],
                &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
                SampleSet::Soft,
            ),
        );
        assert_eq!((rq.volume, rl.volume), (40, 80));
        // Same file at full relative gain: one requirement, so one custom index.
        assert_eq!(rq.requirement, rl.requirement);
    }

    #[test]
    fn a_missing_key_makes_no_sound() {
        let pkgs = packages(vec![n(1000, 61, 1.0), n(1000, 60, 1.0)]);
        assert_eq!(
            pkgs[0].samples.iter().map(file).collect::<Vec<_>>(),
            vec!["C5.wav"]
        );
    }

    #[test]
    fn a_difficulty_hears_every_moment_that_lands_on_its_object() {
        // A chord drawn 3 ms apart: two moments, both matched to the circle at 1000.
        let mut p = Project::new("t", ".");
        let mut c = Channel::instrument(0, "Piano", Some(piano()));
        c.add_notes([n(1000, 60, 1.0), n(1003, 64, 1.0), n(1400, 67, 1.0)]);
        p.add_channel(c);
        let timeline = crate::DiffTimeline {
            edges: vec![crate::Edge {
                time: 1000,
                kind: crate::EdgeKind::Circle,
                object: 0,
                edge: 0,
                slides: 0,
                object_duration_ms: 0.0,
                point_set: SampleSet::Soft,
                combo_number: 1,
            }],
            ..crate::DiffTimeline::default()
        };
        let projection = projection::project(&p, &crate::DiffProfile::new("a.osu", "A"), &timeline);
        let pkgs = packages_for(&p, &projection);
        assert_eq!(
            pkgs[0].samples.iter().map(file).collect::<Vec<_>>(),
            vec!["C5.wav", "E5.wav"]
        );
        assert!(
            projection
                .warnings
                .iter()
                .any(|w| matches!(w, crate::Warning::Orphaned { time: 1400, .. }))
        );
    }
}

#[test]
fn needs_file_skips_matching_skin_slider_at_full_gain() {
    let mix = |source, gain_pct| BTreeSet::from([SourceMix { source, gain_pct }]);
    let matching = mix(
        Source::SkinSlider {
            set: SampleSet::Soft,
            sound: SliderSound::Slide,
        },
        100,
    );
    assert!(!CustomIndex::needs_file("soft-sliderslide", &matching));
    assert!(CustomIndex::needs_file("normal-sliderslide", &matching));
    assert!(CustomIndex::needs_file("soft-sliderwhistle", &matching));

    let quiet = mix(
        Source::SkinSlider {
            set: SampleSet::Soft,
            sound: SliderSound::Slide,
        },
        80,
    );
    assert!(CustomIndex::needs_file("soft-sliderslide", &quiet));
    assert!(CustomIndex::needs_file(
        "soft-sliderslide",
        &mix(Source::Silent, 100)
    ));
    assert!(CustomIndex::needs_file(
        "soft-sliderslide",
        &mix(
            Source::File {
                path: "samples/s.wav".into(),
                fx: None,
            },
            100
        ),
    ));
}

#[test]
fn quieter_samples_are_baked_relative_to_loudest() {
    let mut quiet = sample(1, SampleSet::Soft, Hitsound::Clap, "snare.wav");
    quiet.volume = 0.4;
    let mut loud = sample(0, SampleSet::Soft, Hitsound::Normal, "kick.wav");
    loud.volume = 0.8;
    let r = resolve(
        &pkg(0, vec![loud, quiet]),
        &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
        SampleSet::Auto,
    );
    assert_eq!(r.volume, 80);
    let clap = r.requirement.slots["soft-hitclap"].iter().next().unwrap();
    assert_eq!(clap.gain_pct, 50);
}

#[test]
fn a_schema_saved_with_rounded_gains_takes_the_exact_ones() {
    // D-207: index 1 was exported when 47 % was kept as 45 %.
    let mix = |path: &str, gain_pct| {
        BTreeSet::from([SourceMix {
            source: Source::File {
                path: path.into(),
                fx: None,
            },
            gain_pct,
        }])
    };
    let index = |index, slots: &[(&str, &BTreeSet<SourceMix>)]| CustomIndex {
        index,
        slots: slots
            .iter()
            .map(|&(k, v)| (k.to_owned(), v.clone()))
            .collect(),
    };
    let kick = mix("kick.wav", 100);
    let hat = |gain| mix("hat.wav", gain);
    let previous = [
        index(
            Some(1),
            &[("drum-hitnormal", &kick), ("soft-hitwhistle", &hat(45))],
        ),
        index(Some(2), &[("soft-hitwhistle", &hat(100))]),
    ];
    let needs = [
        index(
            None,
            &[("drum-hitnormal", &kick), ("soft-hitwhistle", &hat(47))],
        ),
        index(None, &[("soft-hitwhistle", &hat(100))]),
    ];
    let want = vec![
        index(
            Some(1),
            &[("drum-hitnormal", &kick), ("soft-hitwhistle", &hat(47))],
        ),
        index(Some(2), &[("soft-hitwhistle", &hat(100))]),
    ];
    for growth in [true, false] {
        let schema = build_schema(&needs, Some(&previous), growth, 1, &BTreeSet::new());
        assert_eq!(schema, want, "growth {growth}");
    }
    // A mix still needed, or one at another gain altogether, is left alone.
    let mut both = needs.to_vec();
    both.push(index(None, &[("soft-hitwhistle", &hat(45))]));
    assert_eq!(exact_gains(&previous, &both), previous);
    let other = [index(None, &[("soft-hitwhistle", &hat(60))])];
    assert_eq!(exact_gains(&previous, &other), previous);
}

#[test]
fn optimize_does_not_drop_both_indices_covering_a_shared_requirement() {
    let req = |slots: &[(&str, &str)]| -> CustomIndex {
        let mut ci = CustomIndex::default();
        for &(slot, file) in slots {
            let mut set = BTreeSet::new();
            set.insert(SourceMix {
                source: Source::File {
                    path: file.into(),
                    fx: None,
                },
                gain_pct: 100,
            });
            ci.slots.insert(slot.into(), set);
        }
        ci
    };
    let reqs = vec![
        req(&[("a", "1")]),
        req(&[("b", "1")]),
        req(&[("c", "1")]),
        req(&[("b", "1"), ("c", "1")]),
        req(&[("a", "2"), ("b", "1")]),
        req(&[("a", "2"), ("c", "1")]),
        req(&[("a", "1"), ("b", "2"), ("c", "2")]),
        req(&[("a", "2"), ("b", "1"), ("c", "2")]),
        req(&[("a", "2"), ("b", "2"), ("c", "1")]),
    ];
    let schema = build_schema(&reqs, None, true, 1, &BTreeSet::new());
    for r in &reqs {
        assert!(
            schema.iter().any(|c| c.fits(r)),
            "uncovered requirement: {r:?}"
        );
    }
}

#[test]
fn build_schema_without_growth_still_renumbers_reserved_and_unassigned() {
    let prev = CustomIndex {
        index: Some(2),
        ..CustomIndex::default()
    };
    let unassigned = CustomIndex {
        index: None,
        ..CustomIndex::default()
    };
    let reserved: BTreeSet<u32> = [2].into_iter().collect();
    let schema = build_schema(&[], Some(&[prev, unassigned]), false, 1, &reserved);
    assert!(schema.iter().all(|c| c.index.is_some()));
    assert!(schema.iter().all(|c| c.index != Some(2)));
}

#[test]
fn compact_pool_deduplicates_equivalent_paths() {
    let mut a = CustomIndex::default();
    a.slots.insert(
        "soft-hitnormal".into(),
        BTreeSet::from([SourceMix {
            source: Source::File {
                path: "samples/kick.wav".into(),
                fx: None,
            },
            gain_pct: 100,
        }]),
    );
    let mut b = CustomIndex::default();
    b.slots.insert(
        "soft-hitnormal".into(),
        BTreeSet::from([SourceMix {
            source: Source::File {
                path: "samples\\kick.wav".into(),
                fx: None,
            },
            gain_pct: 100,
        }]),
    );
    let schema = build_schema(&[a, b], None, true, 1, &BTreeSet::new());
    #[cfg(windows)]
    assert_eq!(
        schema.len(),
        1,
        "slash and backslash paths merge on Windows"
    );
    #[cfg(not(windows))]
    assert_eq!(schema.len(), 2);
}

fn custom_default(set: SampleSet, volume: Option<f32>, merge: bool) -> DefaultHitnormal {
    DefaultHitnormal {
        source: DefaultHitnormalSource::File {
            path: "samples/soft-hn.wav".into(),
        },
        sample_set: set,
        volume,
        merge_with_hitnormals: merge,
    }
}

fn custom_hn() -> Source {
    Source::File {
        path: "samples/soft-hn.wav".into(),
        fx: None,
    }
}

#[test]
fn one_file_shaped_two_ways_is_two_indices() {
    // C1, D-203: the pool keys a file on its path and its shaping.
    let shaped = |gain: f32| {
        let fx = crate::SampleFx {
            gain,
            ..crate::SampleFx::default()
        };
        let mut ci = CustomIndex::default();
        ci.slots.insert(
            "soft-hitnormal".into(),
            BTreeSet::from([SourceMix {
                source: Source::File {
                    path: "samples/kick.wav".into(),
                    fx: fx.to_key(),
                },
                gain_pct: 100,
            }]),
        );
        ci
    };
    let reqs = [shaped(1.0), shaped(2.0), shaped(1.5), shaped(2.0)];
    let schema = build_schema(&reqs, None, true, 1, &BTreeSet::new());
    assert_eq!(schema.len(), 3, "plain, x2 and x1.5 each need a file");
    let packages: Vec<ResolvedPackage> = reqs
        .iter()
        .enumerate()
        .map(|(i, r)| ResolvedPackage {
            time: i as Ms * 100,
            target: Target::Edge(i),
            normal_set: SampleSet::Soft,
            addition_set: SampleSet::Soft,
            whistle: false,
            finish: false,
            clap: false,
            volume: 100,
            requirement: r.clone(),
        })
        .collect();
    let idx = assign(&packages, &schema).unwrap();
    assert_ne!(idx[0], idx[1]);
    assert_ne!(idx[1], idx[2]);
    assert_eq!(idx[1], idx[3]);
}

#[test]
fn a_shaped_channel_packs_its_fx_key() {
    let (mut p, projection) = drum_kit(Stacked::Keep);
    p.channels[0].sample_fx.gain = 2.0;
    let pkgs = packages_for(&p, &projection);
    let kick = &pkgs[0].samples[0];
    assert!(matches!(&kick.source, Source::File { fx: Some(k), .. } if k.gain_pct == 200));
    let hat = &pkgs[0].samples[1];
    assert!(matches!(&hat.source, Source::File { fx: None, .. }));
}

#[test]
fn a_custom_default_hitnormal_plays_under_lone_additions_in_its_set() {
    // D-202: a soft custom file under a drum clap on a normal greenline.
    let clap = pkg(
        0,
        vec![sample(0, SampleSet::Drum, Hitsound::Clap, "snare.wav")],
    );
    let r = resolve(
        &clap,
        &custom_default(SampleSet::Soft, None, false),
        SampleSet::Normal,
    );
    assert_eq!(
        (r.normal_set, r.addition_set),
        (SampleSet::Soft, SampleSet::Drum)
    );
    let normal = &r.requirement.slots["soft-hitnormal"];
    assert_eq!(
        normal.iter().cloned().collect::<Vec<_>>(),
        vec![SourceMix {
            source: custom_hn(),
            gain_pct: 100
        }]
    );
    assert_eq!(r.volume, 100, "a matched volume leaves the moment alone");
    // An Auto set follows the difficulty, like `Difficulty`.
    let r = resolve(
        &clap,
        &custom_default(SampleSet::Auto, None, false),
        SampleSet::Normal,
    );
    assert_eq!(r.normal_set, SampleSet::Normal);
    assert!(
        r.requirement.slots["normal-hitnormal"]
            .iter()
            .any(|m| m.source == custom_hn())
    );
}

#[test]
fn a_fixed_default_volume_takes_part_in_the_moment() {
    let mut quiet = sample(0, SampleSet::Drum, Hitsound::Clap, "snare.wav");
    quiet.volume = 0.4;
    let p = pkg(0, vec![quiet]);
    // Louder than the clap: it sets the greenline and the clap mixes in below it.
    let r = resolve(
        &p,
        &custom_default(SampleSet::Soft, Some(0.8), false),
        SampleSet::Soft,
    );
    assert_eq!(r.volume, 80);
    assert_eq!(
        r.requirement.slots["drum-hitclap"]
            .iter()
            .next()
            .unwrap()
            .gain_pct,
        50
    );
    assert_eq!(
        r.requirement.slots["soft-hitnormal"]
            .iter()
            .next()
            .unwrap()
            .gain_pct,
        100
    );
    // Quieter than the clap: baked in at its share.
    let r = resolve(
        &p,
        &custom_default(SampleSet::Soft, Some(0.2), false),
        SampleSet::Soft,
    );
    assert_eq!(r.volume, 40);
    assert_eq!(
        r.requirement.slots["soft-hitnormal"]
            .iter()
            .next()
            .unwrap()
            .gain_pct,
        50
    );
}

#[test]
fn layering_under_real_hitnormals_is_opt_in() {
    let mut kick = sample(0, SampleSet::Drum, Hitsound::Normal, "kick.wav");
    kick.volume = 0.5;
    let p = pkg(0, vec![kick]);
    let off = resolve(
        &p,
        &custom_default(SampleSet::Soft, None, false),
        SampleSet::Soft,
    );
    assert_eq!(off.requirement.slots["drum-hitnormal"].len(), 1);
    let on = resolve(
        &p,
        &custom_default(SampleSet::Soft, None, true),
        SampleSet::Soft,
    );
    // Into the winning drum slot, at full share; the moment's volume is the kick's.
    assert_eq!(on.normal_set, SampleSet::Drum);
    assert_eq!(on.volume, 50);
    let slot = &on.requirement.slots["drum-hitnormal"];
    assert!(slot.contains(&SourceMix {
        source: custom_hn(),
        gain_pct: 100
    }));
    assert!(!on.requirement.slots.contains_key("soft-hitnormal"));
    // A fixed volume never raises the moment: capped at the loudest hit.
    let fixed = resolve(
        &p,
        &custom_default(SampleSet::Soft, Some(1.0), true),
        SampleSet::Soft,
    );
    assert_eq!(fixed.volume, 50);
    assert!(
        fixed.requirement.slots["drum-hitnormal"]
            .iter()
            .any(|m| m.source == custom_hn() && m.gain_pct == 100)
    );
    // Silence is never layered.
    let silent = DefaultHitnormal {
        source: DefaultHitnormalSource::Silent,
        merge_with_hitnormals: true,
        ..DefaultHitnormal::default()
    };
    assert_eq!(
        resolve(&p, &silent, SampleSet::Soft).requirement.slots["drum-hitnormal"].len(),
        1
    );
    // Not in the package, so set clashes and stacking never see it.
    assert_eq!(p.samples.len(), 1);
}

#[test]
fn an_empty_object_plays_the_default_hitnormal_in_its_own_set() {
    // D-202: a default hitnormal fallback on a normal greenline.
    use crate::ProjectedHit;
    let mut project = Project::new("t", ".");
    project.export.default_hitnormal = custom_default(SampleSet::Soft, Some(0.6), false);
    let projection = Projection {
        hits: vec![ProjectedHit {
            time: 500,
            target: Target::Edge(0),
            channels: Vec::new(),
            kind: HitKind::Fallback,
            events: Vec::new(),
        }],
        warnings: Vec::new(),
    };
    let pkgs = packages_for(&project, &projection);
    assert!(pkgs[0].default_hitnormal && pkgs[0].samples.is_empty());
    let r = resolve(
        &pkgs[0],
        &project.export.default_hitnormal,
        SampleSet::Normal,
    );
    assert_eq!(
        (r.normal_set, r.addition_set),
        (SampleSet::Soft, SampleSet::Soft)
    );
    assert!(!r.whistle && !r.finish && !r.clap);
    assert_eq!(r.volume, 60);
    assert_eq!(
        r.requirement.slots["soft-hitnormal"]
            .iter()
            .cloned()
            .collect::<Vec<_>>(),
        vec![SourceMix {
            source: custom_hn(),
            gain_pct: 100
        }]
    );
    assert!(set_clashes(&project, &projection).is_empty());
    // A skin default plays the difficulty's own hitnormal at full volume.
    let skin = resolve(&pkgs[0], &DefaultHitnormal::default(), SampleSet::Drum);
    assert_eq!((skin.normal_set, skin.volume), (SampleSet::Drum, 100));
    assert!(!CustomIndex::needs_file(
        "drum-hitnormal",
        &skin.requirement.slots["drum-hitnormal"]
    ));
}
