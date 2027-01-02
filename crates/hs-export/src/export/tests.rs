use super::*;
use super::{
    hitsound_diff::{base_document, base_file_name},
    manifest::same_mapset_path,
    planning::{file_stem, target_name},
    samples::is_keysound,
};
use crate::wav::encode_pcm16;
use crate::{
    sample_library::SampleLibrary, sample_names::parse_sample_name, simulate::edge_sounds,
};
use hs_audio::AudioBuffer;
use hs_core::{Channel, Override, SampleSource, TickPolicy};
use hs_core::{
    DiffProfile, Project, SliderSample,
    import::general_sample_set,
    packing::{SliderSound, Source},
    project::SampleFormat,
    projection::DiffTimeline,
    resolve::Playing,
};
use osu_format::SampleSet;
use osu_format::{Hitsound, OsuDocument, sample::sample_file_stem};
use std::fs;
use std::{collections::BTreeSet, path::Path};

#[test]
fn notes_without_a_sample_are_an_export_warning() {
    use hs_core::instrument::{Kit, KitVariant, VariantRule};
    let mut project = Project::new("Synthetic", "mapset");
    let note = |key| hs_core::Note {
        time: 1000,
        key,
        length: 100,
        volume: 1.0,
    };
    let kit = Kit {
        library_path: "lib/Piano".into(),
        name: "Piano".into(),
        middle_c: None,
        variants: vec![KitVariant {
            name: String::new(),
            length_ms: 500,
            keys: [(60, "60.wav".to_owned())].into(),
        }],
        variant_rule: VariantRule::ByLength,
        cut_at_note_end: true,
    };
    let source = hs_core::InstrumentSource::Kit(kit);
    let mut piano = Channel::instrument(0, "Piano", Some(source));
    piano.add_notes([note(60), note(61), note(62)]);
    project.add_channel(piano);
    let mut bare = Channel::instrument(0, "Strings", None);
    bare.add_notes([note(60)]);
    project.add_channel(bare);
    project.add_channel(Channel::instrument(0, "Empty", None));
    let notes: Vec<String> = silent_notes(&project)
        .iter()
        .map(Notice::to_string)
        .collect();
    assert_eq!(
        notes,
        [
            "Piano: 2 notes on keys its kit has no sample for make no sound",
            "Strings: 1 note with no kit or SoundFont chosen makes no sound",
        ]
    );
}

const MAP: &str = "osu file format v14\r\n\r\n[General]\r\nAudioFilename: audio.wav\r\nMode: 0\r\nSampleSet: Soft\r\n\r\n[Metadata]\r\nVersion: Hard\r\n\r\n[Difficulty]\r\nSliderMultiplier:1\r\nSliderTickRate:1\r\n\r\n[TimingPoints]\r\n0,500,4,2,0,75,1,0\r\n// keep this comment\r\n2000,-100,4,2,0,75,0,1\r\n\r\n[HitObjects]\r\n256,192,1000,1,0,0:0:0:0:\r\n256,192,2000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:\r\n256,192,4500,1,0,0:0:0:0:\r\n";

struct Fixture {
    _temp: tempfile::TempDir,
    root: PathBuf,
    project: Project,
    library: SampleLibrary,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        let mapset = temp.path().join("mapset");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&mapset).unwrap();
        fs::write(mapset.join("Hard.osu"), MAP).unwrap();
        let sample = encode_pcm16(&AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.125; 400],
        });
        fs::write(mapset.join("audio.wav"), &sample).unwrap();
        fs::write(mapset.join("drum-hitfinish.ogg"), b"foreign sample").unwrap();
        fs::write(root.join("kick.wav"), &sample).unwrap();
        let mut project = Project::new("Fixture", mapset);
        let mut kick = Channel::new(0, "Kick", SampleSet::Drum, Hitsound::Normal);
        kick.sample = SampleSource::File {
            path: "kick.wav".into(),
        };
        kick.add_event(1000);
        kick.add_event(2500);
        project.add_channel(kick);
        let mut diff = DiffProfile::new("Hard.osu", "Hard");
        diff.tick_policy = TickPolicy::Render;
        diff.overrides.push(Override::SliderBody {
            slider_time: 2000,
            sample_set: SampleSet::Drum,
            whistle: true,
            slide: None,
            whistle_sample: None,
        });
        project.diffs.push(diff);
        let library = SampleLibrary::new(&root, None);
        Self {
            _temp: temp,
            root,
            project,
            library,
        }
    }

    fn plan(&mut self) -> ExportPlan {
        plan(&self.project, &self.root, &mut self.library)
    }

    fn map(&self) -> PathBuf {
        self.project.mapset_dir.join("Hard.osu")
    }
}

#[test]
fn direct_export_writes_and_verifies_ticks_bodies_and_backups() {
    let mut fixture = Fixture::new();
    fixture.project.export.slider_samples.tick.all = SliderSample::Silent;
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    assert_eq!(fs::read_to_string(fixture.map()).unwrap(), MAP);
    assert_eq!(plan.diffs[0].stats.ticks, 1);
    assert_eq!(plan.diffs[0].stats.slider_bodies, 1);
    assert!(
        plan.samples
            .iter()
            .any(|s| s.name == "drum-hitnormal2.wav" && !s.fixes.is_empty())
    );
    assert!(
        plan.samples
            .iter()
            .any(|s| s.name == "drum-slidertick100.wav" && s.size > 44)
    );
    let report = execute(&plan, &fixture.root).unwrap();
    let written = fs::read_to_string(fixture.map()).unwrap();
    assert_eq!(written, plan.diffs[0].updated);
    assert!(written.contains("// keep this comment\r\n"));
    assert!(written.contains("2500,-100,4,3,100,100,0,1\r\n"));
    assert!(written.contains("2505,-100,4,2,0,75,0,1\r\n"));
    let doc = OsuDocument::parse(&written);
    let objects = doc.hit_objects().unwrap();
    assert!(objects[1].hitsound.has(Hitsound::Whistle));
    assert!(!objects[1].edge_sounds[0].has(Hitsound::Whistle));
    assert_eq!(
        fs::read_to_string(report.backup_dir.unwrap().join("Hard.osu")).unwrap(),
        MAP
    );
    assert_eq!(
        fs::read(fixture.project.mapset_dir.join("drum-hitfinish.ogg")).unwrap(),
        b"foreign sample"
    );

    fixture.project.schema = plan.schema;
    let unchanged = fixture.plan();
    assert!(!unchanged.diffs[0].changed);
    fixture.project.channels[0].remove_event(2500);
    fixture.project.diffs[0].overrides.clear();
    let updated = fixture.plan();
    assert!(updated.stale.contains(&"drum-slidertick100.wav".into()));
    assert!(
        !OsuDocument::parse(&updated.diffs[0].updated)
            .hit_objects()
            .unwrap()[1]
            .hitsound
            .has(Hitsound::Whistle)
    );
    execute(&updated, &fixture.root).unwrap();
    assert!(
        !fixture
            .project
            .mapset_dir
            .join("drum-slidertick100.wav")
            .exists()
    );
}

#[test]
fn redundant_greenlines_are_removed_only_when_asked() {
    // D-80: the mapper's 3000 ms greenline repeats the 2000 ms one exactly.
    let mut fixture = Fixture::new();
    let map = MAP.replace(
        "2000,-100,4,2,0,75,0,1\r\n",
        "2000,-100,4,2,0,75,0,1\r\n3000,-100,4,2,0,75,0,1\r\n",
    );
    fs::write(fixture.map(), &map).unwrap();
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    assert!(plan.diffs[0].stats.greenlines_removed >= 1);
    assert!(!plan.diffs[0].updated.contains("\r\n3000,-100,"));
    assert!(plan.diffs[0].updated.contains("// keep this comment\r\n"));

    fixture.project.export.remove_redundant_greenlines = false;
    let kept = fixture.plan();
    assert!(kept.problems.is_empty(), "{:?}", kept.problems);
    assert_eq!(kept.diffs[0].stats.greenlines_removed, 0);
    assert!(
        kept.diffs[0]
            .updated
            .contains("\r\n3000,-100,4,2,0,75,0,1\r\n")
    );
}

#[test]
fn stale_preview_rejects_new_mapset_sample_before_mutating_anything() {
    let mut fixture = Fixture::new();
    let plan = fixture.plan();
    let new = fixture.project.mapset_dir.join("normal-hitclap5.wav");
    fs::write(&new, b"new user's sample").unwrap();
    assert!(matches!(
        execute(&plan, &fixture.root),
        Err(ExportError::Changed(_))
    ));
    assert_eq!(fs::read_to_string(fixture.map()).unwrap(), MAP);
    assert_eq!(fs::read(new).unwrap(), b"new user's sample");
}

#[test]
fn hitsound_only_export_isolated_and_includes_song_and_tick_circle() {
    let mut fixture = Fixture::new();
    fixture.project.export.write_mode = WriteMode::HitsoundOnly;
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    let report = execute(&plan, &fixture.root).unwrap();
    let output = report.out_dir.join(&plan.diffs[0].out_file);
    let doc = OsuDocument::parse(&fs::read_to_string(output).unwrap());
    let circle = doc
        .hit_objects()
        .unwrap()
        .into_iter()
        .find(|object| object.time == 2500)
        .unwrap();
    assert_eq!(circle.kind, osu_format::HitObjectKind::Circle);
    assert_eq!(circle.hit_sample.index, 100);
    assert_new_combos_without_stacking(&doc);
    assert!(report.out_dir.join("drum-hitnormal100.wav").is_file());
    assert!(report.out_dir.join("audio.wav").is_file());
    assert_eq!(fs::read_to_string(fixture.map()).unwrap(), MAP);
    let next = execute(&plan, &fixture.root).unwrap();
    assert_ne!(next.out_dir, report.out_dir);
    assert!(report.out_dir.is_dir());
}

/// FNV-1a, so a digest stays the same across Rust releases.
fn fnv(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
}

/// A format-4 project: lone additions under a fixed soft hitnormal, a quieter hat
/// mixed into the kick, a fallback channel and an empty object left to reset.
fn format_4_fixture() -> (Fixture, serde_json::Value) {
    let fixture = Fixture::new();
    let tone = |amp: f32, len: usize| {
        encode_pcm16(&AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: (0..len)
                .map(|i| amp * if i % 7 < 3 { 1.0 } else { -0.5 })
                .collect(),
        })
    };
    fs::write(fixture.root.join("hat.wav"), tone(0.5, 2205)).unwrap();
    fs::write(fixture.root.join("snare.wav"), tone(0.8, 3300)).unwrap();
    fs::write(fixture.root.join("pad.wav"), tone(0.3, 4410)).unwrap();
    let mut project = fixture.project.clone();
    let mut hat = Channel::new(0, "Hat", SampleSet::Normal, Hitsound::Whistle);
    hat.sample = SampleSource::File {
        path: "hat.wav".into(),
    };
    hat.volume = 0.6;
    hat.add_event(1000);
    hat.add_event(2000);
    project.add_channel(hat);
    let mut snare = Channel::new(0, "Snare", SampleSet::Drum, Hitsound::Clap);
    snare.sample = SampleSource::File {
        path: "snare.wav".into(),
    };
    snare.add_event(3000);
    project.add_channel(snare);
    let mut pad = Channel::new(0, "Pad", SampleSet::Soft, Hitsound::Normal);
    pad.sample = SampleSource::File {
        path: "pad.wav".into(),
    };
    pad.volume = 0.4;
    let pad = project.add_channel(pad);
    let mut json = serde_json::to_value(&project).unwrap();
    json["format_version"] = 4.into();
    let export = json["export"].as_object_mut().unwrap();
    export.remove("default_hitnormal");
    export.insert("addition_only_normal".into(), "skin_soft".into());
    json["diffs"][0]["fallback"] = pad.into();
    (fixture, json)
}

fn export_digest(plan: &ExportPlan) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for d in &plan.diffs {
        fnv(&mut hash, d.out_file.as_bytes());
        fnv(&mut hash, d.updated.as_bytes());
    }
    for s in &plan.samples {
        fnv(&mut hash, s.name.as_bytes());
        fnv(&mut hash, &s.bytes);
    }
    hash
}

/// A difficulty made for hitsounds alone as it was written before D-214: the template's (missing)
/// stack leniency, and a new combo on the first circle only.
fn before_d_214(text: &str) -> String {
    let text = text.replacen("StackLeniency: 0\r\n", "", 1);
    let (head, objects) = text.split_once("[HitObjects]\r\n").unwrap();
    let (first, rest) = objects.split_once("\r\n").unwrap();
    let rest: String = rest
        .split_inclusive("\r\n")
        .map(|line| {
            let mut fields: Vec<&str> = line.split(',').collect();
            assert_eq!(fields[3], "5");
            fields[3] = "1";
            fields.join(",")
        })
        .collect();
    format!("{head}[HitObjects]\r\n{first}\r\n{rest}")
}

#[test]
fn a_format_4_project_exports_bit_for_bit_as_before() {
    // D-202: the digests are of this export made by the format-4 build (1a65c2d),
    // direct, and hitsound-only with a base hitsound difficulty.
    let (mut fixture, json) = format_4_fixture();
    fixture.project = Project::from_value(json).unwrap();
    assert_eq!(
        fixture.project.format_version,
        hs_core::project::FORMAT_VERSION
    );
    assert_eq!(
        fixture.project.export.default_hitnormal.source,
        hs_core::DefaultHitnormalSource::SkinSoft
    );
    let direct = fixture.plan();
    assert!(direct.problems.is_empty(), "{:?}", direct.problems);
    assert_eq!(export_digest(&direct), 0xe2d1_be18_856d_aa04);
    fixture.project.export.write_mode = WriteMode::HitsoundOnly;
    fixture.project.export.base_hitsound_diff = true;
    let mut hitsound_only = fixture.plan();
    assert!(
        hitsound_only.problems.is_empty(),
        "{:?}",
        hitsound_only.problems
    );
    // Only the stack leniency and new combos of both files changed since (D-214).
    assert_eq!(hitsound_only.diffs.len(), 2);
    for diff in &mut hitsound_only.diffs {
        diff.updated = before_d_214(&diff.updated);
    }
    assert_eq!(export_digest(&hitsound_only), 0xdf08_193e_1abf_4e4c);
}

/// The fixture with a custom soft default hitnormal file (D-202).
fn custom_default_fixture(merge: bool) -> Fixture {
    let mut fixture = Fixture::new();
    let tone = encode_pcm16(&AudioBuffer {
        sample_rate: 44_100,
        channels: 1,
        samples: (0..2205)
            .map(|i| if i % 5 < 2 { 0.3 } else { -0.2 })
            .collect(),
    });
    fs::create_dir_all(fixture.root.join("samples")).unwrap();
    fs::write(fixture.root.join("samples/soft-hn.wav"), tone).unwrap();
    fixture.project.export.default_hitnormal = hs_core::DefaultHitnormal {
        source: hs_core::DefaultHitnormalSource::File {
            path: "samples/soft-hn.wav".into(),
        },
        sample_set: SampleSet::Soft,
        volume: None,
        merge_with_hitnormals: merge,
    };
    fixture
}

fn is_default_hn(s: &SampleFile) -> bool {
    s.mixes.iter().any(|m| {
        m.source
            == Source::File {
                path: "samples/soft-hn.wav".into(),
                fx: None,
            }
    })
}

/// The stems of every hit sound the written difficulty plays at a custom index.
fn played_stems(plan: &ExportPlan, d: usize) -> BTreeSet<String> {
    let doc = OsuDocument::parse(&plan.diffs[d].updated);
    let timeline = DiffTimeline::from_document(&doc).unwrap();
    let sounds = edge_sounds(
        &timeline,
        &doc.hit_objects().unwrap(),
        &doc.timing_points().unwrap(),
        general_sample_set(&doc),
    );
    sounds
        .iter()
        .flatten()
        .filter(|p| p.index != 0)
        .filter_map(|p| sample_file_stem(p.set, p.sound, p.index))
        .collect()
}

#[test]
fn a_direct_export_writes_the_custom_default_hitnormal_only_where_it_plays() {
    // D-202: with no fallback the empty slider and circle reset. Under the mapper's
    // own index-0 greenline they play the skin, so no default file is written.
    let mut fixture = custom_default_fixture(false);
    let defaults_of = |plan: &ExportPlan| -> Vec<String> {
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let played = played_stems(plan, 0);
        let hit_samples: Vec<&SampleFile> = plan
            .samples
            .iter()
            .filter(|s| parse_sample_name(&s.name).is_some_and(|n| n.is_hit()))
            .collect();
        for s in &hit_samples {
            assert!(played.contains(&file_stem(&s.name)), "unplayed {}", s.name);
        }
        hit_samples
            .iter()
            .filter(|s| is_default_hn(s))
            .map(|s| s.name.clone())
            .collect()
    };
    assert_eq!(defaults_of(&fixture.plan()), Vec::<String>::new());
    // Without it they keep the kick's index (D-81), whose empty soft hitnormal is
    // now the custom default: written for that index alone.
    let map = MAP.replace("// keep this comment\r\n2000,-100,4,2,0,75,0,1\r\n", "");
    fs::write(fixture.map(), &map).unwrap();
    let plan = fixture.plan();
    assert_eq!(defaults_of(&plan), ["soft-hitnormal2.wav"]);
    let doc = OsuDocument::parse(&plan.diffs[0].updated);
    assert!(
        doc.timing_points()
            .unwrap()
            .iter()
            .all(|t| t.uninherited || t.sample_index != 0),
        "no reset back to index 0"
    );
    // The saved schema keeps only what the hits asked for.
    assert!(plan.schema.iter().all(|c| {
        c.slots.values().flatten().all(
            |m| !matches!(&m.source, Source::File { path, .. } if path.ends_with("soft-hn.wav")),
        )
    }));
    // As a fallback the empty objects play it in its own set, verified too.
    fixture.project.diffs[0].fallback = hs_core::FallbackTarget::DefaultHitnormal;
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    assert_eq!(plan.diffs[0].stats.fallback, 3);
    let played = played_stems(&plan, 0);
    for s in plan
        .samples
        .iter()
        .filter(|s| parse_sample_name(&s.name).is_some_and(|n| n.is_hit()))
    {
        assert!(played.contains(&file_stem(&s.name)), "unplayed {}", s.name);
    }
    assert!(
        plan.samples
            .iter()
            .any(|s| is_default_hn(s) && s.name.starts_with("soft-hitnormal"))
    );
    // The preview hears the same: the empty circle plays the custom file.
    let doc = OsuDocument::parse(&fs::read_to_string(fixture.map()).unwrap());
    let timeline = DiffTimeline::from_document(&doc).unwrap();
    let hits = crate::diff_plan::preview(
        &fixture.project,
        Some(&crate::diff_plan::PreviewDiff {
            profile: &fixture.project.diffs[0],
            timeline: &timeline,
            objects: &doc.hit_objects().unwrap(),
            points: &doc.timing_points().unwrap(),
            general_set: SampleSet::Soft,
        }),
    )
    .unwrap();
    let last = hits.iter().find(|h| h.time == 4500).unwrap();
    assert!(last.sounds[0].content.iter().any(|m| matches!(
        &m.source,
        Source::File { path, .. } if path.ends_with("soft-hn.wav")
    )));
}

#[test]
fn a_muted_slider_end_never_promotes_the_default_hitnormal_on_its_own() {
    // D-202 (5): the muted tail keeps the kick's index, whose empty soft hitnormal
    // is default-filled. No other hit plays it, so no file is written for it and
    // the preview plays the skin there, as the game would.
    let mut fixture = custom_default_fixture(false);
    let kick = &mut fixture.project.channels[0];
    kick.remove_event(2500);
    kick.add_event(2000);
    kick.add_event(4500);
    let diff = &mut fixture.project.diffs[0];
    diff.overrides.clear();
    diff.slider_end_mute = Some(hs_core::SliderEndMute {
        muted: vec![1],
        ..hs_core::SliderEndMute::default()
    });
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    assert_eq!(plan.diffs[0].stats.muted, 1);
    let kick_stem = plan
        .samples
        .iter()
        .find(|s| s.name.starts_with("drum-hitnormal"))
        .map(|s| file_stem(&s.name))
        .unwrap();
    let index = parse_sample_name(&format!("{kick_stem}.wav"))
        .unwrap()
        .index;
    let tail = sample_file_stem(SampleSet::Soft, Hitsound::Normal, index).unwrap();
    assert!(played_stems(&plan, 0).contains(&tail), "the tail rides it");
    assert!(
        !plan.samples.iter().any(is_default_hn),
        "{:?}",
        plan.samples.iter().map(|s| &s.name).collect::<Vec<_>>()
    );

    let doc = OsuDocument::parse(&fs::read_to_string(fixture.map()).unwrap());
    let timeline = DiffTimeline::from_document(&doc).unwrap();
    let hits = crate::diff_plan::preview(
        &fixture.project,
        Some(&crate::diff_plan::PreviewDiff {
            profile: &fixture.project.diffs[0],
            timeline: &timeline,
            objects: &doc.hit_objects().unwrap(),
            points: &doc.timing_points().unwrap(),
            general_set: SampleSet::Soft,
        }),
    )
    .unwrap();
    let tail = hits.iter().find(|h| h.time == 3000).unwrap();
    assert!(
        tail.sounds.iter().all(|s| !s.generated
            && s.content
                .iter()
                .all(|m| matches!(m.source, Source::Skin { .. }))),
        "{:?}",
        tail.sounds
    );
}

#[test]
fn a_hitsound_only_export_fills_the_default_hitnormal_on_every_index() {
    // D-202: Hitsound Copier copies these, so every exported index gets the soft
    // default; an explicit normal hitnormal gets it mixed in only when asked.
    for merge in [false, true] {
        let mut fixture = custom_default_fixture(merge);
        let mut normal = Channel::new(0, "Normal kick", SampleSet::Normal, Hitsound::Normal);
        normal.sample = SampleSource::File {
            path: "kick.wav".into(),
        };
        normal.add_event(4500);
        fixture.project.add_channel(normal);
        fixture.project.export.write_mode = WriteMode::HitsoundOnly;
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let indices: BTreeSet<u32> = plan
            .schema
            .iter()
            .filter(|c| !c.slots.keys().any(|k| k.ends_with("-slidertick")))
            .filter_map(|c| c.index)
            .collect();
        assert!(!indices.is_empty(), "{indices:?}");
        for index in &indices {
            let name = format!(
                "{}.wav",
                sample_file_stem(SampleSet::Soft, Hitsound::Normal, *index).unwrap()
            );
            let sample = plan.samples.iter().find(|s| s.name == name);
            assert!(sample.is_some_and(is_default_hn), "{name} ({merge})");
        }
        let normal_hn: Vec<&SampleFile> = plan
            .samples
            .iter()
            .filter(|s| s.name.starts_with("normal-hitnormal"))
            .collect();
        assert!(!normal_hn.is_empty());
        assert!(
            normal_hn.iter().all(|s| is_default_hn(s) == merge),
            "layered only when asked ({merge})"
        );
    }
}

#[test]
fn a_boosted_sample_is_rendered_louder_and_clipped_never_copied() {
    // D-203: one source shaped past 100 % is not copied as it is, and mixing never
    // pulls it back down.
    let peak_of = |plan: &ExportPlan| {
        let s = plan
            .samples
            .iter()
            .find(|s| s.name.starts_with("drum-hitnormal") && !s.name.contains("100"))
            .unwrap();
        let buf = hs_audio::decode_bytes(s.bytes.clone(), "wav").unwrap();
        (buf.peak(), s.copied)
    };
    let mut fixture = Fixture::new();
    fixture.project.export.single_format = SampleFormat::Source;
    fixture.project.export.auto_fix = false;
    let (plain, copied) = peak_of(&fixture.plan());
    assert!(copied, "an unshaped source is copied as it is");
    assert!((plain - 0.125).abs() < 1e-3);
    fixture.project.channels[0].sample_fx.gain = 2.0;
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    let (loud, copied) = peak_of(&plan);
    assert!(!copied);
    assert!((loud - 0.25).abs() < 1e-3, "{loud}");
    fixture.project.channels[0].sample_fx.gain = 4.0;
    let tone = encode_pcm16(&AudioBuffer {
        sample_rate: 44_100,
        channels: 1,
        samples: (0..1000)
            .map(|i| if i % 2 == 0 { 0.5 } else { -0.5 })
            .collect(),
    });
    fs::write(fixture.root.join("kick.wav"), tone).unwrap();
    fixture.library.clear();
    let (clipped, _) = peak_of(&fixture.plan());
    assert!(clipped > 0.999, "clipped at full scale: {clipped}");
}

use crate::same_file::ignores_case;

/// The sample files in `dir`, by name, with their bytes.
fn samples_in(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok().map(|n| (n, e.path())))
        .filter(|(name, _)| parse_sample_name(name).is_some())
        .map(|(name, path)| (name, fs::read(path).unwrap()))
        .collect()
}

/// The bytes of the sample `name` that `plan` writes.
fn planned(plan: &ExportPlan, name: &str) -> Vec<u8> {
    plan.samples
        .iter()
        .find(|s| s.name == name)
        .unwrap()
        .bytes
        .clone()
}

#[test]
fn hitsound_only_export_copies_one_song_once_however_the_difficulties_spell_it() {
    // D-166, round 4: `Easy.osu` names `audio.wav` and `Hard.osu` names `AUDIO.WAV`,
    // one file in the mapset. Where the disk ignores case, Linux resolves the two
    // spellings to two paths, and the second copy failed with AlreadyExists; on a
    // case-sensitive export folder the song was copied twice. It is one file, so it
    // is copied once, on either disk.
    let mut fixture = Fixture::new();
    fixture.project.export.write_mode = WriteMode::HitsoundOnly;
    let mapset = fixture.project.mapset_dir.clone();
    fs::write(mapset.join("Easy.osu"), MAP).unwrap();
    fs::write(fixture.map(), MAP.replace("audio.wav", "AUDIO.WAV")).unwrap();
    fixture
        .project
        .diffs
        .push(DiffProfile::new("Easy.osu", "Easy"));
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    let report = execute(&plan, &fixture.root).unwrap();
    let songs: Vec<String> = fs::read_dir(&report.out_dir)
        .unwrap()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| name.eq_ignore_ascii_case("audio.wav"))
        .collect();
    assert_eq!(songs.len(), 1, "{songs:?}");
    assert_eq!(
        fs::read(report.out_dir.join(&songs[0])).unwrap(),
        fs::read(mapset.join("audio.wav")).unwrap()
    );
}

#[test]
fn hitsound_only_export_copies_audio_found_ignoring_case_in_a_subfolder() {
    // D-166: `Audio\SONG.WAV` is the file `Audio/song.wav`, as osu! reads it.
    let mut fixture = Fixture::new();
    fixture.project.export.write_mode = WriteMode::HitsoundOnly;
    let mapset = fixture.project.mapset_dir.clone();
    fs::create_dir(mapset.join("Audio")).unwrap();
    fs::rename(
        mapset.join("audio.wav"),
        mapset.join("Audio").join("song.wav"),
    )
    .unwrap();
    fs::write(fixture.map(), MAP.replace("audio.wav", r"Audio\SONG.WAV")).unwrap();
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    let report = execute(&plan, &fixture.root).unwrap();
    let copied = report.out_dir.join("Audio").join("SONG.WAV");
    assert_eq!(
        fs::read(copied).unwrap(),
        fs::read(mapset.join("Audio").join("song.wav")).unwrap()
    );
    // The difficulty keeps the name it had.
    let diff = fs::read_to_string(report.out_dir.join(&plan.diffs[0].out_file)).unwrap();
    assert!(diff.contains(r"AudioFilename: Audio\SONG.WAV"));
}

#[test]
fn taking_over_two_samples_that_differ_only_in_case_removes_both_and_writes_our_own() {
    // D-166: only a case-sensitive disk can hold both, and neither is ours, so both
    // are taken over (backed up, then removed) and the sample is written under its
    // own name rather than onto either of them. Where the disk ignores case the two
    // writes make one file, which is taken over and written onto in place.
    let mut fixture = Fixture::new();
    let mapset = fixture.project.mapset_dir.clone();
    fixture.project.export.take_over_samples = true;
    fs::write(mapset.join("DRUM-HITNORMAL.WAV"), b"foreign upper").unwrap();
    fs::write(mapset.join("Drum-HitNormal.wav"), b"foreign mixed").unwrap();
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    assert!(plan.taken_over.contains(&"DRUM-HITNORMAL.WAV".to_owned()));
    let ours = planned(&plan, HITNORMAL);
    execute(&plan, &fixture.root).unwrap();
    let samples = samples_in(&mapset);
    let manifest = Manifest::load(&fixture.root);
    if ignores_case(&mapset) {
        assert_eq!(samples["DRUM-HITNORMAL.WAV"], ours);
        assert!(!samples.contains_key(HITNORMAL));
        assert!(manifest.files.contains(&"DRUM-HITNORMAL.WAV".to_owned()));
    } else {
        assert!(plan.taken_over.contains(&"Drum-HitNormal.wav".to_owned()));
        assert!(!samples.contains_key("DRUM-HITNORMAL.WAV"));
        assert!(!samples.contains_key("Drum-HitNormal.wav"));
        assert_eq!(samples[HITNORMAL], ours);
        assert!(manifest.files.contains(&HITNORMAL.to_owned()));
    }
}

#[test]
fn taking_over_a_sample_in_another_case_writes_onto_it_where_the_disk_ignores_case() {
    // Round 3, finding 2 (D-166): with take-over, an existing `DRUM-HITNORMAL.WAV` is
    // taken over and `drum-hitnormal.wav` written. Where the disk ignores case they
    // are one file, which got both a delete and a write and failed. Now it is written
    // onto in place and recorded as spelled; on a case-sensitive disk it is removed
    // and ours is written beside where it was.
    let mut fixture = Fixture::new();
    let mapset = fixture.project.mapset_dir.clone();
    let theirs = HITNORMAL.to_uppercase();
    fs::write(mapset.join(&theirs), b"theirs").unwrap();
    fixture.project.export.take_over_samples = true;
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    assert!(plan.taken_over.contains(&theirs), "{:?}", plan.taken_over);
    let ours = planned(&plan, HITNORMAL);
    let report = execute(&plan, &fixture.root).unwrap();
    let samples = samples_in(&mapset);
    let manifest = Manifest::load(&fixture.root);
    let written = if ignores_case(&mapset) {
        assert!(!plan.stale.contains(&theirs), "{:?}", plan.stale);
        assert!(!samples.contains_key(HITNORMAL));
        &theirs
    } else {
        assert!(!samples.contains_key(&theirs));
        HITNORMAL
    };
    assert_eq!(samples[written], ours);
    assert!(
        manifest.files.contains(&written.to_owned()),
        "{:?}",
        manifest.files
    );
    // The user's bytes are in the backup either way.
    let backup = report.backup_dir.unwrap();
    assert_eq!(fs::read(backup.join(&theirs)).unwrap(), b"theirs");
}

#[test]
fn samples_are_written_onto_the_file_the_disk_says_is_theirs() {
    // Pure: both kinds of disk run on every OS.
    let inputs = ["DRUM-HITNORMAL.WAV", "other.wav"];
    let none = BTreeSet::new();
    let ours: BTreeSet<String> = ["DRUM-HITNORMAL.WAV".to_owned()].into();
    let target = |name: &str, ours: &BTreeSet<String>, one_file: bool| {
        target_name(name, inputs.iter().copied(), ours, |_, _| one_file)
    };
    // On a case-sensitive disk the variant is another file, the user's or ours, and
    // never written onto.
    assert_eq!(target(HITNORMAL, &none, false), HITNORMAL);
    assert_eq!(target(HITNORMAL, &ours, false), HITNORMAL);
    assert_eq!(
        target("DRUM-HITNORMAL.WAV", &ours, false),
        "DRUM-HITNORMAL.WAV"
    );
    // Where the disk ignores case it is the one file there is, whatever its spelling.
    assert_eq!(target(HITNORMAL, &none, true), "DRUM-HITNORMAL.WAV");
    assert_eq!(target(HITNORMAL, &ours, true), "DRUM-HITNORMAL.WAV");
    assert_eq!(target("new.wav", &none, true), "new.wav");
    assert_eq!(target("other.wav", &none, true), "other.wav");
}

#[test]
fn a_mapset_is_the_same_path_as_this_computer_keys_it() {
    // The folders do not exist, so `canonicalize` leaves the text as it is.
    let same = |a: &str, b: &str| same_mapset_path(Path::new(a), Path::new(b));
    if cfg!(windows) {
        // Any spelling of the verbatim prefix, any case, either slash (D-165).
        assert!(same(r"\\?\UNC\NAS\Songs\Map", r"\\NAS\Songs\Map"));
        assert!(same(r"\\?\unc\NAS\Songs\Map", r"\\NAS\Songs\Map"));
        assert!(same(r"\\?\Unc\NAS\Songs\Map\", r"\\NAS\Songs\Map"));
        assert!(same(r"\\?\C:\Songs\Map", r"C:\Songs\Map"));
        assert!(same(r"C:\Songs\CAFÉ", "c:/songs/café/"));
        assert!(!same(r"\\?\unc\NAS\Songs\Map", r"\\NAS\Songs\Other"));
    } else {
        // `\` is a character of a name here, and case is part of the name.
        assert!(same("/songs/map/", "/songs/map"));
        assert!(!same("/tmp/a\\b", "/tmp/a/b"));
        assert!(!same("/songs/Map", "/songs/map"));
        // The root is not shortened to "", which would match an empty path.
        assert!(same("/", "/"));
        assert!(!same("/", ""));
    }
}

#[test]
fn a_manifest_claims_the_exact_file_first_and_one_file_per_entry() {
    // D-166. Pure, so it runs on every OS.
    let mapset = Path::new("mapset");
    let manifest = |files: &[&str]| Manifest {
        files: files.iter().map(|f| (*f).to_owned()).collect(),
        mapset_dir: Some(mapset.to_path_buf()),
        ..Manifest::default()
    };
    let owned = |manifest: &Manifest, names: &[&str]| -> Vec<String> {
        manifest
            .owned(mapset, names.iter().copied())
            .into_iter()
            .collect()
    };
    let lower = "soft-hitclap.wav";
    let upper = "SOFT-HITCLAP.WAV";
    // Both spellings are there: only the recorded one is ours, on every OS.
    assert_eq!(owned(&manifest(&[lower]), &[upper, lower]), [lower]);
    assert_eq!(owned(&manifest(&[upper]), &[upper, lower]), [upper]);
    assert_eq!(
        owned(&manifest(&[lower, upper]), &[upper, lower]),
        [upper, lower]
    );
    // Ours is gone and a variant is named that is not on disk: nothing says it is the
    // same file, so it is not ours.
    assert!(owned(&manifest(&[lower]), &[upper]).is_empty());
    // Not a sample, not the same mapset, or not there: nothing.
    assert!(owned(&manifest(&["notes.txt"]), &["notes.txt"]).is_empty());
    assert!(owned(&manifest(&[lower]), &["other.wav"]).is_empty());
    let elsewhere = Manifest {
        mapset_dir: Some(PathBuf::from("elsewhere")),
        ..manifest(&[lower])
    };
    assert!(owned(&elsewhere, &[lower]).is_empty());
}

#[test]
fn a_manifest_claims_a_variant_only_where_the_disk_makes_it_the_same_file() {
    // D-166: ours is gone and a variant is there. On a case-sensitive disk it is the
    // user's, so it is not ours (it is never deleted or overwritten). Where the disk
    // ignores case the spellings are one file, and a manifest written lower-cased
    // finds it, as on Windows before.
    let temp = tempfile::tempdir().unwrap();
    let mapset = temp.path();
    fs::write(mapset.join("Soft-HitClap.wav"), b"x").unwrap();
    fs::write(mapset.join("z.wav"), b"z").unwrap();
    let manifest = Manifest {
        files: vec!["soft-hitclap.wav".into()],
        mapset_dir: Some(mapset.to_path_buf()),
        ..Manifest::default()
    };
    let owned: Vec<String> = manifest
        .owned(mapset, ["Soft-HitClap.wav", "z.wav"])
        .into_iter()
        .collect();
    if ignores_case(mapset) {
        assert_eq!(owned, ["Soft-HitClap.wav"]);
    } else {
        assert!(owned.is_empty(), "{owned:?}");
    }
}

/// The sample of the first export that the case tests copy the name of.
const HITNORMAL: &str = "drum-hitnormal.wav";

#[test]
fn a_foreign_file_differing_only_in_case_survives_when_ours_goes_stale() {
    // D-166, reported as case A: this used to delete the user's file. On a
    // case-sensitive disk both are there and only ours goes. Where the disk ignores
    // case the user's write lands on our file, which stays ours: it goes, backed up.
    let mut fixture = Fixture::new();
    let mapset = fixture.project.mapset_dir.clone();
    fixture.project.export.take_over_samples = true;
    let first = fixture.plan();
    assert!(first.problems.is_empty(), "{:?}", first.problems);
    assert!(first.samples.iter().any(|s| s.name == HITNORMAL));
    execute(&first, &fixture.root).unwrap();
    // The export is done with take-over; the user's file arrives afterwards, and the
    // next export no longer takes over.
    let theirs = HITNORMAL.to_uppercase();
    fs::write(mapset.join(&theirs), b"theirs").unwrap();
    fixture.project.export.take_over_samples = false;
    fixture.project.channels.clear();
    let second = fixture.plan();
    assert!(
        second.stale.contains(&HITNORMAL.to_owned()),
        "{:?}",
        second.stale
    );
    assert!(!second.stale.contains(&theirs), "{:?}", second.stale);
    assert!(
        !second.taken_over.contains(&theirs),
        "{:?}",
        second.taken_over
    );
    let report = execute(&second, &fixture.root).unwrap();
    let samples = samples_in(&mapset);
    assert!(
        !samples.contains_key(HITNORMAL),
        "our own file is cleaned up"
    );
    if ignores_case(&mapset) {
        assert!(!samples.contains_key(&theirs));
        let backup = report.backup_dir.unwrap();
        assert_eq!(fs::read(backup.join(HITNORMAL)).unwrap(), b"theirs");
    } else {
        assert_eq!(samples[&theirs], b"theirs");
    }
}

#[test]
fn a_foreign_file_differing_only_in_case_is_reported_or_taken_over() {
    // D-166, reported as case B: it used to be neither taken over nor reported. Where
    // the disk ignores case the user's write lands on our file, which stays ours and
    // is rewritten in place under its own spelling either way.
    let mut fixture = Fixture::new();
    let mapset = fixture.project.mapset_dir.clone();
    fixture.project.export.take_over_samples = true;
    let first = fixture.plan();
    execute(&first, &fixture.root).unwrap();
    let theirs = HITNORMAL.to_uppercase();
    fs::write(mapset.join(&theirs), b"theirs").unwrap();
    let one_file = ignores_case(&mapset);

    // Without take-over it is a foreign hitsound: reported, and its index is kept free.
    fixture.project.export.take_over_samples = false;
    let kept = fixture.plan();
    let reported = kept
        .warnings
        .iter()
        .any(|w| matches!(w, Notice::ForeignHitsounds { count: 1, .. }));
    assert_eq!(reported, !one_file, "{:?}", kept.warnings);
    assert_eq!(kept.samples.iter().any(|s| s.name == HITNORMAL), one_file);
    assert!(!kept.stale.contains(&theirs) && !kept.taken_over.contains(&theirs));

    // With take-over it goes, and our file is rewritten in place.
    fixture.project.export.take_over_samples = true;
    let second = fixture.plan();
    assert!(second.problems.is_empty(), "{:?}", second.problems);
    assert_eq!(
        second.taken_over.contains(&theirs),
        !one_file,
        "{:?}",
        second.taken_over
    );
    assert!(!second.taken_over.contains(&HITNORMAL.to_owned()));
    let ours = planned(&second, HITNORMAL);
    execute(&second, &fixture.root).unwrap();
    let samples = samples_in(&mapset);
    assert!(!samples.contains_key(&theirs));
    assert_eq!(samples[HITNORMAL], ours);
    assert!(
        Manifest::load(&fixture.root)
            .files
            .contains(&HITNORMAL.to_owned())
    );
}

#[test]
fn a_taken_over_variant_is_backed_up_and_a_restore_brings_it_back() {
    // D-166: on a case-sensitive disk the export does not write onto
    // `DRUM-HITNORMAL.WAV`. It takes it over, writes `drum-hitnormal.wav`, and records
    // that name; restoring the backup removes ours and puts the user's file back.
    // Where the disk ignores case it is one file: written onto, recorded as spelled,
    // and restored in place (round 3, findings 1 and 2).
    let mut fixture = Fixture::new();
    let mapset = fixture.project.mapset_dir.clone();
    let existing = HITNORMAL.to_uppercase();
    fs::write(mapset.join(&existing), b"theirs").unwrap();
    fixture.project.export.take_over_samples = true;
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    let ours = planned(&plan, HITNORMAL);
    let report = execute(&plan, &fixture.root).unwrap();
    let one_file = ignores_case(&mapset);
    let written = if one_file {
        existing.as_str()
    } else {
        HITNORMAL
    };
    let samples = samples_in(&mapset);
    assert_eq!(samples[written], ours);
    let manifest = Manifest::load(&fixture.root);
    assert!(
        manifest.files.contains(&written.to_owned()),
        "{:?}",
        manifest.files
    );
    if !one_file {
        assert!(!samples.contains_key(&existing), "taken over");
        assert!(!manifest.files.contains(&existing), "{:?}", manifest.files);
    }

    let backup = report.backup_dir.unwrap();
    let id = backup.file_name().unwrap().to_str().unwrap();
    crate::backup::restore_backup(&fixture.root, &mapset, id).unwrap();
    let samples = samples_in(&mapset);
    assert_eq!(samples[&existing], b"theirs");
    assert!(!samples.contains_key(HITNORMAL), "ours is removed");
    let manifest = Manifest::load(&fixture.root);
    if one_file {
        // The entry names the file the backup put back, as the mapset spells it.
        assert_eq!(manifest.files, [existing.as_str()]);
    } else {
        assert!(manifest.files.is_empty(), "{:?}", manifest.files);
    }
}

/// An export with take-over that wrote `HITNORMAL`, then our file deleted outside the
/// app and the user's `DRUM-HITNORMAL.WAV` put in its place. Where the disk ignores
/// case the new file is, by its name, the file we recorded. Returns the id of the
/// export's backup.
fn ours_deleted_and_a_variant_added(fixture: &mut Fixture) -> String {
    let mapset = fixture.project.mapset_dir.clone();
    fixture.project.export.take_over_samples = true;
    let first = fixture.plan();
    assert!(first.samples.iter().any(|s| s.name == HITNORMAL));
    let report = execute(&first, &fixture.root).unwrap();
    fs::remove_file(mapset.join(HITNORMAL)).unwrap();
    fs::write(mapset.join(HITNORMAL.to_uppercase()), b"users").unwrap();
    fixture.project.export.take_over_samples = false;
    let backup = report.backup_dir.unwrap();
    backup.file_name().unwrap().to_str().unwrap().to_owned()
}

#[test]
fn a_variant_added_after_ours_was_deleted_is_not_cleaned_up() {
    // D-166: ours is recorded but gone, and on a case-sensitive disk the user's
    // `DRUM-HITNORMAL.WAV` must not be taken for it. This used to delete it. Where the
    // disk ignores case it is the recorded file (as on Windows): it goes, backed up.
    let mut fixture = Fixture::new();
    let mapset = fixture.project.mapset_dir.clone();
    ours_deleted_and_a_variant_added(&mut fixture);
    fixture.project.channels.clear();
    let plan = fixture.plan();
    let theirs = HITNORMAL.to_uppercase();
    let one_file = ignores_case(&mapset);
    assert_eq!(plan.stale.contains(&theirs), one_file, "{:?}", plan.stale);
    let report = execute(&plan, &fixture.root).unwrap();
    if one_file {
        let samples = samples_in(&mapset);
        assert!(!samples.contains_key(&theirs) && !samples.contains_key(HITNORMAL));
        let backup = report.backup_dir.unwrap();
        assert_eq!(fs::read(backup.join(&theirs)).unwrap(), b"users");
    } else {
        assert_eq!(fs::read(mapset.join(&theirs)).unwrap(), b"users");
    }
}

#[test]
fn a_variant_added_after_ours_was_deleted_is_not_overwritten() {
    // The same, with the channel kept: on a case-sensitive disk the user's file is
    // foreign, so the export keeps its index free and writes ours beside it. It used
    // to overwrite it. Where the disk ignores case it is ours and is rewritten in
    // place, under the spelling it has.
    let mut fixture = Fixture::new();
    let mapset = fixture.project.mapset_dir.clone();
    ours_deleted_and_a_variant_added(&mut fixture);
    let plan = fixture.plan();
    let theirs = HITNORMAL.to_uppercase();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    assert!(!plan.stale.contains(&theirs) && !plan.taken_over.contains(&theirs));
    let one_file = ignores_case(&mapset);
    assert_eq!(plan.samples.iter().any(|s| s.name == HITNORMAL), one_file);
    execute(&plan, &fixture.root).unwrap();
    let samples = samples_in(&mapset);
    if one_file {
        assert_eq!(samples[&theirs], planned(&plan, HITNORMAL));
        assert!(Manifest::load(&fixture.root).files.contains(&theirs));
    } else {
        assert_eq!(samples[&theirs], b"users");
    }
}

#[test]
fn a_variant_added_after_ours_was_deleted_survives_a_restore() {
    // D-166: restoring the pre-export backup removes what the manifest says we wrote
    // and that is still there. On a case-sensitive disk ours is gone, so nothing
    // goes, least of all the user's. Where the disk ignores case the file is ours by
    // its name, so it goes, into the restore's safety backup.
    let mut fixture = Fixture::new();
    let mapset = fixture.project.mapset_dir.clone();
    let id = ours_deleted_and_a_variant_added(&mut fixture);
    let report = crate::backup::restore_backup(&fixture.root, &mapset, &id).unwrap();
    let theirs = HITNORMAL.to_uppercase();
    if ignores_case(&mapset) {
        let samples = samples_in(&mapset);
        assert!(!samples.contains_key(&theirs) && !samples.contains_key(HITNORMAL));
        let safety = report.safety_backup.unwrap();
        assert_eq!(fs::read(safety.join(&theirs)).unwrap(), b"users");
    } else {
        assert_eq!(fs::read(mapset.join(&theirs)).unwrap(), b"users");
    }
    // The entry for the file that is gone does not stay to claim the user's.
    let manifest = Manifest::load(&fixture.root);
    assert!(manifest.files.is_empty(), "{:?}", manifest.files);
}

/// An export that wrote the base difficulty, then the user's `HARD [...].osu` written
/// beside it (onto it, where the disk ignores case). Returns the id of the export's
/// backup and the user's name.
fn base_diff_and_a_variant(fixture: &mut Fixture) -> (String, String) {
    let mapset = fixture.project.mapset_dir.clone();
    fixture.project.export.base_hitsound_diff = true;
    let first = fixture.plan();
    assert!(first.problems.is_empty(), "{:?}", first.problems);
    assert!(first.diffs.iter().any(|d| d.base && d.file == BASE));
    let report = execute(&first, &fixture.root).unwrap();
    // `HARD [...]` sorts before `Hard [...]`, so a lookup that ignores case and takes
    // the first finds the user's file.
    let theirs = format!("HARD{}", &BASE[4..]);
    fs::write(mapset.join(&theirs), b"users difficulty").unwrap();
    let backup = report.backup_dir.unwrap();
    let id = backup.file_name().unwrap().to_str().unwrap().to_owned();
    (id, theirs)
}

/// The `.osu` files in `dir`, by name.
fn osu_files_in(dir: &Path) -> BTreeSet<String> {
    fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| osu_file(name))
        .collect()
}

#[test]
fn a_variant_of_the_base_difficulty_is_not_removed_with_ours() {
    // D-166: turning the base layer off removes the file we wrote, not a file of the
    // user's that only differs in case. This used to delete the user's. Where the
    // disk ignores case there is one file, ours, and it goes.
    let mut fixture = Fixture::new();
    let mapset = fixture.project.mapset_dir.clone();
    let (_, theirs) = base_diff_and_a_variant(&mut fixture);
    fixture.project.export.base_hitsound_diff = false;
    let plan = fixture.plan();
    assert!(plan.stale.contains(&BASE.to_owned()), "{:?}", plan.stale);
    assert!(!plan.stale.contains(&theirs), "{:?}", plan.stale);
    execute(&plan, &fixture.root).unwrap();
    let files = osu_files_in(&mapset);
    assert!(!files.contains(BASE));
    if ignores_case(&mapset) {
        assert_eq!(files, BTreeSet::from(["Hard.osu".to_owned()]));
    } else {
        assert_eq!(fs::read(mapset.join(&theirs)).unwrap(), b"users difficulty");
    }
}

#[test]
fn a_variant_of_the_base_difficulty_blocks_the_export_instead_of_being_overwritten() {
    // On a case-sensitive disk the user's variant blocks the export. Where the disk
    // ignores case it is our file, which is written again in place.
    let mut fixture = Fixture::new();
    let mapset = fixture.project.mapset_dir.clone();
    let (_, theirs) = base_diff_and_a_variant(&mut fixture);
    let plan = fixture.plan();
    let blocked = plan
        .problems
        .iter()
        .any(|p| matches!(p, Notice::BaseFileForeign { file } if *file == theirs));
    if ignores_case(&mapset) {
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        assert!(plan.diffs.iter().any(|d| d.base && d.file == BASE));
        execute(&plan, &fixture.root).unwrap();
        assert_eq!(
            osu_files_in(&mapset),
            BTreeSet::from(["Hard.osu".to_owned(), BASE.to_owned()])
        );
        assert_ne!(fs::read(mapset.join(BASE)).unwrap(), b"users difficulty");
    } else {
        assert!(blocked, "{:?}", plan.problems);
        assert_eq!(fs::read(mapset.join(&theirs)).unwrap(), b"users difficulty");
    }
}

#[test]
fn a_variant_of_the_base_difficulty_survives_a_restore_when_ours_is_gone() {
    // Ours is recorded in the manifest but deleted outside the app; a restore must not
    // take the user's variant for it. Where the disk ignores case the user's write
    // was onto ours, so deleting ours deletes both, and the restore has nothing to do
    // with either.
    let mut fixture = Fixture::new();
    let mapset = fixture.project.mapset_dir.clone();
    let (id, theirs) = base_diff_and_a_variant(&mut fixture);
    fs::remove_file(mapset.join(BASE)).unwrap();
    crate::backup::restore_backup(&fixture.root, &mapset, &id).unwrap();
    if ignores_case(&mapset) {
        assert_eq!(
            osu_files_in(&mapset),
            BTreeSet::from(["Hard.osu".to_owned()])
        );
    } else {
        assert_eq!(fs::read(mapset.join(&theirs)).unwrap(), b"users difficulty");
    }
    assert_eq!(Manifest::load(&fixture.root).hitsound_diff, None);
}

#[test]
fn a_base_difficulty_differing_beyond_ascii_case_is_one_rule_with_samples() {
    // Round 3, finding 3 (D-166): the base difficulty is matched by `name_key`, as
    // samples are, so a variant in non-ASCII case is caught too. Ours is
    // `Café [...]`. On a case-sensitive disk the user's `CAFÉ [...]` is another file
    // and blocks the export. Where the disk ignores case it is ours under another
    // spelling: one entry, written in place, not written beside and also deleted.
    let mut fixture = Fixture::new();
    let mapset = fixture.project.mapset_dir.clone();
    fs::rename(mapset.join("Hard.osu"), mapset.join("Café.osu")).unwrap();
    fixture.project.diffs[0].file = "Café.osu".into();
    fixture.project.export.base_hitsound_diff = true;
    let first = fixture.plan();
    assert!(first.problems.is_empty(), "{:?}", first.problems);
    let ours = "Café [Hitsounds (base layer)].osu";
    assert!(first.diffs.iter().any(|d| d.base && d.file == ours));
    execute(&first, &fixture.root).unwrap();
    let theirs = "CAFÉ [Hitsounds (base layer)].osu";
    if ignores_case(&mapset) {
        // The user (or another tool) renames ours: it is still ours.
        fs::rename(mapset.join(ours), mapset.join(theirs)).unwrap();
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        assert!(plan.stale.is_empty(), "{:?}", plan.stale);
        assert!(plan.diffs.iter().any(|d| d.base && d.file == theirs));
        execute(&plan, &fixture.root).unwrap();
        assert_eq!(
            osu_files_in(&mapset),
            BTreeSet::from(["Café.osu".to_owned(), theirs.to_owned()])
        );
        let manifest = Manifest::load(&fixture.root);
        assert_eq!(manifest.hitsound_diff.as_deref(), Some(theirs));
    } else {
        fs::write(mapset.join(theirs), b"users difficulty").unwrap();
        let plan = fixture.plan();
        assert!(
            plan.problems
                .iter()
                .any(|p| matches!(p, Notice::BaseFileForeign { file } if file == theirs)),
            "{:?}",
            plan.problems
        );
    }
}

const BASE: &str = "Hard [Hitsounds (base layer)].osu";

#[test]
fn base_file_names_follow_the_template_difficulty() {
    assert_eq!(base_file_name("Hard.osu"), BASE);
    assert_eq!(
        base_file_name("A - B (C) [Insane].osu"),
        "A - B (C) [Hitsounds (base layer)].osu"
    );
    assert!(is_base_file("a - b (c) [HITSOUNDS (BASE LAYER)].OSU"));
    assert!(!is_base_file("A - B (C) [Hitsounds].osu"));
}

#[test]
fn base_document_drops_events_and_objects_but_keeps_its_sections_apart() {
    let template = OsuDocument::parse(
        "osu file format v14\r\n\r\n[Metadata]\r\nVersion:Insane\r\nBeatmapID:123\r\n\r\n[Events]\r\n0,0,\"bg.jpg\",0,0\r\n2,1000,2000\r\n\r\n[TimingPoints]\r\n0,500,4,2,0,75,1,0\r\n\r\n[HitObjects]\r\n64,64,700,2,0,L|128:64,1,60\r\n",
    );
    let mut timeline = DiffTimeline::default();
    for (i, time) in [500, 750].into_iter().enumerate() {
        timeline.edges.push(hs_core::Edge {
            time,
            kind: hs_core::EdgeKind::Circle,
            object: i,
            edge: 0,
            slides: 0,
            object_duration_ms: 0.0,
            point_set: SampleSet::Auto,
            combo_number: (i + 1) as u32,
        });
    }
    assert_eq!(
        base_document(&template, &timeline, 1).serialize(),
        "osu file format v14\r\n\r\n[Metadata]\r\nVersion:Hitsounds (base layer)\r\nBeatmapID:0\r\n\r\n[Events]\r\n\r\n[TimingPoints]\r\n0,500,4,2,0,75,1,0\r\n\r\n[HitObjects]\r\n256,192,500,5,0,0:0:0:0:\r\n256,192,750,5,0,0:0:0:0:\r\n"
    );
}

/// D-214: a new combo on every hit and no stacking, as Mapping Tools writes it.
fn assert_new_combos_without_stacking(doc: &OsuDocument) {
    assert_eq!(doc.value("General", "StackLeniency"), Some("0"));
    let lines = &doc.section("HitObjects").unwrap().lines;
    assert!(
        lines
            .iter()
            .filter(|line| !line.is_empty())
            .all(|line| line.split(',').nth(3) == Some("5")),
        "{lines:?}"
    );
}

#[test]
fn base_document_never_stacks_its_circles() {
    // D-214: the template's own value is replaced, and a missing one is added.
    for (general, expected) in [
        (
            "StackLeniency: 0.7\r\nMode: 0\r\n",
            "StackLeniency: 0\r\nMode: 0\r\n",
        ),
        ("Mode: 0\r\n", "Mode: 0\r\nStackLeniency: 0\r\n"),
    ] {
        let text = |general: &str| {
            format!("osu file format v14\r\n\r\n[General]\r\n{general}\r\n[HitObjects]\r\n")
        };
        assert_eq!(
            base_document(
                &OsuDocument::parse(&text(general)),
                &DiffTimeline::default(),
                1
            )
            .serialize(),
            text(expected)
        );
    }
}

/// D-217: both kinds of difficulty made for hitsounds alone start a combo every 67 circles.
#[test]
fn brainrot_starts_a_combo_every_67_circles() {
    let mut fixture = Fixture::new();
    let mut map = MAP.trim_end().to_owned();
    for i in 0..150 {
        let time = 10_000 + i * 100;
        map.push_str(&format!("\r\n64,64,{time},1,0,0:0:0:0:"));
        fixture.project.channels[0].add_event(time);
    }
    map.push_str("\r\n");
    fs::write(fixture.map(), map).unwrap();
    fixture.project.export.write_mode = WriteMode::HitsoundOnly;
    fixture.project.export.base_hitsound_diff = true;
    fixture.project.export.brainrot = true;
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    assert_eq!(plan.diffs.len(), 2);
    for diff in &plan.diffs {
        let doc = OsuDocument::parse(&diff.updated);
        let starts: Vec<usize> = doc
            .hit_objects()
            .unwrap()
            .iter()
            .enumerate()
            .filter(|(_, object)| object.type_bits & 4 != 0)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(starts, [0, 67, 134], "{}", diff.out_file);
    }
}

#[test]
fn base_hitsound_difficulty_is_written_beside_untouched_difficulties() {
    let mut fixture = Fixture::new();
    fixture.project.export.base_hitsound_diff = true;
    fixture.project.diffs[0].enabled = false;
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    let [base] = plan.diffs.as_slice() else {
        panic!("expected only the base difficulty: {:?}", plan.diffs);
    };
    assert!(base.base && base.changed);
    assert_eq!((base.file.as_str(), base.stats.edges), (BASE, 2));

    execute(&plan, &fixture.root).unwrap();
    let mapset = &fixture.project.mapset_dir.clone();
    assert_eq!(fs::read_to_string(fixture.map()).unwrap(), MAP);
    let written = fs::read_to_string(mapset.join(BASE)).unwrap();
    assert_eq!(written, base.updated);
    assert!(written.contains("Version:Hitsounds (base layer)\r\n"));
    let doc = OsuDocument::parse(&written);
    let objects = doc.hit_objects().unwrap();
    assert_eq!(
        objects.iter().map(|o| (o.time, o.kind)).collect::<Vec<_>>(),
        [
            (1000, osu_format::HitObjectKind::Circle),
            (2500, osu_format::HitObjectKind::Circle)
        ]
    );
    assert!(
        objects
            .iter()
            .all(|o| o.hit_sample.normal_set == SampleSet::Drum)
    );
    assert_new_combos_without_stacking(&doc);
    let sample = &plan.samples[0].name;
    assert!(mapset.join(sample).is_file(), "{sample}");
    let manifest = Manifest::load(&fixture.root);
    assert_eq!(manifest.hitsound_diff.as_deref(), Some(BASE));

    // A second export rewrites nothing; leaving the base out removes it.
    fixture.project.schema = plan.schema;
    let again = fixture.plan();
    assert!(again.problems.is_empty(), "{:?}", again.problems);
    assert!(!again.diffs[0].changed);
    assert!(again.stale.is_empty(), "{:?}", again.stale);
    fixture.project.export.base_hitsound_diff = false;
    fixture.project.diffs[0].enabled = true;
    let without = fixture.plan();
    assert!(without.problems.is_empty(), "{:?}", without.problems);
    assert!(without.diffs.iter().all(|d| !d.base));
    assert!(
        without.stale.contains(&BASE.to_owned()),
        "{:?}",
        without.stale
    );
    let report = execute(&without, &fixture.root).unwrap();
    assert!(!mapset.join(BASE).exists());
    assert_eq!(
        fs::read_to_string(report.backup_dir.unwrap().join(BASE)).unwrap(),
        written
    );
    assert_eq!(Manifest::load(&fixture.root).hitsound_diff, None);
}

#[test]
fn base_hitsound_difficulty_never_replaces_a_mappers_file() {
    let mut fixture = Fixture::new();
    fixture.project.export.base_hitsound_diff = true;
    fs::write(fixture.project.mapset_dir.join(BASE), MAP).unwrap();
    let plan = fixture.plan();
    assert!(
        plan.problems
            .iter()
            .any(|p| p.to_string().contains("was not written by hitsounds-rs")),
        "{:?}",
        plan.problems
    );
}

#[test]
fn base_hitsound_difficulty_goes_to_the_export_folder_in_hitsound_only_mode() {
    let mut fixture = Fixture::new();
    fixture.project.export.write_mode = WriteMode::HitsoundOnly;
    fixture.project.export.base_hitsound_diff = true;
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    assert_eq!(plan.diffs.len(), 2);
    let report = execute(&plan, &fixture.root).unwrap();
    assert!(report.out_dir.join(BASE).is_file());
    assert!(report.out_dir.join("audio.wav").is_file());
    assert!(!fixture.project.mapset_dir.join(BASE).exists());
    assert_eq!(fs::read_to_string(fixture.map()).unwrap(), MAP);
}

#[test]
fn hierarchy_export_matches_mapping_tools_reference() {
    // Mapping Tools 1.12.20 Hitsound Studio, with the same synthetic layers.
    // Compare the files and playback fields. Each writer formats timing differently.
    let mut fixture = Fixture::new();
    fs::remove_file(fixture.project.mapset_dir.join("drum-hitfinish.ogg")).unwrap();
    let (header, _) = MAP.split_once("[HitObjects]").unwrap();
    let times = [1000, 1500, 2000, 3000];
    let circles: String = times
        .iter()
        .map(|t| format!("256,192,{t},1,0,0:0:0:0:\r\n"))
        .collect();
    fs::write(fixture.map(), format!("{header}[HitObjects]\r\n{circles}")).unwrap();
    let kick = &mut fixture.project.channels[0];
    kick.events = times.to_vec();
    kick.volume = 0.75;
    fixture.project.diffs[0].overrides.clear();
    fixture.project.export.auto_fix = false;

    for (path, set, sound, events) in [
        ("pad.wav", SampleSet::Soft, Hitsound::Normal, [1003, 2000]),
        ("clap.wav", SampleSet::Soft, Hitsound::Clap, [1000, 2000]),
        (
            "whistle.wav",
            SampleSet::Normal,
            Hitsound::Whistle,
            [1000, 2000],
        ),
    ] {
        fs::copy(fixture.root.join("kick.wav"), fixture.root.join(path)).unwrap();
        let mut channel = Channel::new(0, path, set, sound);
        channel.sample = SampleSource::File { path: path.into() };
        channel.events = events.to_vec();
        channel.volume = 0.75;
        fixture.project.add_channel(channel);
    }

    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    let samples: Vec<_> = plan.samples.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(
        samples,
        [
            "drum-hitnormal.wav",
            "drum-hitnormal2.wav",
            "soft-hitclap.wav",
            "soft-hitwhistle.wav"
        ]
    );
    let doc = OsuDocument::parse(&plan.diffs[0].updated);
    let timeline = DiffTimeline::from_document(&doc).unwrap();
    let resolved = edge_sounds(
        &timeline,
        &doc.hit_objects().unwrap(),
        &doc.timing_points().unwrap(),
        SampleSet::Soft,
    );
    for (i, sounds) in resolved.iter().enumerate() {
        let mixed = i % 2 == 0;
        let normal = Playing {
            set: SampleSet::Drum,
            sound: Hitsound::Normal,
            index: if mixed { 1 } else { 2 },
            volume: 75,
        };
        let expected = if mixed {
            vec![
                normal,
                Playing {
                    set: SampleSet::Soft,
                    sound: Hitsound::Whistle,
                    index: 1,
                    volume: 75,
                },
                Playing {
                    set: SampleSet::Soft,
                    sound: Hitsound::Clap,
                    index: 1,
                    volume: 75,
                },
            ]
        } else {
            vec![normal]
        };
        assert_eq!(*sounds, expected, "at {} ms", times[i]);
    }
}

/// A 100 ms drum-like hit that needs no auto-fix, so it can be copied as is.
fn tone() -> AudioBuffer {
    let samples = (0..4_410)
        .map(|i| {
            let t = i as f32 / 44_100.0;
            0.8 * (-t * 40.0).exp() * (2.0 * std::f32::consts::PI * 180.0 * t).sin()
        })
        .collect();
    AudioBuffer {
        sample_rate: 44_100,
        channels: 1,
        samples,
    }
}

fn by_ext<'a>(plan: &'a ExportPlan, ext: &str) -> Vec<&'a SampleFile> {
    plan.samples
        .iter()
        .filter(|s| s.name.ends_with(ext))
        .collect()
}

#[test]
fn ogg_export_writes_vorbis_and_replaces_the_previous_wav() {
    let mut fixture = Fixture::new();
    fs::write(fixture.root.join("kick.wav"), encode_pcm16(&tone())).unwrap();
    let wav = fixture.plan();
    assert!(wav.problems.is_empty(), "{:?}", wav.problems);
    assert!(
        by_ext(&wav, ".ogg").is_empty(),
        "16-bit WAV stays the default"
    );
    execute(&wav, &fixture.root).unwrap();
    fixture.project.schema = wav.schema.clone();

    fixture.project.export.single_format = SampleFormat::Ogg;
    fixture.project.export.mixed_format = SampleFormat::Ogg;
    let ogg = fixture.plan();
    assert!(ogg.problems.is_empty(), "{:?}", ogg.problems);
    let encoded = by_ext(&ogg, ".ogg");
    assert!(!encoded.is_empty());
    for sample in &encoded {
        assert_eq!(&sample.bytes[..4], b"OggS");
        assert!(sample.size >= crate::sample_checks::MIN_AUDIBLE_BYTES);
        let decoded = hs_audio::decode_bytes(sample.bytes.clone(), "ogg").unwrap();
        assert!(decoded.peak() > 0.1, "{}", sample.name);
    }
    // Blanks stay the 44-byte WAV in every format.
    assert!(by_ext(&ogg, ".wav").iter().all(|s| s.size == 44));
    // Every WAV the first export wrote under a stem that is now OGG is removed, so it
    // cannot shadow the OGG (osu! looks for .wav first).
    for sample in by_ext(&wav, ".wav").into_iter().filter(|s| s.size > 44) {
        let stem = file_stem(&sample.name);
        assert!(
            encoded.iter().any(|s| file_stem(&s.name) == stem),
            "{stem} was rewritten"
        );
        assert!(ogg.stale.contains(&sample.name), "{} is stale", sample.name);
    }
    execute(&ogg, &fixture.root).unwrap();
    for sample in &encoded {
        let stem = file_stem(&sample.name);
        assert!(fixture.project.mapset_dir.join(&sample.name).is_file());
        assert!(
            !fixture
                .project
                .mapset_dir
                .join(format!("{stem}.wav"))
                .exists()
        );
    }
}

#[test]
fn same_as_source_copies_an_unchanged_ogg_and_re_encodes_otherwise() {
    let mut fixture = Fixture::new();
    fixture.project.diffs[0].overrides.clear();
    fixture.project.diffs[0].tick_policy = TickPolicy::Ignore;
    let source = crate::encode::encode_vorbis(&tone()).unwrap();
    fs::write(fixture.root.join("kick.ogg"), &source).unwrap();
    fixture.project.channels[0].sample = SampleSource::File {
        path: "kick.ogg".into(),
    };
    fixture.project.export.single_format = SampleFormat::Source;
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    let copied = by_ext(&plan, ".ogg");
    assert_eq!(copied.len(), 1);
    assert_eq!(copied[0].bytes, source, "copied byte for byte");
    assert!(copied[0].content.ends_with("(source file copied as is)"));
    assert!(copied[0].copied);

    // Asking for 16-bit WAV re-encodes the same source.
    fixture.project.export.single_format = SampleFormat::Wav16;
    let plan = fixture.plan();
    let wav = by_ext(&plan, ".wav");
    assert_eq!(wav.len(), 1);
    assert_eq!(crate::wav::wav_encoding(&wav[0].bytes), Some((1, 16)));

    // Channel volume goes to the greenline (D-44), not into the file: still a copy.
    fixture.project.channels[0].volume = 0.5;
    fixture.project.export.single_format = SampleFormat::Source;
    assert_eq!(by_ext(&fixture.plan(), ".ogg")[0].bytes, source);

    // An auto-fix (here: 20 ms of leading silence trimmed) changes the audio, so it
    // is re-encoded, and an OGG source stays OGG.
    let mut late = tone();
    late.samples.splice(0..0, std::iter::repeat_n(0.0, 882));
    fs::write(
        fixture.root.join("kick.ogg"),
        crate::encode::encode_vorbis(&late).unwrap(),
    )
    .unwrap();
    fixture.library.clear();
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    let encoded = by_ext(&plan, ".ogg");
    assert_eq!(encoded.len(), 1);
    assert!(!encoded[0].fixes.is_empty());
    assert!(!encoded[0].content.contains("copied"));
    let decoded = hs_audio::decode_bytes(encoded[0].bytes.clone(), "ogg").unwrap();
    assert!(
        crate::sample_checks::impact_delay_ms(&decoded) <= crate::sample_checks::MAX_PEAK_DELAY_MS
    );
}

#[test]
fn same_as_source_writes_float_kit_keys_and_renders_as_16_bit() {
    // OQ-12: what people expect a hitsound file to be.
    let mut fixture = Fixture::new();
    fixture.project.diffs[0].overrides.clear();
    fixture.project.diffs[0].tick_policy = TickPolicy::Ignore;
    fixture.project.export.single_format = SampleFormat::Source;
    let float = crate::wav::encode_float32(&tone());
    for (path, expect) in [
        ("samples/kits/Piano/C5.wav", (1, 16)),
        ("samples/rendered/0123/b0-p0-k60-v127-500ms.wav", (1, 16)),
        ("samples/float.wav", (3, 32)),
    ] {
        fs::create_dir_all(fixture.root.join(path).parent().unwrap()).unwrap();
        fs::write(fixture.root.join(path), &float).unwrap();
        fixture.project.channels[0].sample = SampleSource::File { path: path.into() };
        fixture.library.clear();
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let wav = by_ext(&plan, ".wav");
        assert_eq!(wav.len(), 1, "{path}");
        assert_eq!(
            crate::wav::wav_encoding(&wav[0].bytes),
            Some(expect),
            "{path}"
        );
    }
    // A 16-bit kit key is still copied byte for byte.
    let pcm = encode_pcm16(&tone());
    fs::write(fixture.root.join("samples/kits/Piano/C5.wav"), &pcm).unwrap();
    fixture.project.channels[0].sample = SampleSource::File {
        path: "samples/kits/Piano/C5.wav".into(),
    };
    fixture.library.clear();
    assert_eq!(by_ext(&fixture.plan(), ".wav")[0].bytes, pcm);
}

#[test]
fn a_single_source_below_full_gain_uses_the_single_format_but_is_not_copied() {
    let mut fixture = Fixture::new();
    fixture.project.diffs[0].overrides.clear();
    fixture.project.diffs[0].tick_policy = TickPolicy::Ignore;
    fs::write(fixture.root.join("kick.wav"), encode_pcm16(&tone())).unwrap();
    fs::write(
        fixture.root.join("clap.ogg"),
        crate::encode::encode_vorbis(&tone()).unwrap(),
    )
    .unwrap();
    // A quieter clap on the kick's hit: its slot holds one source at 50 % of the
    // hit's greenline volume (the kick sets that volume).
    let mut clap = Channel::new(0, "Clap", SampleSet::Soft, Hitsound::Clap);
    clap.sample = SampleSource::File {
        path: "clap.ogg".into(),
    };
    clap.volume = 0.5;
    clap.add_event(1000);
    fixture.project.add_channel(clap);
    fixture.project.export.single_format = SampleFormat::Source;
    fixture.project.export.mixed_format = SampleFormat::Wav16;
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    let clap = plan
        .samples
        .iter()
        .find(|s| s.name.starts_with("soft-hitclap"))
        .unwrap();
    assert!(clap.content.contains("50%"), "{}", clap.content);
    assert!(
        clap.name.ends_with(".ogg"),
        "single source, so the OGG source keeps OGG: {}",
        clap.name
    );
    assert!(
        !clap.content.contains("copied"),
        "its gain is baked in, so it is re-encoded"
    );
}

#[test]
fn a_shaped_single_source_uses_the_single_format_and_is_re_encoded() {
    // D-203: a boosted kick is still one source. It takes the single-sample
    // format (OGG), not the mixed one (WAV), and is never copied as it is.
    let mut fixture = Fixture::new();
    fixture.project.diffs[0].overrides.clear();
    fixture.project.diffs[0].tick_policy = TickPolicy::Ignore;
    fs::write(
        fixture.root.join("kick.ogg"),
        crate::encode::encode_vorbis(&tone()).unwrap(),
    )
    .unwrap();
    fixture.project.channels[0].sample = SampleSource::File {
        path: "kick.ogg".into(),
    };
    fixture.project.channels[0].sample_fx.gain = 1.5;
    fixture.project.export.single_format = SampleFormat::Ogg;
    fixture.project.export.mixed_format = SampleFormat::Wav16;
    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    let kick = plan
        .samples
        .iter()
        .find(|s| s.name.starts_with("drum-hitnormal"))
        .unwrap();
    assert!(kick.name.ends_with(".ogg"), "{}", kick.name);
    assert!(!kick.copied, "shaped, so re-encoded");
    let source = fs::read(fixture.root.join("kick.ogg")).unwrap();
    assert_ne!(kick.bytes, source);
}

#[test]
fn custom_slider_defaults_render_at_custom_indices_and_match_preview() {
    use crate::diff_plan::{PreviewDiff, preview};
    let mut fixture = Fixture::new();
    // Two sliders: one at 2000 (head gets kick -> custom index), plus a tick at 2500.
    // Put a custom slide loop (slow swell > 5 ms peak) as mapset default, and a
    // per-set Normal override, plus a custom tick default.
    let mut swell = AudioBuffer::silent(44_100, 1, 2205); // 50 ms
    for i in 0..swell.samples.len() {
        swell.samples[i] = (i as f32 / swell.samples.len() as f32) * 0.5;
    }
    let swell_wav = encode_pcm16(&swell);
    let tick_wav = encode_pcm16(&tone());
    fs::write(fixture.root.join("slide_loop.wav"), &swell_wav).unwrap();
    fs::write(fixture.root.join("tick_def.wav"), &tick_wav).unwrap();

    fixture.project.channels[0].add_event(2000);
    fixture.project.diffs[0].overrides.clear();
    fixture.project.diffs[0].tick_policy = TickPolicy::Ignore;
    fixture.project.export.single_format = SampleFormat::Source;
    fixture.project.export.slider_samples.slide.all = SliderSample::File {
        path: "slide_loop.wav".into(),
        volume: 1.0,
    };
    fixture.project.export.slider_samples.tick.all = SliderSample::File {
        path: "tick_def.wav".into(),
        volume: 0.75,
    };

    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    let slide = plan
        .samples
        .iter()
        .find(|s| s.name.contains("-sliderslide"))
        .expect("default custom sliderslide exported");
    assert!(
        slide.issues.is_empty(),
        "sustained slide skips LatePeak: {:?}",
        slide.issues
    );
    assert!(
        slide.fixes.is_empty(),
        "sustained slide skips TrimmedLeadingSilence: {:?}",
        slide.fixes
    );
    assert_eq!(slide.bytes, swell_wav, "100% WAV copied unchanged (D-69)");

    let tick = plan
        .samples
        .iter()
        .find(|s| s.name.contains("-slidertick"))
        .expect("default custom slidertick exported");
    assert!(tick.content.contains("75%"), "baked gain: {}", tick.content);

    // Preview resolves the exact same custom slide and tick samples.
    let doc = OsuDocument::parse(MAP);
    let tl = DiffTimeline::from_document(&doc).unwrap();
    let objs = doc.hit_objects().unwrap();
    let pts = doc.timing_points().unwrap();
    let preview_hits = preview(
        &fixture.project,
        Some(&PreviewDiff {
            profile: &fixture.project.diffs[0],
            timeline: &tl,
            objects: &objs,
            points: &pts,
            general_set: SampleSet::Soft,
        }),
    )
    .unwrap();
    let has_slide = preview_hits.iter().flat_map(|h| &h.sounds).any(|s| {
        s.end_ms.is_some()
            && s.content.iter().any(|m| {
                m.source
                    == Source::File {
                        path: "slide_loop.wav".into(),
                        fx: None,
                    }
            })
    });
    assert!(has_slide, "preview hears custom default sliderslide");
    let has_tick = preview_hits.iter().flat_map(|h| &h.sounds).any(|s| {
        s.end_ms.is_none()
            && s.content.iter().any(|m| {
                m.source
                    == Source::File {
                        path: "tick_def.wav".into(),
                        fx: None,
                    }
                    && m.gain_pct == 75
            })
    });
    assert!(has_tick, "preview hears custom default slidertick at 75%");
}

#[test]
fn per_slider_custom_body_isolates_from_normal_sliders_and_handles_empty_head_and_mid_sv() {
    let map = "osu file format v14\n\n[General]\nSampleSet: Soft\n\n[Difficulty]\nSliderMultiplier: 1\nSliderTickRate: 1\n\n[TimingPoints]\n0,500,4,2,0,70,1,0\n2250,-50,4,2,0,70,0,0\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n256,192,2000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:\n256,192,4000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:\n256,192,6000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:\n";
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().to_path_buf();
    let mapset = root.join("mapset");
    fs::create_dir_all(&mapset).unwrap();
    fs::write(mapset.join("Hard.osu"), map).unwrap();
    fs::write(root.join("kick.wav"), encode_pcm16(&tone())).unwrap();
    fs::write(root.join("synth.wav"), encode_pcm16(&tone())).unwrap();

    let mut project = Project::new("test", &mapset);
    let mut kick = Channel::new(0, "Kick", SampleSet::Drum, Hitsound::Normal);
    kick.sample = SampleSource::File {
        path: "kick.wav".into(),
    };
    // Circle at 1000, overridden slider at 2000, normal slider at 4000; slider at 6000 has an EMPTY head.
    kick.events = vec![1000, 2000, 4000];
    project.add_channel(kick);
    let mut diff = DiffProfile::new("Hard.osu", "Hard");
    diff.overrides.push(Override::SliderBody {
        slider_time: 2000,
        sample_set: SampleSet::Auto,
        whistle: true,
        slide: Some(SliderSample::File {
            path: "synth.wav".into(),
            volume: 0.8,
        }),
        whistle_sample: Some(SliderSample::File {
            path: "synth.wav".into(),
            volume: 0.6,
        }),
    });
    diff.overrides.push(Override::SliderBody {
        slider_time: 6000,
        sample_set: SampleSet::Auto,
        whistle: false,
        slide: Some(SliderSample::File {
            path: "synth.wav".into(),
            volume: 1.0,
        }),
        whistle_sample: None,
    });
    project.diffs.push(diff);

    let mut library = SampleLibrary::new(&root, None);
    let first = plan(&project, &root, &mut library);
    assert!(first.problems.is_empty(), "{:?}", first.problems);

    // Verify indices: slider at 2000 and normal slider at 4000 MUST get distinct indices
    // so synth.wav never leaks onto the 4000 slider.
    let doc = OsuDocument::parse(&first.diffs[0].updated);
    let tl = DiffTimeline::from_document(&doc).unwrap();
    let objs = doc.hit_objects().unwrap();
    let pts = doc.timing_points().unwrap();
    let slides = slider_sounds::slides_with_object(&tl, &objs, &pts, SampleSet::Soft);
    let idx_at = |obj: usize, sound: SliderSound| {
        slides
            .iter()
            .find(|&&(o, _, _, p)| o == obj && p.sound == sound)
            .map(|&(_, _, _, p)| p)
            .unwrap()
    };
    let s2000 = idx_at(1, SliderSound::Slide);
    let w2000 = idx_at(1, SliderSound::Whistle);
    let s4000 = idx_at(2, SliderSound::Slide);
    let s6000 = idx_at(3, SliderSound::Slide);
    assert_ne!(
        s2000.index, s4000.index,
        "custom slider must not leak onto normal slider"
    );
    assert_eq!(s2000.index, w2000.index);
    assert_ne!(
        s6000.index, 0,
        "empty-head overridden slider gets a custom index"
    );
    assert_eq!(
        s6000.volume, 100,
        "empty-head slider keeps active greenline volume"
    );
    // Mid-slider SV greenline at 2250 inherited slider 2000's custom index.
    let sv = pts.iter().find(|p| (p.time - 2250.0).abs() < 0.1).unwrap();
    assert_eq!(sv.sample_index, s2000.index);
    assert!((sv.beat_length - (-50.0)).abs() < 1e-6, "SV preserved");

    // Circle at 1000 shares an index with either the 2000 or 4000 slider (total edge
    // indices <= 3, not 4).
    assert!(
        first.schema.len() <= 3,
        "circle still shares index: {:?}",
        first.schema
    );

    // Execute, then clear the 2000 override and re-export: stale slider files go away
    // and the mid-slider SV greenline restores its original index.
    execute(&first, &root).unwrap();
    project.schema = first.schema.clone();
    project.diffs[0].overrides.clear();
    let second = plan(&project, &root, &mut library);
    assert!(second.problems.is_empty(), "{:?}", second.problems);
    assert!(
        second
            .samples
            .iter()
            .all(|s| !s.name.contains("-sliderslide") && !s.name.contains("-sliderwhistle")),
        "custom slider samples cleared: {:?}",
        second.samples.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    assert!(
        second.stale.iter().any(|s| s.contains("-sliderslide")),
        "previous sliderslide marked stale: {:?}",
        second.stale
    );
    let doc2 = OsuDocument::parse(&second.diffs[0].updated);
    let pts2 = doc2.timing_points().unwrap();
    let sv2 = pts2.iter().find(|p| (p.time - 2250.0).abs() < 0.1).unwrap();
    assert_eq!(
        sv2.sample_index, 0,
        "mid-slider greenline restored on re-export"
    );
}

#[test]
fn auto_set_custom_slider_propagates_and_restores_mid_slider_sample_set() {
    // Head is Soft (from [TimingPoints] at 0), mid-slider SV greenline at 2250 switches
    // sample_set to Normal (1). Empty tail at 3000 and circle at 3500 follow it.
    let map = "osu file format v14\n\n[General]\nSampleSet: Soft\n\n[Difficulty]\nSliderMultiplier: 1\nSliderTickRate: 1\n\n[TimingPoints]\n0,500,4,2,0,70,1,0\n2250,-50,4,1,0,70,0,0\n\n[HitObjects]\n256,192,2000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:\n256,192,3500,1,0,0:0:0:0:\n";
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().to_path_buf();
    let mapset = root.join("mapset");
    fs::create_dir_all(&mapset).unwrap();
    fs::write(mapset.join("Hard.osu"), map).unwrap();
    fs::write(root.join("synth.wav"), encode_pcm16(&tone())).unwrap();

    let mut project = Project::new("test", &mapset);
    let mut diff = DiffProfile::new("Hard.osu", "Hard");
    diff.overrides.push(Override::SliderBody {
        slider_time: 2000,
        sample_set: SampleSet::Auto,
        whistle: false,
        slide: Some(SliderSample::File {
            path: "synth.wav".into(),
            volume: 1.0,
        }),
        whistle_sample: None,
    });
    project.diffs.push(diff);

    let mut library = SampleLibrary::new(&root, None);
    let first = plan(&project, &root, &mut library);
    assert!(first.problems.is_empty(), "{:?}", first.problems);

    let doc = OsuDocument::parse(&first.diffs[0].updated);
    let tl = DiffTimeline::from_document(&doc).unwrap();
    let objs = doc.hit_objects().unwrap();
    let pts = doc.timing_points().unwrap();
    let slides = slider_sounds::slides_with_object(&tl, &objs, &pts, SampleSet::Soft);
    let slider_spans: Vec<_> = slides
        .iter()
        .filter(|&&(o, start, _, _)| o == 0 && start < 2995)
        .collect();
    assert_eq!(
        slider_spans.len(),
        1,
        "custom slider stays one seamless span across mid-slider SV: {slider_spans:?}"
    );
    assert_eq!(slider_spans[0].1, 2000);
    assert_eq!(slider_spans[0].2, 2995);
    assert_eq!(slider_spans[0].3.set, SampleSet::Soft);
    let sv = pts.iter().find(|p| (p.time - 2250.0).abs() < 0.1).unwrap();
    assert_eq!(sv.sample_set, SampleSet::Soft);
    assert_eq!(sv.sample_index, slider_spans[0].3.index);
    assert!((sv.beat_length - (-50.0)).abs() < 1e-6);
    // Empty slider tail and post-slider circle still resolve to Normal.
    let edges = edge_sounds(&tl, &objs, &pts, SampleSet::Soft);
    assert_eq!(edges[1][0].set, SampleSet::Normal);
    assert_eq!(edges[2][0].set, SampleSet::Normal);

    // Execute, clear override, and re-export: mid-slider SV restores Normal + index 0.
    execute(&first, &root).unwrap();
    project.schema = first.schema.clone();
    project.diffs[0].overrides.clear();
    let second = plan(&project, &root, &mut library);
    assert!(second.problems.is_empty(), "{:?}", second.problems);
    let doc2 = OsuDocument::parse(&second.diffs[0].updated);
    let pts2 = doc2.timing_points().unwrap();
    let sv2 = pts2.iter().find(|p| (p.time - 2250.0).abs() < 0.1).unwrap();
    assert_eq!(sv2.sample_set, SampleSet::Normal);
    assert_eq!(sv2.sample_index, 0);
}

#[test]
fn custom_slider_body_handles_zero_ms_redlines_tail_fuzz_ticks_short_and_skin_override() {
    // Exercises six tricky custom-slider edge cases in one map:
    // 1. Slider at 0 ms before the first timing point (at 100 ms, Soft) with a Drum head hit.
    // 2. Slider at 1000..2000 crossing an uninherited BPM redline at 1500 ms.
    // 3. Slider at 3000..4000 with an SV greenline at 3996.5 (tail - 3.5 ms) and another
    //    slider at 5000..6000 with an existing tail greenline at 5998.5 (tail - 1.5 ms).
    // 4. Slider at 7000..8000 carrying both a custom body and a custom tick at 7500 ms.
    // 5. Short 5 ms slider at 9000..9005 (length 1 px at SM=1, beat=500 -> 5 ms).
    // 6. Slider at 10000..11000 overriding project Silent default back to SkinDefault.
    let map = "\
osu file format v14

[General]
SampleSet: Soft

[Difficulty]
SliderMultiplier: 1
SliderTickRate: 1

[TimingPoints]
100,500,4,2,0,70,1,0
1500,500,4,1,0,70,1,0
3996.5,-50,4,2,0,70,0,0
5998.5,-50,4,2,0,70,0,0

[HitObjects]
256,192,0,2,0,L|356:192,1,10,0|0,0:0|0:0,0:0:0:0:
256,192,1000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:
256,192,3000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:
256,192,5000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:
256,192,7000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:
256,192,9000,2,0,L|257:192,1,1,0|0,0:0|0:0,0:0:0:0:
256,192,10000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:
256,192,12000,1,0,0:0:0:0:
";
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().to_path_buf();
    let mapset = root.join("mapset");
    fs::create_dir_all(&mapset).unwrap();
    fs::write(mapset.join("Hard.osu"), map).unwrap();
    fs::write(root.join("kick.wav"), encode_pcm16(&tone())).unwrap();
    fs::write(root.join("slide.wav"), encode_pcm16(&tone())).unwrap();

    let mut project = Project::new("test", &mapset);
    project.export.slider_samples.slide.all = SliderSample::Silent;

    let mut ch = Channel::new(0, "DrumKick", SampleSet::Drum, Hitsound::Normal);
    ch.sample = SampleSource::File {
        path: "kick.wav".into(),
    };
    // Hits the 0 ms slider head (Drum normal vs Soft mapset set), the 7500 ms slider tick,
    // and the 6000 ms slider tail (editing 5998.5 in place via 2 ms fuzziness).
    ch.events = vec![0, 6000, 7500];
    project.add_channel(ch);

    let mut diff = DiffProfile::new("Hard.osu", "Hard");
    let custom_slide = SliderSample::File {
        path: "slide.wav".into(),
        volume: 1.0,
    };
    for t in [0, 1000, 3000, 5000, 7000, 9000] {
        diff.overrides.push(Override::SliderBody {
            slider_time: t,
            sample_set: SampleSet::Auto,
            whistle: false,
            slide: Some(custom_slide.clone()),
            whistle_sample: None,
        });
    }
    diff.overrides.push(Override::SliderBody {
        slider_time: 10000,
        sample_set: SampleSet::Auto,
        whistle: false,
        slide: Some(SliderSample::SkinDefault),
        whistle_sample: None,
    });
    project.diffs.push(diff);

    let mut library = SampleLibrary::new(&root, None);
    let first = plan(&project, &root, &mut library);
    assert!(first.problems.is_empty(), "{:?}", first.problems);

    // Mid-slider redline at 1500 kept uninherited=true and BPM=500 while adopting custom index.
    let doc = OsuDocument::parse(&first.diffs[0].updated);
    let pts = doc.timing_points().unwrap();
    let red = pts.iter().find(|p| (p.time - 1500.0).abs() < 0.1).unwrap();
    assert!(red.uninherited);
    assert!((red.beat_length - 500.0).abs() < 1e-6);
    assert_ne!(red.sample_index, 0);

    // Execute, clear overrides, re-export: mid-slider redline restores index 0 and Normal set.
    execute(&first, &root).unwrap();
    project.schema = first.schema.clone();
    project.diffs[0].overrides.clear();
    let second = plan(&project, &root, &mut library);
    assert!(second.problems.is_empty(), "{:?}", second.problems);
    let doc2 = OsuDocument::parse(&second.diffs[0].updated);
    let pts2 = doc2.timing_points().unwrap();
    let red2 = pts2.iter().find(|p| (p.time - 1500.0).abs() < 0.1).unwrap();
    assert_eq!(red2.sample_index, 0);
    assert_eq!(red2.sample_set, SampleSet::Normal);
}

#[test]
fn keysound_paths_are_read_with_either_separator() {
    // D-165: a project saved on Windows stores `samples\kits\…`.
    for path in [
        r"samples\kits\Piano\C4.wav",
        "samples/kits/Piano/C4.wav",
        r"samples\rendered\0123456789abcdef\b0.wav",
        r".\samples/kits\Piano\C4.wav",
    ] {
        assert!(is_keysound(Path::new(path)), "{path}");
    }
    for path in [r"samples\kick.wav", "kick.wav", r"stems\kits\x.wav", ""] {
        assert!(!is_keysound(Path::new(path)), "{path}");
    }
}

#[test]
fn clipping_mixes_use_soft_limiter_for_pcm_and_ogg_and_stay_unclipped_in_float_wav() {
    // D-219: summing two loud transients must not peak-normalise the quiet tail down.
    let mut fixture = Fixture::new();
    fixture.project.diffs[0].overrides.clear();
    fixture.project.diffs[0].tick_policy = TickPolicy::Ignore;
    fixture.project.export.auto_fix = false;
    // 100 ms sample: 1 ms hot transient at 0.9, then a 0.25 body (below -9.1 dBFS).
    let make_hit = |sign: f32| {
        let mut samples = vec![0.25 * sign; 4410];
        for s in &mut samples[..44] {
            *s = 0.9;
        }
        AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples,
        }
    };
    fs::write(fixture.root.join("kick.wav"), encode_pcm16(&make_hit(1.0))).unwrap();
    fs::write(fixture.root.join("layer.wav"), encode_pcm16(&make_hit(0.0))).unwrap();
    let mut layer = Channel::new(0, "Layer", SampleSet::Drum, Hitsound::Normal);
    layer.sample = SampleSource::File {
        path: "layer.wav".into(),
    };
    layer.add_event(1000);
    fixture.project.add_channel(layer);
    fixture.library.clear();

    // 16-bit PCM WAV: soft-limited to ~-0.1 dBFS at the peak, body stays at 0.25.
    fixture.project.export.mixed_format = SampleFormat::Wav16;
    let pcm_plan = fixture.plan();
    assert!(pcm_plan.problems.is_empty(), "{:?}", pcm_plan.problems);
    let pcm_file = pcm_plan
        .samples
        .iter()
        .find(|s| s.name.starts_with("drum-hitnormal") && s.mixes.len() == 2)
        .unwrap();
    let pcm = hs_audio::decode_bytes(pcm_file.bytes.clone(), "wav").unwrap();
    let ceiling = (-0.1_f64 / 8.6562).exp() as f32;
    assert!((pcm.peak() - ceiling).abs() < 1e-3, "peak={}", pcm.peak());
    assert!(
        (pcm.samples[200] - 0.25).abs() < 1e-3,
        "body must not drop: {}",
        pcm.samples[200]
    );

    // Ogg Vorbis: soft-limited too, body stays near 0.25 rather than dropping ~6 dB.
    fixture.project.export.mixed_format = SampleFormat::Ogg;
    let ogg_plan = fixture.plan();
    assert!(ogg_plan.problems.is_empty(), "{:?}", ogg_plan.problems);
    let ogg_file = ogg_plan
        .samples
        .iter()
        .find(|s| s.name.starts_with("drum-hitnormal") && s.mixes.len() == 2)
        .unwrap();
    let ogg = hs_audio::decode_bytes(ogg_file.bytes.clone(), "ogg").unwrap();
    assert!(
        (ogg.samples[200] - 0.25).abs() < 0.02,
        "ogg body must not drop: {}",
        ogg.samples[200]
    );

    // 32-bit float WAV: unclipped sum preserved (> 1.0).
    fixture.project.export.mixed_format = SampleFormat::WavFloat;
    let float_plan = fixture.plan();
    assert!(float_plan.problems.is_empty(), "{:?}", float_plan.problems);
    let float_file = float_plan
        .samples
        .iter()
        .find(|s| s.name.starts_with("drum-hitnormal") && s.mixes.len() == 2)
        .unwrap();
    let float = hs_audio::decode_bytes(float_file.bytes.clone(), "wav").unwrap();
    assert!(
        (float.peak() - 1.8).abs() < 1e-2,
        "float WAV keeps unclipped peak: {}",
        float.peak()
    );
    assert!((float.samples[200] - 0.25).abs() < 1e-3);
}

#[test]
fn default_hitnormal_fallback_keeps_difficulty_volume_until_envelope_or_fixed_is_set() {
    // D-220: MAP's timing points sit at 75 %. With Match-hit volume and no Hit Volume
    // curve, empty objects playing the default hitnormal stay at 75 % instead of
    // jumping to 100 % — including right after a muted 5 % slider end.
    let mut fixture = custom_default_fixture(false);
    fixture.project.fallback = hs_core::FallbackTarget::DefaultHitnormal;
    fixture.project.diffs[0].overrides.clear();
    fixture.project.diffs[0].tick_policy = TickPolicy::Ignore;
    fixture.project.diffs[0].slider_end_mute = Some(hs_core::SliderEndMute {
        muted: vec![1],
        ..hs_core::SliderEndMute::default()
    });
    let volume_at = |plan: &ExportPlan, time: hs_core::Ms| -> u32 {
        let doc = OsuDocument::parse(&plan.diffs[0].updated);
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let sounds = edge_sounds(
            &tl,
            &doc.hit_objects().unwrap(),
            &doc.timing_points().unwrap(),
            general_sample_set(&doc),
        );
        let idx = tl.edges.iter().position(|e| e.time == time).unwrap();
        sounds[idx][0].volume
    };

    let plan = fixture.plan();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    // 1000 ms is the kick channel (100 %); 2000 ms is an empty slider head (75 %);
    // 3000 ms is the muted tail (5 %); 4500 ms is an empty circle (restored to 75 %).
    assert_eq!(volume_at(&plan, 1000), 100);
    assert_eq!(volume_at(&plan, 2000), 75);
    assert_eq!(volume_at(&plan, 3000), 5);
    assert_eq!(volume_at(&plan, 4500), 75);

    // Fixed volume overrides the map's greenline volume.
    fixture.project.export.default_hitnormal.volume = Some(0.6);
    let fixed_plan = fixture.plan();
    assert!(fixed_plan.problems.is_empty(), "{:?}", fixed_plan.problems);
    assert_eq!(volume_at(&fixed_plan, 2000), 60);
    assert_eq!(volume_at(&fixed_plan, 4500), 60);

    // Match-hit volume with a Hit Volume curve follows the curve.
    fixture.project.export.default_hitnormal.volume = None;
    fixture.project.volume = hs_core::VolumeEnvelope::new(vec![hs_core::VolumePoint {
        time: 0,
        volume: 55,
        curve: hs_core::Curve::Step,
    }]);
    let curved_plan = fixture.plan();
    assert!(
        curved_plan.problems.is_empty(),
        "{:?}",
        curved_plan.problems
    );
    assert_eq!(volume_at(&curved_plan, 2000), 55);
    assert_eq!(volume_at(&curved_plan, 4500), 55);

    // Per-difficulty volume override also takes precedence over the difficulty's greenlines.
    fixture.project.volume = hs_core::VolumeEnvelope::default();
    fixture.project.diffs[0].volume =
        Some(hs_core::VolumeEnvelope::new(vec![hs_core::VolumePoint {
            time: 0,
            volume: 45,
            curve: hs_core::Curve::Step,
        }]));
    let diff_curved = fixture.plan();
    assert!(
        diff_curved.problems.is_empty(),
        "{:?}",
        diff_curved.problems
    );
    assert_eq!(volume_at(&diff_curved, 2000), 45);
    assert_eq!(volume_at(&diff_curved, 4500), 45);
}

#[test]
fn default_hitnormal_reexport_and_preview_restore_baseline_volumes_and_keep_mapper_edits() {
    // D-220: Direct export writes greenlines into the `.osu` on disk; re-exports and
    // post-export previews must recover the mapper's baseline volumes via Manifest while
    // preserving edits the mapper makes in osu!.
    let mut fixture = custom_default_fixture(false);
    fixture.project.fallback = hs_core::FallbackTarget::DefaultHitnormal;
    fixture.project.diffs[0].overrides.clear();
    fixture.project.diffs[0].tick_policy = TickPolicy::Ignore;
    fixture.project.diffs[0].slider_end_mute = Some(hs_core::SliderEndMute {
        muted: vec![1],
        ..hs_core::SliderEndMute::default()
    });
    let volume_at = |plan: &ExportPlan, time: hs_core::Ms| -> u32 {
        let doc = OsuDocument::parse(&plan.diffs[0].updated);
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let sounds = edge_sounds(
            &tl,
            &doc.hit_objects().unwrap(),
            &doc.timing_points().unwrap(),
            general_sample_set(&doc),
        );
        let idx = tl.edges.iter().position(|e| e.time == time).unwrap();
        sounds[idx][0].volume
    };
    let preview_gain_at = |fixture: &Fixture, time: hs_core::Ms| -> f32 {
        let doc = OsuDocument::parse(&fs::read_to_string(fixture.map()).unwrap());
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let hits = crate::diff_plan::preview_in_project(
            &fixture.project,
            Some(&crate::diff_plan::PreviewDiff {
                profile: &fixture.project.diffs[0],
                timeline: &tl,
                objects: &doc.hit_objects().unwrap(),
                points: &doc.timing_points().unwrap(),
                general_set: general_sample_set(&doc),
            }),
            None,
            &fixture.root,
        )
        .unwrap();
        hits.iter().find(|h| h.time == time).unwrap().sounds[0].gain
    };

    // Export #1: 1000 ms kick = 100 %, 3000 ms muted tail = 5 %, 2000/4500 = 75 %.
    let p1 = fixture.plan();
    assert!(p1.problems.is_empty(), "{:?}", p1.problems);
    execute(&p1, &fixture.root).unwrap();
    fixture.project.schema = p1.schema;

    // Unmute slider tail and delete kick at 1000 ms: both must revert to baseline 75 %
    // in both live preview and Direct re-export #2.
    fixture.project.diffs[0].slider_end_mute = None;
    fixture.project.channels[0].remove_event(1000);
    assert!((preview_gain_at(&fixture, 1000) - 0.75 * 0.8).abs() < 1e-4);
    assert!((preview_gain_at(&fixture, 3000) - 0.75 * 0.8).abs() < 1e-4);
    let p2 = fixture.plan();
    assert!(p2.problems.is_empty(), "{:?}", p2.problems);
    assert_eq!(volume_at(&p2, 1000), 75);
    assert_eq!(volume_at(&p2, 3000), 75);
    assert_eq!(volume_at(&p2, 4500), 75);
    execute(&p2, &fixture.root).unwrap();
    fixture.project.schema = p2.schema;

    // Export #3 with a Hit Volume curve (55 %) -> execute -> clear curve -> Export #4
    // and preview recover baseline 75 %.
    fixture.project.volume = hs_core::VolumeEnvelope::new(vec![hs_core::VolumePoint {
        time: 0,
        volume: 55,
        curve: hs_core::Curve::Step,
    }]);
    let p3 = fixture.plan();
    assert!(p3.problems.is_empty(), "{:?}", p3.problems);
    assert_eq!(volume_at(&p3, 2000), 55);
    execute(&p3, &fixture.root).unwrap();
    fixture.project.schema = p3.schema;

    fixture.project.volume = hs_core::VolumeEnvelope::default();
    assert!((preview_gain_at(&fixture, 2000) - 0.75 * 0.8).abs() < 1e-4);
    let p4 = fixture.plan();
    assert!(p4.problems.is_empty(), "{:?}", p4.problems);
    assert_eq!(volume_at(&p4, 2000), 75);
    assert_eq!(volume_at(&p4, 4500), 75);
    execute(&p4, &fixture.root).unwrap();

    // Mapper edits the `.osu` timing point at 2000 ms to 85 % in osu!: Export #5 respects it.
    let edited = fs::read_to_string(fixture.map())
        .unwrap()
        .replace("2000,-100,4,2,2,75,0,1", "2000,-100,4,2,2,85,0,1")
        .replace("2000,-100,4,2,1,75,0,1", "2000,-100,4,2,1,85,0,1")
        .replace("2000,-100,4,2,0,75,0,1", "2000,-100,4,2,0,85,0,1");
    fs::write(fixture.map(), edited).unwrap();
    let p5 = fixture.plan();
    assert!(p5.problems.is_empty(), "{:?}", p5.problems);
    assert_eq!(volume_at(&p5, 2000), 85);
    assert_eq!(volume_at(&p5, 4500), 85);
}

#[test]
fn slot_handling_matches_export_across_single_mixed_keysound_and_skin_slider() {
    // D-219: preview and export share `slot_handling` so single-source copies, keysound
    // float WAVs, OGG copies, SkinSlider slots, and float/PCM mixes never drift.
    let mut fixture = Fixture::new();
    let float = crate::wav::encode_float32(&tone());
    let ogg = crate::encode::encode_vorbis(&tone()).unwrap();
    fs::create_dir_all(fixture.root.join("samples/kits/Piano")).unwrap();
    fs::write(fixture.root.join("samples/kits/Piano/C5.wav"), &float).unwrap();
    fs::write(fixture.root.join("samples/float.wav"), &float).unwrap();
    fs::write(fixture.root.join("samples/hit.ogg"), &ogg).unwrap();
    fs::write(fixture.root.join("samples/hit.mp3"), b"mp3").unwrap();

    let single = |path: &str, gain_pct: u8| {
        BTreeSet::from([SourceMix {
            source: Source::File {
                path: path.into(),
                fx: None,
            },
            gain_pct,
        }])
    };

    let mut settings = hs_core::project::ExportSettings {
        single_format: SampleFormat::Source,
        mixed_format: SampleFormat::Wav16,
        ..Default::default()
    };
    // Keysound float WAV under Source re-encodes to Wav16 -> SoftLimit.
    assert_eq!(
        slot_handling(
            &single("samples/kits/Piano/C5.wav", 100),
            &settings,
            &mut fixture.library
        ),
        SlotHandling::SoftLimit
    );
    // Plain float WAV under Source stays float -> Float.
    assert_eq!(
        slot_handling(
            &single("samples/float.wav", 100),
            &settings,
            &mut fixture.library
        ),
        SlotHandling::Float
    );
    // MP3 under Source re-encodes to Wav16 -> SoftLimit.
    assert_eq!(
        slot_handling(
            &single("samples/hit.mp3", 100),
            &settings,
            &mut fixture.library
        ),
        SlotHandling::SoftLimit
    );
    // Full-gain OGG under Ogg copies untouched unless auto_fix edits it -> CopyOrSoftLimit.
    settings.single_format = SampleFormat::Ogg;
    assert_eq!(
        slot_handling(
            &single("samples/hit.ogg", 100),
            &settings,
            &mut fixture.library
        ),
        SlotHandling::CopyOrSoftLimit
    );
    // Scaled OGG under Ogg re-encodes -> SoftLimit.
    assert_eq!(
        slot_handling(
            &single("samples/hit.ogg", 70),
            &settings,
            &mut fixture.library
        ),
        SlotHandling::SoftLimit
    );
    // Single SkinSlider follows mixed_format, matching `single_source` returning None.
    let skin_slider = BTreeSet::from([SourceMix {
        source: Source::SkinSlider {
            set: SampleSet::Soft,
            sound: hs_core::packing::SliderSound::Slide,
        },
        gain_pct: 100,
    }]);
    settings.single_format = SampleFormat::Wav16;
    settings.mixed_format = SampleFormat::WavFloat;
    assert_eq!(
        slot_handling(&skin_slider, &settings, &mut fixture.library),
        SlotHandling::Float
    );
}

#[test]
fn equal_time_redline_and_removed_greenline_restores_greenline_volume() {
    // D-220: a redline (75 %) and greenline (50 %) share timestamp 1000 ms. Export #1
    // places a 100 % kick at 1000 ms so `remove_redundant_greenlines` removes the 1000 ms
    // greenline. Deleting the kick must restore 50 %, not the redline's 75 %.
    let mut fixture = custom_default_fixture(false);
    let map = "osu file format v14\r\n\r\n[General]\r\nAudioFilename: audio.wav\r\nMode: 0\r\nSampleSet: Soft\r\n\r\n[Metadata]\r\nVersion: Hard\r\n\r\n[Difficulty]\r\nSliderMultiplier:1\r\nSliderTickRate:1\r\n\r\n[TimingPoints]\r\n0,500,4,2,0,75,1,0\r\n1000,500,4,2,0,75,1,0\r\n1000,-100,4,2,0,50,0,0\r\n\r\n[HitObjects]\r\n256,192,1000,1,0,0:0:0:0:\r\n256,192,2000,1,0,0:0:0:0:\r\n";
    fs::write(fixture.map(), map).unwrap();
    fixture.project.fallback = hs_core::FallbackTarget::DefaultHitnormal;
    fixture.project.diffs[0].overrides.clear();
    fixture.project.diffs[0].tick_policy = TickPolicy::Ignore;
    fixture.project.channels[0].events = vec![1000, 2000];
    let volume_at = |plan: &ExportPlan, time: hs_core::Ms| -> u32 {
        let doc = OsuDocument::parse(&plan.diffs[0].updated);
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let sounds = edge_sounds(
            &tl,
            &doc.hit_objects().unwrap(),
            &doc.timing_points().unwrap(),
            general_sample_set(&doc),
        );
        let idx = tl.edges.iter().position(|e| e.time == time).unwrap();
        sounds[idx][0].volume
    };

    // Export #1 writes 100 % on both 1000 ms (overwriting redline/greenline; redundant
    // greenline at 1000 ms is removed) and 2000 ms.
    let p1 = fixture.plan();
    assert!(p1.problems.is_empty(), "{:?}", p1.problems);
    assert_eq!(volume_at(&p1, 1000), 100);
    execute(&p1, &fixture.root).unwrap();
    fixture.project.schema = p1.schema;

    // Delete both kicks: 1000 ms and 2000 ms must recover the 50 % greenline, not 75 %.
    fixture.project.channels[0].events.clear();
    let p2 = fixture.plan();
    assert!(p2.problems.is_empty(), "{:?}", p2.problems);
    assert_eq!(volume_at(&p2, 1000), 50);
    assert_eq!(volume_at(&p2, 2000), 50);
}
