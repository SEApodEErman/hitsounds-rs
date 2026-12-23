use super::*;
use crate::Session;
use hs_core::import::plan::Home;
use osu_format::Hitsound;
use std::sync::Arc;

/// A decaying tone with a noise attack, distinct per seed.
fn hit(seed: u32, ms: usize, hz: f32, level: f32) -> AudioBuffer {
    let frames = ms * 44_100 / 1000;
    let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
    let mut noise = move || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
    };
    let samples = (0..frames)
        .map(|i| {
            let env = (-(i as f32) * 6.0 / frames as f32).exp();
            level
                * env
                * (0.6 * (i as f32 * hz * std::f32::consts::TAU / 44_100.0).sin() + 0.4 * noise())
        })
        .collect();
    AudioBuffer {
        sample_rate: 44_100,
        channels: 1,
        samples,
    }
}

fn write_wav(path: &Path, audio: &AudioBuffer) {
    std::fs::write(path, hs_export::wav::encode_pcm16(audio)).unwrap();
}

const TIMING: &str = "[TimingPoints]\n0,500,4,2,1,100,1,0\n";

/// A mapset with a played difficulty whose snare (soft clap) and tom (drum clap)
/// are mixed into `drum-hitclap3`, and a hat moved to drum by the tom.
fn mapset(root: &Path) -> PathBuf {
    let dir = root.join("Songs").join("1 Artist - Song");
    std::fs::create_dir_all(&dir).unwrap();
    let objects = [
        "256,192,1000,1,8,0:0:0:0:",
        "256,192,1500,1,8,0:0:0:0:",
        "256,192,2000,1,8,0:3:2:0:",
        "256,192,2500,1,8,0:3:3:0:",
        "256,192,3000,1,2,0:0:0:0:",
        "256,192,3500,1,2,0:0:0:0:",
        "256,192,4500,1,10,0:3:2:0:",
        // A plain slider, so its blank slides count.
        "0,0,5000,2,0,L|50:0,1,50",
    ]
    .join("\n");
    let osu = format!(
        "osu file format v14\n\n[General]\nAudioFilename: audio.mp3\nSampleSet: Soft\nMode: 0\n\n[Metadata]\nTitle:Song\nArtist:Artist\nVersion:Hitsounds\n\n{TIMING}\n[HitObjects]\n{objects}\n"
    );
    std::fs::write(dir.join("Artist - Song (me) [Hitsounds].osu"), osu).unwrap();
    let (snare, tom, hat) = (
        hit(1, 300, 220.0, 0.4),
        hit(2, 400, 90.0, 0.4),
        hit(3, 150, 3000.0, 0.3),
    );
    write_wav(&dir.join("soft-hitclap.wav"), &snare);
    write_wav(&dir.join("drum-hitclap2.wav"), &tom);
    write_wav(
        &dir.join("drum-hitclap3.wav"),
        &hs_audio::offline_mix::mix(&[(&snare, 0.6), (&tom, 1.0)]).unwrap(),
    );
    write_wav(&dir.join("soft-hitwhistle.wav"), &hat);
    write_wav(&dir.join("drum-hitwhistle2.wav"), &hat);
    std::fs::write(
        dir.join("soft-sliderslide.wav"),
        hs_export::wav::blank_wav(),
    )
    .unwrap();
    dir.canonicalize().unwrap()
}

fn session(root: &Path, dir: &Path) -> Session {
    Session::create(Arc::new(|_| {}), dir, &root.join("p"), None).unwrap()
}

fn colour(_: ChannelId) -> &'static str {
    "#123456"
}

#[test]
fn a_played_difficulty_imports_as_parts_and_rebuilds_every_hit() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path());
    let mut s = session(root.path(), &dir);
    s.begin_hitsound_import(&dir.join("Artist - Song (me) [Hitsounds].osu"), colour)
        .unwrap();
    let pending = s.hs_import.as_ref().unwrap();
    assert!(pending.unreadable.is_empty());
    let rows: Vec<(&str, SampleSet, Hitsound, Vec<Ms>)> = pending
        .plan
        .rows
        .iter()
        .map(|r| {
            (
                r.name.as_str(),
                r.set,
                r.key.part.hitsound,
                r.events.clone(),
            )
        })
        .collect();
    // The tom ranks above the snare and the hat it moved; both keep a Soft home.
    assert_eq!(
        rows,
        vec![
            (
                "drum-hitclap2",
                SampleSet::Drum,
                Hitsound::Clap,
                vec![2000, 2500, 4500]
            ),
            (
                "soft-hitwhistle",
                SampleSet::Soft,
                Hitsound::Whistle,
                vec![3000, 3500, 4500]
            ),
            (
                "soft-hitclap",
                SampleSet::Soft,
                Hitsound::Clap,
                vec![1000, 1500, 2500]
            ),
        ]
    );
    let check = pending.plan.check.as_ref().unwrap();
    // The snare sat at 60 % in its mix and comes back at 100 % (D-138): close.
    assert_eq!((check.matched, check.total), (6, 7), "{check:?}");
    assert_eq!(check.close, vec![2500]);
    assert!(check.different.is_empty());
    assert_eq!(pending.mixes().len(), 1);
    assert!(pending.rebuilt("drum-hitclap3.wav").is_some());
    // The shown project already has the channels; the real one gets them on Import.
    assert_eq!(s.shown().channels.len(), 3);
    assert!(s.project.channels.is_empty());
    let placed = s.commit_hitsound_import().unwrap();
    assert_eq!(placed.len(), 9);
    assert_eq!(s.project.channels.len(), 3);
    assert!(
        matches!(&s.project.channels[2].sample, SampleSource::File { path } if path.starts_with("samples"))
    );
    assert_eq!(
        s.project.export.slider_samples.slide.all,
        hs_core::SliderSample::Silent,
        "the blank slides mute slides (D-39, D-146)"
    );
    assert_eq!(
        s.project.export.slider_samples.whistle.all,
        hs_core::SliderSample::Silent,
        "the blank slides also silence whistles (D-146)"
    );
    assert!(s.hs_import.is_none());
    // One undo step takes it all back.
    s.step_history(false);
    assert!(s.project.channels.is_empty());
    assert_eq!(
        s.project.export.slider_samples.slide.all,
        hs_core::SliderSample::SkinDefault
    );
}

#[test]
fn into_an_open_project_a_matching_channel_is_reused() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path());
    let mut s = session(root.path(), &dir);
    // An existing snare channel (the same sound, from another copy) on Soft clap,
    // and a hat channel on the wrong slot, which isn't reused.
    let snare = s
        .import_audio(&dir.join("soft-hitclap.wav"), false)
        .unwrap();
    let hat = s
        .import_audio(&dir.join("soft-hitwhistle.wav"), false)
        .unwrap();
    for (name, path, set, sound) in [
        ("My snare", snare, SampleSet::Soft, Hitsound::Clap),
        ("My hat", hat, SampleSet::Drum, Hitsound::Clap),
    ] {
        s.edit(&Edit::AddChannel {
            props: ChannelProps {
                name: name.into(),
                color: "#000000".into(),
                sample_set: set,
                hitsound: sound,
                sample: SampleSource::File { path },
                volume: 1.0,
                sample_fx: hs_core::SampleFx::default(),
                stacked: Default::default(),
                kind: ChannelKind::Sample,
                instrument: None,
            },
            index: None,
            events: vec![1000],
            notes: Vec::new(),
        })
        .unwrap();
    }
    s.begin_hitsound_import(&dir.join("Artist - Song (me) [Hitsounds].osu"), colour)
        .unwrap();
    let pending = s.hs_import.as_ref().unwrap();
    let snare_row = pending
        .plan
        .rows
        .iter()
        .find(|r| r.name == "soft-hitclap")
        .unwrap();
    assert_eq!(pending.target(snare_row, &s.project), Target::Existing(1));
    let hat_row = pending
        .plan
        .rows
        .iter()
        .find(|r| r.name == "soft-hitwhistle")
        .unwrap();
    assert_eq!(pending.target(hat_row, &s.project), Target::New);
    assert_eq!(pending.new_ids(&s.project), vec![3, 4]);
    // A project without a volume curve takes the difficulty's.
    assert!(pending.replace_volume);
    let key = snare_row.key;
    s.commit_hitsound_import().unwrap();
    // The existing snare gets the imported hits it didn't have, once each.
    assert_eq!(s.project.channel(1).unwrap().events, vec![1000, 1500, 2500]);
    assert_eq!(s.project.channels.len(), 4);
    let _ = key;
}

#[test]
fn choices_in_the_tab_change_the_plan_and_the_ghosts() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path());
    let mut s = session(root.path(), &dir);
    s.begin_hitsound_import(&dir.join("Artist - Song (me) [Hitsounds].osu"), colour)
        .unwrap();
    let rows = s.hs_import.as_ref().unwrap().plan.rows.clone();
    let hat = rows[1].key;
    s.change_hitsound_import(HsChange::Skip {
        row: hat,
        skip: true,
    })
    .unwrap();
    assert_eq!(s.shown().channels.len(), 2);
    s.change_hitsound_import(HsChange::Move {
        row: rows[2].key,
        to: 0,
    })
    .unwrap();
    let pending = s.hs_import.as_ref().unwrap();
    assert_eq!(pending.plan.rows[0].key, rows[2].key);
    // The snare above the tom breaks the constraint the tom's moments came from.
    assert_eq!(pending.plan.broken.len(), 1);
    s.change_hitsound_import(HsChange::Home {
        part: rows[2].key.part,
        set: SampleSet::Drum,
    })
    .unwrap();
    assert_eq!(
        s.hs_import.as_ref().unwrap().plan.rows[0].home,
        Home::Chosen
    );
    s.cancel_hitsound_import();
    assert!(s.hs_import.is_none());
    assert!(s.shown().channels.is_empty());
}

#[test]
fn choosing_a_target_for_a_skipped_row_takes_it_back_in() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path());
    let mut s = session(root.path(), &dir);
    s.begin_hitsound_import(&dir.join("Artist - Song (me) [Hitsounds].osu"), colour)
        .unwrap();
    let row = s.hs_import.as_ref().unwrap().plan.rows[1].key;
    // Skipping a row can move it, so it is looked up again each time.
    let skipped = |s: &Session| {
        let rows = &s.hs_import.as_ref().unwrap().plan.rows;
        rows.iter().find(|r| r.key == row).unwrap().skipped
    };
    s.change_hitsound_import(HsChange::Skip { row, skip: true })
        .unwrap();
    assert!(skipped(&s));
    // One change does both: the app takes one job at a time, so a second would be lost.
    s.change_hitsound_import(HsChange::Target {
        row,
        target: Target::New,
    })
    .unwrap();
    assert!(!skipped(&s));
}

#[test]
fn a_sample_that_failed_to_copy_is_tried_again() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path());
    let mut s = session(root.path(), &dir);
    s.begin_hitsound_import(&dir.join("Artist - Song (me) [Hitsounds].osu"), colour)
        .unwrap();
    let (snare, away) = (dir.join("soft-hitclap.wav"), dir.join("away"));
    std::fs::rename(&snare, &away).unwrap();
    // Every try while the file is gone says so and imports nothing.
    for _ in 0..2 {
        let error = s.commit_hitsound_import().unwrap_err();
        assert!(error.contains("soft-hitclap.wav"), "{error}");
        let pending = s.hs_import.as_ref().unwrap();
        assert_eq!(pending.copy_failed, ["soft-hitclap.wav"]);
        assert!(s.project.channels.is_empty());
    }
    // Skipping the row is the way on without the file, and drops the warning.
    let row = s
        .hs_import
        .as_ref()
        .unwrap()
        .plan
        .rows
        .iter()
        .find(|r| r.name == "soft-hitclap")
        .unwrap()
        .key;
    for skip in [true, false] {
        s.change_hitsound_import(HsChange::Skip { row, skip })
            .unwrap();
        assert!(s.hs_import.as_ref().unwrap().copy_failed.is_empty());
    }
    std::fs::rename(&away, &snare).unwrap();
    s.commit_hitsound_import().unwrap();
    let channel = s
        .project
        .channels
        .iter()
        .find(|c| c.name == "soft-hitclap")
        .unwrap();
    let SampleSource::File { path } = &channel.sample else {
        panic!("the channel plays the skin's sound, not its own");
    };
    assert!(
        root.path().join("p.hsproj").join(path).is_file(),
        "{path:?}"
    );
}

#[test]
fn a_mania_layer_diff_imports_into_an_open_project() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path());
    let copy = root.path().join("Songs").join("1 Artist - Song - hs");
    std::fs::create_dir_all(&copy).unwrap();
    let text = "osu file format v14\n\n[General]\nSampleSet: Soft\nMode: 3\n\n[Metadata]\nVersion:hs layers\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n1500,-100,4,2,0,60,0,0\n\n[HitObjects]\n64,192,1000,1,0,1:1:0:100:kick\n448,192,1500,1,8,2:2:0:100:snare\n64,192,2000,1,0,1:1:0:100:kick\n";
    std::fs::write(copy.join("layers.osu"), text).unwrap();
    write_wav(&copy.join("kick.wav"), &hit(4, 300, 60.0, 0.5));
    write_wav(&copy.join("snare.wav"), &hit(1, 300, 220.0, 0.4));
    let mut s = session(root.path(), &dir);
    s.begin_hitsound_import(&copy.join("layers.osu"), colour)
        .unwrap();
    let pending = s.hs_import.as_ref().unwrap();
    let rows: Vec<(&str, SampleSet, Hitsound)> = pending
        .plan
        .rows
        .iter()
        .map(|r| (r.name.as_str(), r.set, r.key.part.hitsound))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("kick", SampleSet::Normal, Hitsound::Normal),
            ("snare", SampleSet::Soft, Hitsound::Clap)
        ]
    );
    assert!(pending.plan.check.is_none());
    s.commit_hitsound_import().unwrap();
    assert_eq!(s.project.channels[0].events, vec![1000, 2000]);
    assert_eq!(s.project.volume.scale_hit(100, 1500), 60);
}

/// Plans the import of a real difficulty and prints it. The `.osu` comes from
/// `HITSOUNDS_RS_IMPORT_OSU`; nothing from it is kept (CLAUDE.md).
#[test]
#[ignore = "needs a difficulty in HITSOUNDS_RS_IMPORT_OSU"]
fn a_real_difficulty_plans() {
    let osu = PathBuf::from(std::env::var_os("HITSOUNDS_RS_IMPORT_OSU").expect("set the .osu"));
    let started = std::time::Instant::now();
    let pending =
        PendingHitsounds::new(&osu, &Project::new("p", "."), Path::new("."), &|_| false).unwrap();
    eprintln!(
        "planned in {:?}; rows={}, instruments={}, detected_keysounds={}, unreadable {:?}",
        started.elapsed(),
        pending.plan.rows.len(),
        pending.plan.instruments.len(),
        pending.plan.detected_keysounds,
        pending.unreadable
    );
    for inst in &pending.plan.instruments {
        let low = inst
            .keys
            .keys()
            .next()
            .map(|&k| hs_core::kit::note_name(k, Some(MiddleC::C4)));
        let high = inst
            .keys
            .keys()
            .next_back()
            .map(|&k| hs_core::kit::note_name(k, Some(MiddleC::C4)));
        eprintln!(
            "INSTRUMENT {:20} {:?}-{:?} keys {:2} ({:?}..{:?}) notes {:4} len {}ms",
            inst.name,
            inst.set,
            inst.hitsound,
            inst.keys.len(),
            low,
            high,
            inst.notes.len(),
            inst.length_ms,
        );
    }
    for row in &pending.plan.rows {
        eprintln!(
            "{:28} {:?}-{:?} vol {:.2} hits {:4} mixes {} off {} {:?}",
            row.name,
            row.set,
            row.key.part.hitsound,
            row.volume,
            row.events.len(),
            row.mixes,
            row.off_volume,
            row.home
        );
    }
    for b in &pending.plan.broken {
        eprintln!(
            "broken {:?} above {:?}: {} moments",
            b.above,
            b.below,
            b.times.len()
        );
    }
    for m in pending.mixes() {
        eprintln!("mix {} = {:?} (left {:.3})", m.file, m.parts, m.residual);
    }
    let check = pending.plan.check.as_ref().unwrap();
    eprintln!(
        "check: {} of {} match, {} close, different at {:?}",
        check.matched,
        check.total,
        check.close.len(),
        check.different
    );
}

#[test]
fn a_difficulty_layer_and_a_pending_midi_import_refuse_it() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path());
    let mut s = session(root.path(), &dir);
    let file = s.project.diffs[0].file.clone();
    s.select_diff(Some(file.clone())).unwrap();
    let osu = dir.join("Artist - Song (me) [Hitsounds].osu");
    assert!(
        s.begin_hitsound_import(&osu, colour)
            .unwrap_err()
            .contains("base layer")
    );
    // Switching to a difficulty while an import is open is also refused.
    s.select_diff(None).unwrap();
    s.begin_hitsound_import(&osu, colour).unwrap();
    assert!(s.select_diff(Some(file)).is_err());
}

#[test]
fn cancel_leaves_no_copied_samples_and_settings_re_matches_existing_channels() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path());
    let mut s = session(root.path(), &dir);
    let osu = dir.join("Artist - Song (me) [Hitsounds].osu");
    s.begin_hitsound_import(&osu, colour).unwrap();
    let samples_dir = root.path().join("p").join("samples");
    assert!(
        !samples_dir.exists() || std::fs::read_dir(&samples_dir).unwrap().next().is_none(),
        "preview must not copy files into samples/ before commit"
    );
    s.cancel_hitsound_import();
    assert!(!samples_dir.exists() || std::fs::read_dir(&samples_dir).unwrap().next().is_none());

    // Add an existing snare channel, open import, tweak settings -> still matches snare.
    let snare = s
        .import_audio(&dir.join("soft-hitclap.wav"), false)
        .unwrap();
    s.edit(&Edit::AddChannel {
        props: ChannelProps {
            name: "My snare".into(),
            color: "#000000".into(),
            sample_set: SampleSet::Soft,
            hitsound: Hitsound::Clap,
            sample: SampleSource::File { path: snare },
            volume: 1.0,
            sample_fx: hs_core::SampleFx::default(),
            stacked: Default::default(),
            kind: ChannelKind::Sample,
            instrument: None,
        },
        index: None,
        events: vec![1000],
        notes: Vec::new(),
    })
    .unwrap();
    s.begin_hitsound_import(&osu, colour).unwrap();
    let mut settings = s.hs_import.as_ref().unwrap().settings;
    settings.max_residual = 0.2;
    s.change_hitsound_import(HsChange::Settings(settings))
        .unwrap();
    let pending = s.hs_import.as_ref().unwrap();
    let snare_row = pending
        .plan
        .rows
        .iter()
        .find(|r| r.name == "soft-hitclap")
        .unwrap();
    assert_eq!(pending.target(snare_row, &s.project), Target::Existing(1));
    // Because existing snare (id 1) sits above new tom, existing_order_conflict is true.
    assert!(pending.existing_order_conflict);
    s.change_hitsound_import(HsChange::ReorderExisting(true))
        .unwrap();
    assert!(
        s.hs_import
            .as_ref()
            .unwrap()
            .plan
            .check
            .as_ref()
            .unwrap()
            .different
            .is_empty()
    );
    s.commit_hitsound_import().unwrap();
    // Tom is now ranked above existing My snare.
    let tom_pos = s
        .project
        .channels
        .iter()
        .position(|c| c.name == "drum-hitclap2")
        .unwrap();
    let snare_pos = s
        .project
        .channels
        .iter()
        .position(|c| c.name == "My snare")
        .unwrap();
    assert!(tom_pos < snare_pos);
}

#[test]
fn extra_diff_imports_minimal_overrides_and_diff_only_channel() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path());
    // Add a second gimmicky difficulty with an extra clap at 1250 and a diff-only bell at 6000.
    let gimmick_objects = [
        "256,192,1000,1,8,0:0:0:0:", // same snare as Base
        "256,192,1250,1,8,0:0:0:0:", // extra snare -> AddEvent
        "256,192,1500,1,0,0:0:0:0:", // plain normal where Base has snare -> RemoveEvent
        "256,192,6000,1,4,0:3:4:0:", // diff-only finish bell -> extra channel + AddEvent
    ]
    .join("\n");
    let gimmick_osu = format!(
        "osu file format v14\n\n[General]\nAudioFilename: audio.mp3\nSampleSet: Soft\nMode: 0\n\n[Metadata]\nTitle:Song\nArtist:Artist\nVersion:Gimmick\n\n{TIMING}\n[HitObjects]\n{gimmick_objects}\n"
    );
    let gimmick_file = "Artist - Song (me) [Gimmick].osu";
    std::fs::write(dir.join(gimmick_file), gimmick_osu).unwrap();
    write_wav(&dir.join("drum-hitfinish4.wav"), &hit(7, 300, 1400.0, 0.4));

    let mut s = session(root.path(), &dir);
    let osu = dir.join("Artist - Song (me) [Hitsounds].osu");
    s.begin_hitsound_import(&osu, colour).unwrap();
    s.change_hitsound_import(HsChange::OverrideDiff {
        file: gimmick_file.into(),
        include: true,
    })
    .unwrap();
    let pending = s.hs_import.as_ref().unwrap();
    assert_eq!(pending.overrides.extra_rows.len(), 1);
    assert_eq!(pending.overrides.diffs.len(), 1);
    assert_eq!(pending.overrides.diffs[0].add.len(), 2);
    assert_eq!(pending.overrides.diffs[0].remove.len(), 1);
    s.commit_hitsound_import().unwrap();
    // Diff-only bell channel exists with 0 base events, and Gimmick has its overrides.
    let bell = s
        .project
        .channels
        .iter()
        .find(|c| c.name == "drum-hitfinish4")
        .unwrap();
    assert!(bell.events.is_empty());
    let diff = s.project.diff(gimmick_file).unwrap();
    assert!(diff.overrides.contains(&hs_core::Override::AddEvent {
        channel: bell.id,
        time: 6000
    }));
}

#[test]
fn import_copies_custom_slider_body_samples_and_reports_active_playback() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("Songs").join("2 Artist - Sliders");
    std::fs::create_dir_all(&dir).unwrap();
    write_wav(&dir.join("soft-hitnormal.wav"), &hit(1, 200, 120.0, 0.7));
    std::fs::write(dir.join("normal-sliderslide16.wav"), vec![0u8; 44]).unwrap();
    write_wav(
        &dir.join("normal-sliderwhistle16.wav"),
        &hit(9, 400, 520.0, 0.5),
    );
    let osu_file = "Artist - Sliders (me) [Hard].osu";
    let osu = "\
osu file format v14

[General]
SampleSet: Soft
Mode: 0

[Metadata]
Version:Hard

[Difficulty]
SliderMultiplier:1
SliderTickRate:1

[TimingPoints]
0,500,4,2,1,100,1,0
1000,-100,4,2,16,65,0,0
1020,-100,4,1,16,45,0,0

[HitObjects]
0,0,1000,2,2,L|200:0,1,200,0|0,0:0|0:0,0:0:0:0:
";
    std::fs::write(dir.join(osu_file), osu).unwrap();

    let mut s = session(root.path(), &dir);
    s.begin_hitsound_import(&dir.join(osu_file), colour)
        .unwrap();
    let pending = s.hs_import.as_ref().unwrap();
    assert_eq!(pending.slider_body_counts(), (1, 1));
    assert!(
        pending
            .samples_to_copy()
            .contains(&"normal-sliderwhistle16.wav".to_owned())
    );
    s.commit_hitsound_import().unwrap();

    let copied = s
        .file()
        .parent()
        .unwrap()
        .join("samples/normal-sliderwhistle16.wav");
    assert!(copied.is_file(), "slider whistle copied into samples/");
    let diff = s.project.diff(osu_file).unwrap();
    assert_eq!(
        diff.overrides,
        vec![Override::SliderBody {
            slider_time: 1000,
            sample_set: SampleSet::Normal,
            whistle: true,
            slide: Some(SliderSample::Silent),
            whistle_sample: Some(SliderSample::File {
                path: PathBuf::from("samples/normal-sliderwhistle16.wav"),
                volume: 1.0,
            }),
        }]
    );

    // Selecting the diff resolves live playback for the slider body.
    s.select_diff(Some(osu_file.into())).unwrap();
    let play = &s.slider_plays()[&1000];
    assert_eq!(play.set, SampleSet::Normal);
    assert!(play.whistle);
    assert_eq!(
        play.slide,
        hs_export::ResolvedSliderSample::Silent {
            from: hs_export::SliderSampleOrigin::Override
        }
    );
    assert_eq!(
        play.whistle_sample,
        Some(hs_export::ResolvedSliderSample::File {
            path: PathBuf::from("samples/normal-sliderwhistle16.wav"),
            volume_pct: 100,
            from: hs_export::SliderSampleOrigin::Override,
        })
    );
}

#[test]
fn keysound_import_previews_in_memory_commits_instrument_kit_and_undoes() {
    let dir = tempfile::tempdir().unwrap();
    let mapset = dir.path().join("set");
    std::fs::create_dir_all(&mapset).unwrap();

    // Synthesize 6 clean harmonic piano-like tones (C4..A4) and 1 noisy drum clap.
    let piano = |midi: u8| -> AudioBuffer {
        let rate = 44_100u32;
        let hz = 440.0 * 2.0f32.powf((f32::from(midi) - 69.0) / 12.0);
        let frames = (rate as usize * 350) / 1000;
        let mut samples = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let t = i as f32 / rate as f32;
            let env = (-t * 4.5).exp();
            let v = 0.35
                * env
                * ((std::f32::consts::TAU * hz * t).sin()
                    + 0.4 * (std::f32::consts::TAU * 2.0 * hz * t).sin());
            samples.extend([v, v]);
        }
        AudioBuffer {
            sample_rate: rate,
            channels: 2,
            samples,
        }
    };
    let noise_clap = || -> AudioBuffer {
        let rate = 44_100u32;
        let frames = (rate as usize * 200) / 1000;
        let mut samples = Vec::with_capacity(frames * 2);
        let mut seed = 42u32;
        for i in 0..frames {
            let t = i as f32 / rate as f32;
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let n = (seed >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0;
            let v = 0.5 * n * (-t * 14.0).exp();
            samples.extend([v, v]);
        }
        AudioBuffer {
            sample_rate: rate,
            channels: 2,
            samples,
        }
    };

    let keys = [60u8, 62, 64, 65, 67, 69];
    for (i, &k) in keys.iter().enumerate() {
        let wav = hs_export::wav::encode_pcm16(&piano(k));
        std::fs::write(mapset.join(format!("soft-hitwhistle{}.wav", i + 2)), wav).unwrap();
    }
    std::fs::write(
        mapset.join("drum-hitclap2.wav"),
        hs_export::wav::encode_pcm16(&noise_clap()),
    )
    .unwrap();

    let osu_text = "\
osu file format v14

[General]
SampleSet: Soft
Mode: 0

[Metadata]
Title:Keys
Artist:Test
Version:Normal

[TimingPoints]
0,500,4,2,1,100,1,0

[HitObjects]
256,192,1000,1,2,0:0:2:0:
256,192,1500,1,2,0:0:3:0:
256,192,2000,1,2,0:0:4:0:
256,192,2500,1,2,0:0:5:0:
256,192,3000,1,2,0:0:6:0:
256,192,3500,1,2,0:0:7:0:
256,192,4000,1,8,0:3:2:0:
";
    let osu = mapset.join("Test - Keys (me) [Normal].osu");
    std::fs::write(&osu, osu_text).unwrap();

    let proj_path = dir.path().join("keys.hsproj");
    let mut session =
        crate::Session::create(std::sync::Arc::new(|_| {}), &mapset, &proj_path, None).unwrap();
    session.begin_hitsound_import(&osu, |_| "#4dd6c8").unwrap();

    // Preview leaves `samples/kits` untouched on disk while showing the folded instrument.
    assert!(!proj_path.join("samples").join("kits").exists());
    let pending = session.hs_import.as_ref().unwrap();
    assert_eq!(pending.plan.instruments.len(), 1);
    assert_eq!(pending.plan.instruments[0].keys.len(), 6);
    assert_eq!(pending.plan.rows.len(), 1);
    let preview_inst_id = session
        .shown()
        .channels
        .iter()
        .find(|c| c.is_instrument())
        .expect("folded instrument shown in preview")
        .id;
    // Clicking keys in the Piano Roll during preview must audition from memory (#2).
    // CI runners have no audio device. Playback reports the device's own error only
    // after the key's audio loaded; a key that failed to load gives another error.
    let device_error = session.playback.device_error().map(str::to_owned);
    match (
        session.audition_note(preview_inst_id, 60, 400),
        device_error,
    ) {
        (Ok(()), _) => {}
        (Err(e), Some(device)) if e == device => {}
        (Err(e), _) => panic!("preview piano-roll key audition failed to load the key: {e}"),
    }
    // Moving the folded instrument in unified rack order works (#3).
    let before_entries = session.hs_import.as_ref().unwrap().plan.rack_entries();
    assert_eq!(before_entries.len(), 2);
    let inst_entry = RackEntry::Instrument(0);
    let delta = if before_entries[0] == inst_entry {
        1
    } else {
        -1
    };
    session
        .change_hitsound_import(HsChange::MoveRackEntry {
            entry: inst_entry,
            delta,
        })
        .unwrap();
    let after_entries = session.hs_import.as_ref().unwrap().plan.rack_entries();
    assert_ne!(before_entries, after_entries);
    // Unfolding one instrument splits only that instrument back into sample rows (#16).
    session
        .change_hitsound_import(HsChange::UnfoldInstrument(0))
        .unwrap();
    assert!(
        session
            .hs_import
            .as_ref()
            .unwrap()
            .plan
            .instruments
            .is_empty()
    );
    assert_eq!(session.hs_import.as_ref().unwrap().plan.rows.len(), 7);
    // Re-enabling grouping folds it back cleanly.
    session
        .change_hitsound_import(HsChange::GroupKeysounds(true))
        .unwrap();
    assert_eq!(
        session.hs_import.as_ref().unwrap().plan.instruments.len(),
        1
    );

    // Commit writes the kit files under `samples/kits/` and creates 1 instrument + 1 drum.
    session.commit_hitsound_import().unwrap();
    let inst_ch = session
        .project
        .channels
        .iter()
        .find(|c| c.is_instrument())
        .expect("instrument channel committed");
    assert_eq!(inst_ch.notes.len(), 6);
    let Some(InstrumentSource::Kit(kit)) = &inst_ch.instrument else {
        panic!("expected Kit source");
    };
    let first_kit_name = kit.name.clone();
    assert_eq!(kit.variants[0].keys.len(), 6);
    for file in kit.variants[0].keys.values() {
        let p = proj_path.join(kit.copy_path(&kit.variants[0], file));
        assert!(p.is_file(), "kit key file missing: {}", p.display());
    }

    // One undo step removes both imported channels cleanly.
    session.step_history(false);
    assert!(session.project.channels.is_empty());

    // Re-importing after undo avoids colliding with the existing kit folder on disk (#4).
    session.begin_hitsound_import(&osu, |_| "#4dd6c8").unwrap();
    let second_kits = session
        .hs_import
        .as_ref()
        .unwrap()
        .instrument_kits(&session.project);
    assert_eq!(second_kits.len(), 1);
    assert_ne!(
        second_kits[0].1.name.to_ascii_lowercase(),
        first_kit_name.to_ascii_lowercase(),
        "re-imported kit must not overwrite the undone kit folder on disk"
    );
    session.cancel_hitsound_import();
}
