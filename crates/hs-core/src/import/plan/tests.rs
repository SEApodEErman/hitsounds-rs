use super::*;
use crate::import::source::{self, Folder};
use crate::{Channel, SampleSource};
use osu_format::OsuDocument;
use std::path::PathBuf;

fn folder(names: &[&str]) -> Folder {
    Folder::new(names.iter().map(|&n| (n.to_owned(), 5000)))
}

fn comp(files: &[(&str, &[(usize, f32)])], unresolved: &[usize]) -> Composition {
    Composition {
        files: files
            .iter()
            .map(|&(n, c)| (n.to_owned(), c.to_vec()))
            .collect(),
        unresolved: unresolved.iter().copied().collect(),
        pitches: BTreeMap::new(),
    }
}

fn doc(objects: &str) -> String {
    format!(
        "osu file format v14\n\n[General]\nSampleSet: Soft\nMode: 0\n\n[Metadata]\nVersion:hs\n\n[TimingPoints]\n0,500,4,2,1,100,1,0\n\n[HitObjects]\n{objects}"
    )
}

fn read(text: &str, files: &[&str]) -> SourceDiff {
    source::read(&OsuDocument::parse(text), &folder(files)).unwrap()
}

fn row<'a>(p: &'a Plan, name: &str) -> &'a Row {
    p.rows
        .iter()
        .find(|r| r.name == name)
        .unwrap_or_else(|| panic!("no row {name}: {:?}", p.rows))
}

const SNARE: usize = 0;
const TOM: usize = 1;
const HAT: usize = 2;

/// A snare alone on Soft clap, a tom alone on Drum clap, both mixed into
/// `drum-hitclap3`; a hat alone on Soft whistle, moved to Drum whistle by a drum
/// clap on the same object.
fn snare_and_tom() -> (SourceDiff, Composition) {
    let objects = [
        // Index 1: snare alone (soft clap), twice.
        "256,192,1000,1,8,0:0:0:0:",
        "256,192,1500,1,8,0:0:0:0:",
        // Index 2: tom alone (drum clap).
        "256,192,2000,1,8,0:3:2:0:",
        // Index 3: snare + tom, mixed into drum-hitclap3.
        "256,192,2500,1,8,0:3:3:0:",
        // Index 1: hat alone on soft whistle, three times.
        "256,192,3000,1,2,0:0:0:0:",
        "256,192,3500,1,2,0:0:0:0:",
        "256,192,4000,1,2,0:0:0:0:",
        // Index 2: hat + tom: the tom's drum set moves the hat to drum-hitwhistle2.
        "256,192,4500,1,10,0:3:2:0:",
    ]
    .join("\n");
    let s = read(
        &doc(&objects),
        &[
            "soft-hitclap.wav",
            "drum-hitclap2.wav",
            "drum-hitclap3.wav",
            "soft-hitwhistle.wav",
            "drum-hitwhistle2.wav",
        ],
    );
    let c = comp(
        &[
            ("soft-hitclap.wav", &[(SNARE, 1.0)]),
            ("drum-hitclap2.wav", &[(TOM, 1.0)]),
            ("drum-hitclap3.wav", &[(SNARE, 0.6), (TOM, 1.0)]),
            ("soft-hitwhistle.wav", &[(HAT, 1.0)]),
            ("drum-hitwhistle2.wav", &[(HAT, 1.0)]),
        ],
        &[],
    );
    (s, c)
}

#[test]
fn a_mixed_snare_keeps_its_soft_home_and_the_tom_ranks_above_it() {
    let (s, c) = snare_and_tom();
    let p = plan(&s, &c, &Choices::default());
    let snare = row(&p, "soft-hitclap");
    assert_eq!(
        (snare.set, snare.key.part.hitsound),
        (SampleSet::Soft, Hitsound::Clap)
    );
    assert_eq!(snare.events, vec![1000, 1500, 2500]);
    assert_eq!(snare.mixes, 1);
    assert!(
        matches!(snare.home, Home::Alone { count: 2, .. }),
        "{:?}",
        snare.home
    );
    let tom = row(&p, "drum-hitclap2");
    assert_eq!(tom.set, SampleSet::Drum);
    assert_eq!(tom.events, vec![2000, 2500, 4500]);
    let pos = |n: &str| p.rows.iter().position(|r| r.name == n).unwrap();
    assert!(pos("drum-hitclap2") < pos("soft-hitclap"), "{:?}", p.rows);
    assert!(p.broken.is_empty());
    // The snare sat at 60 % in its one mix and comes back at 100 % there.
    assert_eq!(snare.volume, 1.0);
    assert_eq!(snare.off_volume, 1);
}

#[test]
fn a_whistle_moved_to_drum_by_a_drum_clap_keeps_its_soft_home() {
    let (s, c) = snare_and_tom();
    let p = plan(&s, &c, &Choices::default());
    // The hat is one row, on Soft whistle, playing at every one of its times.
    let hats: Vec<&Row> = p
        .rows
        .iter()
        .filter(|r| r.key.part.sound == PartSound::Audio(HAT))
        .collect();
    assert_eq!(hats.len(), 1);
    assert_eq!(hats[0].set, SampleSet::Soft);
    assert_eq!(hats[0].events, vec![3000, 3500, 4000, 4500]);
    assert_eq!(hats[0].sample.as_deref(), Some("soft-hitwhistle.wav"));
    assert!(
        matches!(&hats[0].home, Home::Alone { count: 3, moved } if moved == &vec![(SampleSet::Drum, 1)])
    );
    // Rebuilt, every object plays what it did: the snare merges into drum again.
    let check = p.check.unwrap();
    assert!(check.different.is_empty(), "{:?}", check.different);
    assert_eq!(check.total, 8);
}

#[test]
fn a_part_that_never_plays_alone_takes_the_set_it_occurs_in_most() {
    let objects = [
        "256,192,1000,1,2,0:3:2:0:",
        "256,192,1500,1,2,0:3:2:0:",
        "256,192,2000,1,2,0:0:3:0:",
    ]
    .join("\n");
    let s = read(
        &doc(&objects),
        &["drum-hitwhistle2.wav", "soft-hitwhistle3.wav"],
    );
    // Part 5 is only ever heard with part 6.
    let c = comp(
        &[
            ("drum-hitwhistle2.wav", &[(5, 1.0), (6, 0.8)]),
            ("soft-hitwhistle3.wav", &[(5, 1.0), (6, 1.0)]),
        ],
        &[],
    );
    let p = plan(&s, &c, &Choices::default());
    let five = p
        .rows
        .iter()
        .find(|r| r.key.part.sound == PartSound::Audio(5))
        .unwrap();
    assert_eq!(five.set, SampleSet::Drum);
    assert!(
        matches!(five.home, Home::Guessed { count: 2 }),
        "{:?}",
        five.home
    );
}

#[test]
fn a_plain_skin_hitnormal_gets_no_row_but_another_set_does() {
    let objects = ["256,192,1000,1,0,0:0:0:0:", "256,192,1500,1,0,3:0:0:0:"].join("\n");
    let s = read(&doc(&objects), &[]);
    let p = plan(&s, &Composition::default(), &Choices::default());
    assert_eq!(p.rows.len(), 1);
    assert_eq!(p.rows[0].name, "drum-hitnormal (skin)");
    assert_eq!(p.rows[0].events, vec![1500]);
    assert_eq!(p.rows[0].sample, None);
}

#[test]
fn a_priority_cycle_is_broken_and_listed() {
    // A (drum) moves B (soft) at 1000 and 1500; B moves A once at 2000.
    let objects = [
        "256,192,500,1,2,0:3:2:0:", // A alone on drum whistle
        "256,192,600,1,8,0:0:1:0:", // B alone on soft clap
        "256,192,700,1,8,0:0:1:0:",
        "256,192,1000,1,10,0:3:2:0:", // A + B on drum
        "256,192,1500,1,10,0:3:2:0:",
        "256,192,2000,1,10,0:2:4:0:", // B + A on soft
        "256,192,2100,1,2,0:3:2:0:",
    ]
    .join("\n");
    let s = read(
        &doc(&objects),
        &[
            "drum-hitwhistle2.wav",
            "drum-hitclap2.wav",
            "soft-hitclap.wav",
            "soft-hitwhistle4.wav",
            "soft-hitclap4.wav",
        ],
    );
    let c = comp(
        &[
            ("drum-hitwhistle2.wav", &[(0, 1.0)]),
            ("drum-hitclap2.wav", &[(1, 1.0)]),
            ("soft-hitclap.wav", &[(1, 1.0)]),
            ("soft-hitwhistle4.wav", &[(0, 1.0)]),
            ("soft-hitclap4.wav", &[(1, 1.0)]),
        ],
        &[],
    );
    let p = plan(&s, &c, &Choices::default());
    let a = p
        .rows
        .iter()
        .find(|r| r.key.part.sound == PartSound::Audio(0))
        .unwrap();
    let b = p
        .rows
        .iter()
        .find(|r| r.key.part.sound == PartSound::Audio(1))
        .unwrap();
    assert_eq!((a.set, b.set), (SampleSet::Drum, SampleSet::Soft));
    assert_eq!(
        p.rows[0].key.part.sound,
        PartSound::Audio(0),
        "the stronger constraint wins"
    );
    assert_eq!(p.broken.len(), 1);
    assert_eq!(p.broken[0].times, vec![2000]);
    let check = p.check.unwrap();
    assert_eq!(check.different.len(), 1);
    assert_eq!(check.different[0].0, 2000);
    assert!(matches!(
        check.different[0].1,
        DiffReason::WrongSet {
            expected: SampleSet::Soft,
            got: SampleSet::Drum,
            ..
        }
    ));
}

#[test]
fn a_part_gets_its_most_common_gain_and_outliers_are_counted() {
    let objects = [
        "256,192,1000,1,2,0:0:2:0:",
        "256,192,1500,1,2,0:0:2:0:",
        "256,192,2000,1,2,0:0:3:0:",
    ]
    .join("\n");
    let s = read(
        &doc(&objects),
        &["soft-hitwhistle2.wav", "soft-hitwhistle3.wav"],
    );
    let c = comp(
        &[
            ("soft-hitwhistle2.wav", &[(0, 0.5)]),
            ("soft-hitwhistle3.wav", &[(0, 1.0)]),
        ],
        &[],
    );
    let p = plan(&s, &c, &Choices::default());
    assert_eq!(p.rows.len(), 1, "one channel, not one per volume (D-138)");
    // The 50 % copy is the most used, so it's the sample, and the louder copy is
    // the outlier.
    assert_eq!(p.rows[0].sample.as_deref(), Some("soft-hitwhistle2.wav"));
    assert_eq!(p.rows[0].volume, 1.0);
    assert_eq!(
        p.rows[0].off_volume, 1,
        "louder 200 % copy is counted as off-volume"
    );
}

#[test]
fn choices_change_homes_merge_skip_and_reorder() {
    let (s, c) = snare_and_tom();
    let snare = PartKey {
        sound: PartSound::Audio(SNARE),
        hitsound: Hitsound::Clap,
    };
    let tom = PartKey {
        sound: PartSound::Audio(TOM),
        hitsound: Hitsound::Clap,
    };
    let mut choices = Choices::default();
    choices.homes.insert(snare, SampleSet::Drum);
    let p = plan(&s, &c, &choices);
    assert_eq!(row(&p, "soft-hitclap").set, SampleSet::Drum);
    assert_eq!(row(&p, "soft-hitclap").home, Home::Chosen);

    let mut choices = Choices::default();
    choices.merged.insert(snare, tom);
    let p = plan(&s, &c, &choices);
    assert!(p.rows.iter().all(|r| r.key.part != snare));
    assert_eq!(
        row(&p, "drum-hitclap2").events,
        vec![1000, 1500, 2000, 2500, 4500]
    );

    let snare_row = RowKey {
        part: snare,
        layer_volume: None,
    };
    let mut choices = Choices::default();
    choices.skipped.insert(snare_row);
    choices.order = Some(vec![snare_row]);
    let p = plan(&s, &c, &choices);
    assert!(p.rows[0].skipped && p.rows[0].key == snare_row);
    assert!(
        p.check.unwrap().different.is_empty(),
        "a skipped part isn't expected"
    );
}

#[test]
fn mania_keeps_a_row_per_volume_in_column_order() {
    let text = "osu file format v14\n\n[General]\nSampleSet: Soft\nMode: 3\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n\n[HitObjects]\n448,192,1000,1,8,2:2:0:100:snare\n64,192,1000,1,0,1:1:0:100:kick\n64,192,2000,1,0,1:1:0:60:kick\n";
    let s = read(text, &["kick.wav", "snare.wav"]);
    let c = comp(
        &[("kick.wav", &[(0, 1.0)]), ("snare.wav", &[(1, 1.0)])],
        &[],
    );
    let p = plan(&s, &c, &Choices::default());
    let names: Vec<(&str, f32)> = p.rows.iter().map(|r| (r.name.as_str(), r.volume)).collect();
    assert_eq!(
        names,
        vec![("kick 100%", 1.0), ("kick 60%", 0.6), ("snare", 1.0)]
    );
    assert_eq!(p.rows[2].set, SampleSet::Soft);
    assert!(p.check.is_none());
}

#[test]
fn disjunctive_constraints_avoid_spurious_priority_cycles() {
    // D1 (Drum whistle) + D2 (Drum finish) + S (Soft clap) play together on Drum
    // twice; S + D2 play together on Soft once. Order D1 > S > D2 satisfies BOTH
    // edges with zero broken constraints.
    let objects = [
        "256,192,100,1,2,0:3:2:0:",   // D1 alone on Drum whistle
        "256,192,200,1,4,0:3:2:0:",   // D2 alone on Drum finish
        "256,192,300,1,8,0:2:1:0:",   // S alone on Soft clap
        "256,192,1000,1,14,0:3:2:0:", // D1 + D2 + S on Drum
        "256,192,1500,1,14,0:3:2:0:", // D1 + D2 + S on Drum
        "256,192,2000,1,12,0:2:3:0:", // S + D2 on Soft
    ]
    .join("\n");
    let s = read(
        &doc(&objects),
        &[
            "drum-hitwhistle2.wav",
            "drum-hitfinish2.wav",
            "drum-hitclap2.wav",
            "soft-hitclap.wav",
            "soft-hitfinish3.wav",
            "soft-hitclap3.wav",
        ],
    );
    let c = comp(
        &[
            ("drum-hitwhistle2.wav", &[(0, 1.0)]),
            ("drum-hitfinish2.wav", &[(1, 1.0)]),
            ("drum-hitclap2.wav", &[(2, 1.0)]),
            ("soft-hitclap.wav", &[(2, 1.0)]),
            ("soft-hitfinish3.wav", &[(1, 1.0)]),
            ("soft-hitclap3.wav", &[(2, 1.0)]),
        ],
        &[],
    );
    let p = plan(&s, &c, &Choices::default());
    assert!(p.broken.is_empty(), "valid order exists: {:?}", p.broken);
    let pos = |audio: usize| {
        p.rows
            .iter()
            .position(|r| r.key.part.sound == PartSound::Audio(audio))
            .unwrap()
    };
    assert!(pos(0) < pos(2) && pos(2) < pos(1), "{:?}", p.rows);
    assert!(p.check.unwrap().different.is_empty());
}

#[test]
fn same_home_additions_do_not_cancel_each_other_out() {
    // Soft clap plays 4x with Soft whistle on Soft, and 1x with Drum finish on Drum.
    // Whistle is anchored on Soft, finish is anchored on Drum. Clap's home stays Soft.
    let objects = [
        "256,192,100,1,2,0:2:1:0:",   // whistle alone Soft
        "256,192,200,1,4,0:3:2:0:",   // finish alone Drum
        "256,192,1000,1,10,0:2:1:0:", // whistle + clap on Soft
        "256,192,1500,1,10,0:2:1:0:",
        "256,192,2000,1,10,0:2:1:0:",
        "256,192,2500,1,10,0:2:1:0:",
        "256,192,3000,1,12,0:3:2:0:", // finish + clap on Drum
    ]
    .join("\n");
    let s = read(
        &doc(&objects),
        &[
            "soft-hitwhistle.wav",
            "soft-hitclap.wav",
            "drum-hitfinish2.wav",
            "drum-hitclap2.wav",
        ],
    );
    let c = comp(
        &[
            ("soft-hitwhistle.wav", &[(0, 1.0)]),
            ("soft-hitclap.wav", &[(1, 1.0)]),
            ("drum-hitfinish2.wav", &[(2, 1.0)]),
            ("drum-hitclap2.wav", &[(1, 1.0)]),
        ],
        &[],
    );
    let p = plan(&s, &c, &Choices::default());
    let clap = p
        .rows
        .iter()
        .find(|r| r.key.part.sound == PartSound::Audio(1))
        .unwrap();
    assert_eq!(clap.set, SampleSet::Soft);
}

#[test]
fn check_reports_silent_hitnormals_and_uses_per_edge_gains() {
    // Edge 1000: 44-byte blank soft-hitnormal2 + soft-hitclap2.
    // Edge 2000: 100 % finish + 50 % clap on the same edge (exact match, not Close).
    let objects = [
        "256,192,1000,1,8,0:0:2:0:",
        "256,192,2000,1,12,0:0:3:0:",
        "256,192,2500,1,8,0:0:3:0:",
    ]
    .join("\n");
    let f = Folder::new([
        ("soft-hitnormal2.wav".into(), 44),
        ("soft-hitclap2.wav".into(), 5000),
        ("soft-hitfinish3.wav".into(), 5000),
        ("soft-hitclap3.wav".into(), 5000),
    ]);
    let s = source::read(&OsuDocument::parse(&doc(&objects)), &f).unwrap();
    let c = comp(
        &[
            ("soft-hitclap2.wav", &[(0, 0.5)]),
            ("soft-hitclap3.wav", &[(0, 0.5)]),
            ("soft-hitfinish3.wav", &[(1, 1.0)]),
        ],
        &[],
    );
    let p = plan(&s, &c, &Choices::default());
    let check = p.check.unwrap();
    assert_eq!(check.silent_normals, 1);
    assert_eq!(check.different, vec![(1000, DiffReason::UnmutedHitnormal)]);
    // Edge 2000 has finish at 1.0 and clap at 0.5; the chosen clap sample is already
    // baked at 0.5, so default channel volume 1.0 reproduces the exact 0.5 : 1.0 ratio.
    assert!(
        !check.close.contains(&2000),
        "default volume on 0.5 reference matches per-edge gain: {check:?}"
    );
    let clap_row = p
        .rows
        .iter()
        .find(|r| r.key.part.sound == PartSound::Audio(0))
        .unwrap()
        .key;
    let mut choices = Choices::default();
    choices.volumes.insert(clap_row, 0.5);
    let p2 = plan(&s, &c, &choices);
    let check2 = p2.check.unwrap();
    assert!(
        check2.close.contains(&2000),
        "setting 50 % channel volume on a 0.5 reference plays at 25 % (-6 dB): {check2:?}"
    );
}

#[test]
fn check_with_context_catches_existing_channel_order_inversion_and_reorders() {
    let (s, c) = snare_and_tom();
    let mut project = Project::new("open", PathBuf::new());
    let mut existing_snare = Channel::new(0, "My Snare", SampleSet::Soft, Hitsound::Clap);
    existing_snare.sample = SampleSource::File {
        path: PathBuf::from("samples/snare.wav"),
    };
    let snare_id = project.add_channel(existing_snare);
    let snare_part = PartKey {
        sound: PartSound::Audio(SNARE),
        hitsound: Hitsound::Clap,
    };
    let snare_row = RowKey {
        part: snare_part,
        layer_volume: None,
    };
    let mut ctx = CheckContext {
        project: &project,
        existing: BTreeMap::from([(snare_row, snare_id)]),
        reorder_existing: false,
        channel_parts: BTreeMap::from([(snare_id, snare_part)]),
    };
    // Without reordering, existing snare stays above the new Drum tom -> 2500 & 4500 break?
    // At 2500, snare (Soft) beats tom (Drum), so drum-hitclap3 rebuilds as soft-hitclap!
    let p = plan_with_context(&s, &c, &Choices::default(), Some(&ctx));
    let check = p.check.unwrap();
    assert!(
        check.different.iter().any(|(t, _)| *t == 2500),
        "check catches snare above tom: {check:?}"
    );
    // With reorder_existing = true, tom moves above snare and 2500 rebuilds cleanly!
    ctx.reorder_existing = true;
    let p2 = plan_with_context(&s, &c, &Choices::default(), Some(&ctx));
    assert!(p2.check.unwrap().different.is_empty());
}

#[test]
fn six_or_more_pitched_parts_fold_into_piano_roll_instrument_and_rebuild_exactly() {
    // 6 pitched soft-hitwhistle notes (C4..A4) + 1 unpitched drum-hitclap snare + 1 chord mix.
    let files = [
        "soft-hitwhistle2.wav",
        "soft-hitwhistle3.wav",
        "soft-hitwhistle4.wav",
        "soft-hitwhistle5.wav",
        "soft-hitwhistle6.wav",
        "soft-hitwhistle7.wav",
        "soft-hitwhistle8.wav", // chord of C4 + E4
        "drum-hitclap2.wav",
    ];
    let f = folder(&files);
    let objects = [
        "256,192,1000,1,2,0:0:2:0:", // C4
        "256,192,1500,1,2,0:0:3:0:", // D4
        "256,192,2000,1,2,0:0:4:0:", // E4
        "256,192,2500,1,2,0:0:5:0:", // F4
        "256,192,3000,1,2,0:0:6:0:", // G4
        "256,192,3500,1,2,0:0:7:0:", // A4
        "256,192,4000,1,2,0:0:8:0:", // chord C4 + E4
        "256,192,4500,1,8,0:3:2:0:", // drum clap
    ]
    .join("\n");
    let s = source::read(&OsuDocument::parse(&doc(&objects)), &f).unwrap();
    let midi_keys = [60u8, 62, 64, 65, 67, 69];
    let mut comp_files = BTreeMap::new();
    let mut pitches = BTreeMap::new();
    for (i, &k) in midi_keys.iter().enumerate() {
        comp_files.insert(format!("soft-hitwhistle{}.wav", i + 2), vec![(i, 1.0)]);
        pitches.insert(
            i,
            DetectedPitch {
                key: k,
                confidence: 0.95,
                duration_ms: 400,
            },
        );
    }
    comp_files.insert("soft-hitwhistle8.wav".into(), vec![(0, 1.0), (2, 0.8)]);
    comp_files.insert("drum-hitclap2.wav".into(), vec![(6, 1.0)]);
    let c = Composition {
        files: comp_files,
        unresolved: BTreeSet::new(),
        pitches,
    };

    let p = plan(&s, &c, &Choices::default());
    assert_eq!(p.detected_keysounds, 6);
    assert_eq!(p.instruments.len(), 1);
    assert_eq!(
        p.rows.len(),
        1,
        "only the unpitched drum clap stays a sample row"
    );
    let inst = &p.instruments[0];
    assert_eq!(inst.set, SampleSet::Soft);
    assert_eq!(inst.hitsound, Hitsound::Whistle);
    assert_eq!(inst.keys.len(), 6);
    // 6 solo notes + 2 chord notes at 4000 ms = 8 notes.
    assert_eq!(inst.notes.len(), 8);
    assert_eq!(
        inst.notes.iter().filter(|n| n.time == 4000).count(),
        2,
        "chord at 4000 ms unfolds into two simultaneous piano-roll notes"
    );
    let chk = p.check.as_ref().unwrap();
    assert!(chk.different.is_empty(), "check should match: {chk:?}");
    assert_eq!(chk.matched, 8);

    // Turning off `group_keysounds` unfolds them back into 6 sample rows while keeping
    // `detected_keysounds == 6` so the toggle stays visible.
    let flat = Choices {
        group_keysounds: false,
        ..Choices::default()
    };
    let p_flat = plan(&s, &c, &flat);
    assert_eq!(p_flat.detected_keysounds, 6);
    assert!(p_flat.instruments.is_empty());
    assert_eq!(p_flat.rows.len(), 7);
}

#[test]
fn keysound_folding_keeps_sample_sets_apart_and_honors_priority() {
    // 6 Soft-Whistle keys + 6 Drum-Whistle keys + 1 Drum-Clap that plays over a Soft key
    // at 7000 ms (forcing Drum-Clap to rank above the Soft instrument).
    let files = [
        "soft-hitwhistle2.wav",
        "soft-hitwhistle3.wav",
        "soft-hitwhistle4.wav",
        "soft-hitwhistle5.wav",
        "soft-hitwhistle6.wav",
        "soft-hitwhistle7.wav",
        "drum-hitwhistle2.wav",
        "drum-hitwhistle3.wav",
        "drum-hitwhistle4.wav",
        "drum-hitwhistle5.wav",
        "drum-hitwhistle6.wav",
        "drum-hitwhistle7.wav",
        "drum-hitwhistle8.wav", // Soft C4 moved to Drum when played with Drum-Clap
        "drum-hitclap2.wav",
        "drum-hitclap8.wav",
    ];
    let f = folder(&files);
    let objects = [
        "256,192,1000,1,2,0:2:2:0:",
        "256,192,1500,1,2,0:2:3:0:",
        "256,192,2000,1,2,0:2:4:0:",
        "256,192,2500,1,2,0:2:5:0:",
        "256,192,3000,1,2,0:2:6:0:",
        "256,192,3500,1,2,0:2:7:0:",
        "256,192,4000,1,2,0:3:2:0:",
        "256,192,4500,1,2,0:3:3:0:",
        "256,192,5000,1,2,0:3:4:0:",
        "256,192,5500,1,2,0:3:5:0:",
        "256,192,6000,1,2,0:3:6:0:",
        "256,192,6500,1,2,0:3:7:0:",
        "256,192,7000,1,8,0:3:2:0:",  // solo Drum-Clap
        "256,192,7500,1,10,0:3:8:0:", // Drum-Clap + Soft C4 on Drum addition set
    ]
    .join("\n");
    let s = source::read(&OsuDocument::parse(&doc(&objects)), &f).unwrap();
    let midi_keys = [60u8, 62, 64, 65, 67, 69];
    let mut comp_files = BTreeMap::new();
    let mut pitches = BTreeMap::new();
    for (i, &k) in midi_keys.iter().enumerate() {
        comp_files.insert(format!("soft-hitwhistle{}.wav", i + 2), vec![(i, 1.0)]);
        pitches.insert(
            i,
            DetectedPitch {
                key: k,
                confidence: 0.95,
                duration_ms: 400,
            },
        );
        comp_files.insert(format!("drum-hitwhistle{}.wav", i + 2), vec![(6 + i, 1.0)]);
        pitches.insert(
            6 + i,
            DetectedPitch {
                key: k,
                confidence: 0.95,
                duration_ms: 400,
            },
        );
    }
    comp_files.insert("drum-hitwhistle8.wav".into(), vec![(0, 1.0)]);
    comp_files.insert("drum-hitclap2.wav".into(), vec![(12, 1.0)]);
    comp_files.insert("drum-hitclap8.wav".into(), vec![(12, 1.0)]);
    let c = Composition {
        files: comp_files,
        unresolved: BTreeSet::new(),
        pitches,
    };
    let p = plan(&s, &c, &Choices::default());
    assert_eq!(p.instruments.len(), 2);
    let sets: BTreeSet<SampleSet> = p.instruments.iter().map(|i| i.set).collect();
    assert_eq!(sets, BTreeSet::from([SampleSet::Soft, SampleSet::Drum]));
    assert!(p.broken.is_empty(), "priority should hold: {:?}", p.broken);
    let chk = p.check.as_ref().unwrap();
    assert!(
        chk.different.is_empty(),
        "both sets and Drum-Clap over Soft keysound must rebuild cleanly: {chk:?}"
    );
}
