use super::*;
use hs_core::{Channel, SampleSource};
use osu_format::{Hitsound, OsuDocument};

fn file(path: &str) -> SourceMix {
    SourceMix {
        source: Source::File {
            path: path.into(),
            fx: None,
        },
        gain_pct: 100,
    }
}

fn skin(set: SampleSet, sound: Hitsound) -> SourceMix {
    SourceMix {
        source: Source::Skin { set, sound },
        gain_pct: 100,
    }
}

fn project() -> Project {
    let mut p = Project::new("t", ".");
    let mut kick = Channel::new(0, "Kick", SampleSet::Drum, Hitsound::Normal);
    kick.sample = SampleSource::File {
        path: "samples/kick.wav".into(),
    };
    kick.events = vec![1000, 2000];
    p.add_channel(kick);
    let mut snare = Channel::new(0, "Snare", SampleSet::Drum, Hitsound::Clap);
    snare.sample = SampleSource::File {
        path: "samples/snare.wav".into(),
    };
    snare.volume = 0.5;
    snare.events = vec![2000, 3000];
    p.add_channel(snare);
    p
}

#[test]
fn volume_envelope_scales_greenlines_without_new_samples() {
    use hs_core::{Curve, VolumePoint};
    let flat = project();
    let mut ramped = project();
    // 100 % at 1000 ms, ramping to 50 % at 3000 ms (D-44).
    ramped.volume = hs_core::VolumeEnvelope::new(vec![
        VolumePoint {
            time: 1000,
            volume: 100,
            curve: Curve::Linear,
        },
        VolumePoint {
            time: 3000,
            volume: 50,
            curve: Curve::Linear,
        },
    ]);
    let (a, b) = (
        DiffPlan::for_base(&flat, None),
        DiffPlan::for_base(&ramped, None),
    );
    let volumes = |p: &DiffPlan| p.resolved.iter().map(|r| r.volume).collect::<Vec<_>>();
    assert_eq!(volumes(&a), vec![100, 100, 50]);
    assert_eq!(volumes(&b), vec![100, 75, 25], "greenlines follow the ramp");
    let mixes = |p: &DiffPlan| {
        p.resolved
            .iter()
            .map(|r| r.requirement.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(mixes(&a), mixes(&b), "the sample content is unchanged");

    // Preview hears the same scaling: the 2000 ms kick plays at 75 % x 0.8.
    let hits = preview(&ramped, None).unwrap();
    assert!((hits[1].sounds[0].gain - 0.75 * 0.8).abs() < 1e-6);
}

#[test]
fn a_volume_point_up_to_5_ms_after_a_hit_sets_its_greenline() {
    use hs_core::{Curve, VolumePoint};
    // A tester's map: the object sits at 4406 (beat 16 at 4406.64 ms, truncated)
    // and the 70 % point at 4407. Stable reads the greenline at hit + 5 ms, so the
    // envelope is read there too and the hit gets 70 %, not the 40 % before it
    // (D-171).
    let mut p = Project::new("t", ".");
    let mut kick = Channel::new(0, "Kick", SampleSet::Drum, Hitsound::Normal);
    kick.sample = SampleSource::File {
        path: "samples/kick.wav".into(),
    };
    kick.events = vec![4380, 4406, 4440, 4480];
    p.add_channel(kick);
    let step = |time, volume| VolumePoint {
        time,
        volume,
        curve: Curve::Step,
    };
    p.volume = hs_core::VolumeEnvelope::new(vec![
        step(3452, 40),
        step(4407, 70),
        step(4445, 30),
        step(4486, 80),
    ]);
    let plan = DiffPlan::for_base(&p, None);
    let volumes = plan.resolved.iter().map(|r| r.volume).collect::<Vec<_>>();
    // 4380 + 5 is before the 70 % point, 4440 + 5 reaches the 30 % point exactly,
    // and 4480 + 5 stops 1 ms short of the 80 % one.
    assert_eq!(volumes, vec![40, 70, 30, 30]);
}

#[test]
fn base_preview_plays_merged_content_at_stable_gains() {
    let hits = preview(&project(), None).unwrap();
    assert_eq!(
        hits.iter().map(|h| h.time).collect::<Vec<_>>(),
        vec![1000, 2000, 3000]
    );

    // Kick alone: one hitnormal at 100 % x 0.8.
    assert_eq!(
        hits[0].sounds,
        vec![PreviewSound {
            content: BTreeSet::from([file("samples/kick.wav")]),
            gain: 0.8,
            generated: true,
            end_ms: None
        }]
    );

    // Kick + half-volume snare: greenline at 100 %, snare baked in at 50 %.
    let snare_half = SourceMix {
        source: Source::File {
            path: "samples/snare.wav".into(),
            fx: None,
        },
        gain_pct: 50,
    };
    assert_eq!(
        hits[1].sounds[1],
        PreviewSound {
            content: BTreeSet::from([snare_half]),
            gain: 0.85,
            generated: true,
            end_ms: None
        }
    );

    // Snare alone (addition only): the skin's drum-hitnormal plays under it (D-31),
    // and the greenline carries the snare's 50 %.
    assert_eq!(
        hits[2].sounds[0].content,
        BTreeSet::from([skin(SampleSet::Drum, Hitsound::Normal)])
    );
    assert!((hits[2].sounds[0].gain - 0.5 * 0.8).abs() < 1e-6);
    assert_eq!(
        hits[2].sounds[1].content,
        BTreeSet::from([file("samples/snare.wav")])
    );
}

#[test]
fn a_level_ramp_inside_a_mix_costs_an_index_per_new_level() {
    // D-179: kick and snare together four times. Flat, that is one mix and one
    // index; with the snare's level ramping down, each new share is a new mix.
    use hs_core::{Curve, DiffProfile, Edge, EdgeKind, VolumePoint};
    let mut p = project();
    let times = [1000, 2000, 3000, 4000];
    p.channels[0].events = times.to_vec();
    p.channels[1].events = times.to_vec();
    p.channels[1].volume = 1.0;
    let profile = DiffProfile::new("hard.osu", "Hard");
    let timeline = DiffTimeline {
        edges: times
            .iter()
            .enumerate()
            .map(|(i, &time)| Edge {
                time,
                kind: EdgeKind::Circle,
                object: i,
                edge: 0,
                slides: 0,
                object_duration_ms: 0.0,
                point_set: SampleSet::Soft,
                combo_number: (i + 1) as u32,
            })
            .collect(),
        ..Default::default()
    };
    let count = |p: &Project| custom_index_count(p, [(&profile, &timeline)]);
    assert_eq!(count(&p), 1);
    p.channels[1].level = hs_core::VolumeEnvelope::new(vec![
        VolumePoint {
            time: 995,
            volume: 100,
            curve: Curve::Linear,
        },
        VolumePoint {
            time: 3995,
            volume: 20,
            curve: Curve::Linear,
        },
    ]);
    // Shares 100, 73, 47 and 20 %: four mixes.
    assert_eq!(count(&p), 4);
    // With *Base hitsounds only* the export writes the base difficulty alone, and
    // the count follows it (D-95).
    let mut only_base = profile.clone();
    only_base.enabled = false;
    p.export.base_hitsound_diff = true;
    assert_eq!(custom_index_count(&p, [(&only_base, &timeline)]), 4);
    p.export.base_hitsound_diff = false;
    assert_eq!(custom_index_count(&p, [(&only_base, &timeline)]), 0);
}

#[test]
fn a_snare_mixed_when_stacked_rides_in_the_kick_and_claps_alone() {
    // D-178: with the snare on *mix*, the kick + snare moment is one drum hitnormal
    // holding both (the snare at its 50 % share), with no clap flag; alone, the snare
    // plays its own drum hitclap. Export packs from the same plan.
    let mut p = project();
    p.channels[1].stacked = hs_core::Stacked::Mix;
    let hits = preview(&p, None).unwrap();
    let snare_half = SourceMix {
        source: Source::File {
            path: "samples/snare.wav".into(),
            fx: None,
        },
        gain_pct: 50,
    };
    assert_eq!(
        hits[1].sounds,
        vec![PreviewSound {
            content: BTreeSet::from([file("samples/kick.wav"), snare_half]),
            gain: 0.8,
            generated: true,
            end_ms: None
        }]
    );
    assert_eq!(
        hits[2].sounds.len(),
        2,
        "alone, the snare claps over a hitnormal"
    );
    assert_eq!(
        hits[2].sounds[1].content,
        BTreeSet::from([file("samples/snare.wav")])
    );
    let plan = DiffPlan::for_base(&p, None);
    assert!(!plan.resolved[1].clap && plan.resolved[2].clap);
    // On *drop*, the kick plays alone there.
    p.channels[1].stacked = hs_core::Stacked::Drop;
    let hits = preview(&p, None).unwrap();
    assert_eq!(
        hits[1].sounds[0].content,
        BTreeSet::from([file("samples/kick.wav")])
    );
    assert_eq!(hits[1].sounds.len(), 1);
}

#[test]
fn a_fixed_hitnormal_set_plays_under_lone_additions_in_preview() {
    // D-78: the snare alone at 3000 ms gets the project's soft-hitnormal, not the
    // drum-hitnormal of its own set, and the snare keeps its drum slot.
    let mut p = project();
    p.export.default_hitnormal =
        hs_core::DefaultHitnormal::new(hs_core::DefaultHitnormalSource::SkinSoft);
    let hits = preview(&p, None).unwrap();
    assert_eq!(
        hits[2].sounds[0].content,
        BTreeSet::from([skin(SampleSet::Soft, Hitsound::Normal)])
    );
    let plan = DiffPlan::for_base(&p, None);
    assert_eq!(
        (plan.resolved[2].normal_set, plan.resolved[2].addition_set),
        (SampleSet::Soft, SampleSet::Drum)
    );
    // The kick's own drum hitnormal is untouched where it plays.
    assert_eq!(plan.resolved[1].normal_set, SampleSet::Drum);
}

#[test]
fn a_lone_addition_plays_over_the_difficultys_hitnormal() {
    // D-91: the snare alone at 3000 ms sits on a soft greenline, so it plays over
    // the skin's soft-hitnormal, not the drum-hitnormal of its own set.
    let p = project();
    let doc = OsuDocument::parse(
        "osu file format v14

[General]
SampleSet: Normal

[TimingPoints]
0,500,4,2,0,60,1,0

[HitObjects]
0,0,1000,1,0,0:0:0:0:
0,0,2000,1,0,0:0:0:0:
0,0,3000,1,0,0:0:0:0:
",
    );
    let timeline = DiffTimeline::from_document(&doc).unwrap();
    let objects = doc.hit_objects().unwrap();
    let points = doc.timing_points().unwrap();
    let profile = DiffProfile::new("d.osu", "D");
    let hits = preview(
        &p,
        Some(&PreviewDiff {
            profile: &profile,
            timeline: &timeline,
            objects: &objects,
            points: &points,
            general_set: SampleSet::Normal,
        }),
    )
    .unwrap();
    assert_eq!(
        hits[2].sounds[0].content,
        BTreeSet::from([skin(SampleSet::Soft, Hitsound::Normal)])
    );
    assert_eq!(
        hits[2].sounds[1].content,
        BTreeSet::from([file("samples/snare.wav")])
    );
    let plan = DiffPlan::for_diff(&p, &profile, timeline);
    assert_eq!(
        (plan.resolved[2].normal_set, plan.resolved[2].addition_set),
        (SampleSet::Soft, SampleSet::Drum)
    );
    // The kick's own drum hitnormal still plays where it is.
    assert_eq!(plan.resolved[1].normal_set, SampleSet::Drum);
}

#[test]
fn muted_channels_are_left_out_of_the_preview_only() {
    let mut p = project();
    p.channels[0].muted = true;
    let hits = preview(&p, None).unwrap();
    // 1000 had only the kick: nothing plays there at all.
    assert_eq!(
        hits.iter().map(|h| h.time).collect::<Vec<_>>(),
        vec![2000, 3000]
    );
    // 2000 is now the snare alone.
    assert_eq!(
        hits[0].sounds[1].content,
        BTreeSet::from([file("samples/snare.wav")])
    );
}

#[test]
fn solo_silences_everything_else() {
    let mut p = project();
    p.channels[0].solo = true;
    let hits = preview(&p, None).unwrap();
    assert_eq!(
        hits.iter().map(|h| h.time).collect::<Vec<_>>(),
        vec![1000, 2000]
    );
    assert_eq!(hits[1].sounds.len(), 1);
}

#[test]
fn slider_slides_keep_the_difficultys_set_after_a_hit() {
    // D-79: the slider (sets 0:0) follows the soft greenline, even though its head
    // gets the project's drum kick.
    let p = project();
    let doc = OsuDocument::parse(
        "osu file format v14\n\n[General]\nSampleSet: None\n\n[Difficulty]\nSliderMultiplier:1\nSliderTickRate:1\n\n[TimingPoints]\n0,500,4,2,0,80,1,0\n\n[HitObjects]\n0,0,1000,2,0,L|100:0,1,100,0|0,0:0|0:0,0:0:0:0:\n",
    );
    let timeline = DiffTimeline::from_document(&doc).unwrap();
    let objects = doc.hit_objects().unwrap();
    let points = doc.timing_points().unwrap();
    let profile = DiffProfile::new("d.osu", "D");
    let hits = preview(
        &p,
        Some(&PreviewDiff {
            profile: &profile,
            timeline: &timeline,
            objects: &objects,
            points: &points,
            general_set: SampleSet::Normal,
        }),
    )
    .unwrap();
    let slides: Vec<_> = hits
        .iter()
        .flat_map(|h| &h.sounds)
        .filter(|s| s.end_ms.is_some())
        .collect();
    assert!(!slides.is_empty());
    for slide in slides {
        assert_eq!(
            slide.content,
            single(Source::SkinSlider {
                set: SampleSet::Soft,
                sound: SliderSound::Slide,
            })
        );
    }
}

#[test]
fn an_empty_object_after_a_custom_snare_stays_on_its_index() {
    // D-81, the case from the first hands-on pass: a lone custom snare gets an
    // index, and the empty object after it plays the skin's soft-hitnormal at that
    // index, since the index has no soft-hitnormal of its own. So no greenline
    // goes back to index 0.
    let mut p = Project::new("t", ".");
    let mut snare = Channel::new(0, "Snare", SampleSet::Drum, Hitsound::Clap);
    snare.sample = SampleSource::File {
        path: "samples/snare.wav".into(),
    };
    snare.events = vec![1000];
    p.add_channel(snare);
    let doc = OsuDocument::parse(
        "osu file format v14\n\n[General]\nSampleSet: Soft\n\n[TimingPoints]\n0,500,4,2,0,60,1,0\n\n[HitObjects]\n0,0,1000,1,0,0:0:0:0:\n0,0,1500,1,0,0:0:0:0:\n",
    );
    let timeline = DiffTimeline::from_document(&doc).unwrap();
    let profile = DiffProfile::new("d.osu", "D");
    let plan = DiffPlan::for_diff(&p, &profile, timeline.clone());
    let schema = build_schema([&plan], &[], &p.export, &BTreeSet::new());
    let indices = packing::assign(&plan.resolved, &schema).unwrap();
    let hits = plan.written_hits(Some(&profile), &indices);
    let mut objects = doc.hit_objects().unwrap();
    let mut points = doc.timing_points().unwrap();
    crate::write_hits::apply_hits(
        &timeline,
        &mut objects,
        &mut points,
        &hits,
        &schema,
        SampleSet::Soft,
    );
    assert_eq!(points.len(), 2, "{points:?}");
    assert_ne!(points[1].sample_index, 0);

    let objects = doc.hit_objects().unwrap();
    let points = doc.timing_points().unwrap();
    let hits = preview(
        &p,
        Some(&PreviewDiff {
            profile: &profile,
            timeline: &timeline,
            objects: &objects,
            points: &points,
            general_set: SampleSet::Soft,
        }),
    )
    .unwrap();
    assert_eq!(
        hits[1]
            .sounds
            .iter()
            .map(|s| s.content.clone())
            .collect::<Vec<_>>(),
        vec![BTreeSet::from([skin(SampleSet::Soft, Hitsound::Normal)])]
    );
}

#[test]
fn diff_preview_plays_fallback_and_reset_edges() {
    let mut p = project();
    let fb = p.add_channel(Channel::new(
        0,
        "Fallback",
        SampleSet::Soft,
        Hitsound::Normal,
    ));
    let doc = OsuDocument::parse(
        "osu file format v14\n\n[General]\nSampleSet: Normal\n\n[TimingPoints]\n0,500,4,1,3,60,1,0\n\n[HitObjects]\n0,0,1000,1,0,0:0:0:0:\n0,0,1500,1,8,3:3:0:0:\n",
    );
    let timeline = DiffTimeline::from_document(&doc).unwrap();
    let objects = doc.hit_objects().unwrap();
    let points = doc.timing_points().unwrap();
    let mut profile = DiffProfile::new("d.osu", "D");
    let view = |profile: &DiffProfile| {
        preview(
            &p,
            Some(&PreviewDiff {
                profile,
                timeline: &timeline,
                objects: &objects,
                points: &points,
                general_set: SampleSet::Normal,
            }),
        )
        .unwrap()
    };

    // No fallback: the object at 1500 is reset to a plain hit on the skin's samples
    // (its old clap is gone), at the volume of the hit before it. Its set is the
    // difficulty's own (the redline's normal), not the drum kick's before it (D-79).
    let hits = view(&profile);
    assert_eq!(
        hits[1].sounds,
        vec![PreviewSound {
            content: BTreeSet::from([skin(SampleSet::Normal, Hitsound::Normal)]),
            gain: 0.8,
            generated: false,
            end_ms: None
        }]
    );

    // With a fallback channel it plays the fallback's soft-hitnormal instead.
    profile.fallback = hs_core::FallbackTarget::Channel(fb);
    let hits = view(&profile);
    assert_eq!(
        hits[1].sounds,
        vec![PreviewSound {
            content: BTreeSet::from([skin(SampleSet::Soft, Hitsound::Normal)]),
            gain: 0.8,
            generated: false,
            end_ms: None
        }]
    );
}

#[test]
fn slider_body_plays_reports_override_project_default_and_mapset_origins() {
    let dir = tempfile::tempdir().unwrap();
    let mapset = dir.path().join("mapset");
    let proj_dir = dir.path().join("proj");
    std::fs::create_dir_all(&mapset).unwrap();
    std::fs::create_dir_all(&proj_dir).unwrap();
    // Existing mapset files on index 16: 44-byte blank slide + >1024 B whistle.
    std::fs::write(mapset.join("normal-sliderslide16.wav"), vec![0u8; 44]).unwrap();
    std::fs::write(mapset.join("normal-sliderwhistle16.ogg"), vec![1u8; 2048]).unwrap();

    let text = "\
osu file format v14

[General]
SampleSet: Soft
Mode: 0

[Difficulty]
SliderMultiplier: 1
SliderTickRate: 1

[TimingPoints]
0,500,4,2,1,100,1,0
1000,-100,4,2,16,80,0,0
1020,-100,4,1,16,50,0,0

[HitObjects]
0,0,1000,2,2,L|200:0,1,200,0|0,0:0|0:0,0:0:0:0:
0,0,3000,2,0,L|100:0,1,100,0|0,0:0|0:0,0:0:0:0:
";
    let doc = OsuDocument::parse(text);
    let timeline = DiffTimeline::from_document(&doc).unwrap();
    let objects = doc.hit_objects().unwrap();
    let points = doc.timing_points().unwrap();
    let mut p = Project::new("test", mapset.clone());
    let mut ch = Channel::new(0, "Kick", SampleSet::Soft, Hitsound::Normal);
    ch.sample = SampleSource::File {
        path: "samples/kick.wav".into(),
    };
    ch.events = vec![3000];
    p.add_channel(ch);
    p.export.slider_samples.slide.all = SliderSample::File {
        path: "samples/default_slide.wav".into(),
        volume: 0.8,
    };
    let mut profile = DiffProfile::new("d.osu", "D");
    profile.overrides.push(hs_core::Override::SliderBody {
        slider_time: 3000,
        sample_set: SampleSet::Auto,
        whistle: true,
        slide: Some(SliderSample::Silent),
        whistle_sample: Some(SliderSample::File {
            path: "samples/custom_whistle.wav".into(),
            volume: 0.75,
        }),
    });

    let (_, plays) = preview_in_project_with_sliders(
        &p,
        Some(&PreviewDiff {
            profile: &profile,
            timeline: &timeline,
            objects: &objects,
            points: &points,
            general_set: SampleSet::Soft,
        }),
        None,
        &proj_dir,
    )
    .unwrap();

    // Slider at 1000: no override, empty head, switches to Normal idx 16 at 1020 ->
    // reports mapset silent slide + mapset whistle file.
    let s1 = &plays[&1000];
    assert_eq!(s1.set, SampleSet::Normal);
    assert!(s1.whistle);
    assert_eq!(
        s1.slide,
        ResolvedSliderSample::Silent {
            from: SliderSampleOrigin::Mapset
        }
    );
    assert!(matches!(
        &s1.whistle_sample,
        Some(ResolvedSliderSample::File { path, from: SliderSampleOrigin::Mapset, .. })
            if path.ends_with("normal-sliderwhistle16.ogg")
    ));

    // Slider at 3000: explicit SliderBody override -> reports Override origins.
    let s2 = &plays[&3000];
    assert!(s2.whistle);
    assert_eq!(
        s2.slide,
        ResolvedSliderSample::Silent {
            from: SliderSampleOrigin::Override
        }
    );
    assert_eq!(
        s2.whistle_sample,
        Some(ResolvedSliderSample::File {
            path: "samples/custom_whistle.wav".into(),
            volume_pct: 75,
            from: SliderSampleOrigin::Override,
        })
    );
}
