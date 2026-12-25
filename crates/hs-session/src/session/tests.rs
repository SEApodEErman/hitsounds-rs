use super::open::resolved;
use super::*;
use crate::separation::{self, SeparatedStem};
use hs_audio::decode_file;
use hs_core::{SampleSource, StemOrigin, packing::Source};

fn diff(version: &str) -> String {
    format!(
        "osu file format v14\n\n[General]\nMode: 0\n\n[Metadata]\nVersion:{version}\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n"
    )
}

pub(super) fn mapset(root: &Path, name: &str, diffs: &[&str]) -> PathBuf {
    let dir = root.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    for version in diffs {
        std::fs::write(
            dir.join(format!("A - B (me) [{version}].osu")),
            diff(version),
        )
        .unwrap();
    }
    dir.canonicalize().unwrap()
}

/// D-159: the timeline's bookmarks and Kiai belong to the shown difficulty, the
/// reference on Base, and nothing when the open layer's file has gone.
#[test]
fn ruler_cues_follow_the_shown_difficulty() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("1 A - B");
    std::fs::create_dir_all(&dir).unwrap();
    for (version, bookmarks, kiai) in [("Hard", "1000", 1), ("Insane", "2000,3000", 0)] {
        let text = diff(version).replace(
            "[Metadata]",
            &format!(
                "[Editor]
Bookmarks: {bookmarks}

[Metadata]"
            ),
        );
        let text = text.replace(
            "0,500,4,2,0,100,1,0
",
            &format!(
                "0,500,4,2,0,100,1,{kiai}
"
            ),
        );
        std::fs::write(dir.join(format!("A - B (me) [{version}].osu")), text).unwrap();
    }
    let dir = dir.canonicalize().unwrap();
    let mut session =
        Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
    // Base shows the reference, the first difficulty by file name.
    assert_eq!(*session.bookmarks(), vec![1000]);
    assert_eq!(*session.kiai_ranges(), vec![(0, Ms::MAX)]);
    session
        .select_diff(Some("A - B (me) [Insane].osu".into()))
        .unwrap();
    assert_eq!(*session.bookmarks(), vec![2000, 3000]);
    assert!(session.kiai_ranges().is_empty());
    let cues = session.guide_cues();
    assert_eq!(cues.len(), 2);
    assert_eq!(*cues["A - B (me) [Hard].osu"].0, vec![1000]);
    // An open layer whose file is gone has no cues, not another difficulty's.
    session.active = Some("A - B (me) [Gone].osu".into());
    assert!(session.bookmarks().is_empty());
    assert!(session.kiai_ranges().is_empty());
}

/// D-180: a sample loads into the project without its silence, a second load of
/// the same file reuses that copy, the library file is untouched, and a stem keeps
/// every frame.
#[test]
fn loaded_samples_lose_their_silence_but_stems_do_not() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path(), "1 A - B", &["Hard"]);
    let mut session =
        Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
    let mut samples = vec![0.0f32; 4410];
    samples.extend((0..4410).map(|i| 0.5 * (1.0 - i as f32 / 4410.0)));
    samples.extend(vec![0.0; 8820]);
    let audio = hs_audio::AudioBuffer {
        sample_rate: 44_100,
        channels: 1,
        samples,
    };
    let library = root.path().join("kick.wav");
    let original = hs_export::wav::encode_pcm16(&audio);
    std::fs::write(&library, &original).unwrap();
    let copy = session.import_audio(&library, false).unwrap();
    assert_eq!(copy, Path::new("samples").join("kick.wav"));
    let loaded = decode_file(&session.root().join(&copy)).unwrap();
    assert!(
        (loaded.duration_ms() - 100.0).abs() < 1.0,
        "100 ms of sound is left of 400 ms: {}",
        loaded.duration_ms()
    );
    assert!(loaded.samples[0] > 0.4, "it starts on the sound");
    let copied = std::fs::read(session.root().join(&copy)).unwrap();
    assert_eq!(
        hs_export::wav::wav_encoding(&copied),
        Some((1, 16)),
        "a 16-bit sample stays 16-bit (OQ-12)"
    );
    // D-145: a slider body loops, so its copy keeps every frame.
    let slide = session.import_slider_sample(&library).unwrap();
    assert_eq!(
        std::fs::read(session.root().join(slide)).unwrap(),
        original,
        "a slider body is copied as it is"
    );
    assert_eq!(
        session.import_audio(&library, false).unwrap(),
        copy,
        "reused"
    );
    assert_eq!(
        std::fs::read(&library).unwrap(),
        original,
        "the library is untouched"
    );
    let stem = session.import_audio(&library, true).unwrap();
    let stem = decode_file(&session.root().join(stem)).unwrap();
    assert_eq!(stem.frames(), audio.frames());
}

#[test]
fn changing_the_mapset_keeps_hits_and_customised_profiles_and_undoes() {
    let root = tempfile::tempdir().unwrap();
    let copy = mapset(root.path(), "1 A - B - hs", &["Hard", "Old"]);
    let real = mapset(root.path(), "1 A - B", &["Hard", "Insane"]);
    let mut session =
        Session::create(Arc::new(|_| {}), &copy, &root.path().join("p"), None).unwrap();
    let old = "A - B (me) [Old].osu".to_owned();
    session
        .edit(&Edit::Batch {
            edits: vec![
                Edit::AddChannel {
                    props: hs_core::ChannelProps::from(&hs_core::Channel::new(
                        0,
                        "Kick",
                        osu_format::SampleSet::Soft,
                        osu_format::Hitsound::Normal,
                    )),
                    index: None,
                    events: vec![1000],
                    notes: vec![],
                },
                Edit::AddEvents {
                    diff: Some("A - B (me) [Hard].osu".into()),
                    events: vec![(1, 2000)],
                },
            ],
        })
        .unwrap();
    session.select_diff(Some(old.clone())).unwrap();

    session.set_mapset(&real).unwrap();
    assert_eq!(session.project.mapset_dir, real);
    let files: Vec<_> = session
        .project
        .diffs
        .iter()
        .map(|d| d.file.as_str())
        .collect();
    // Hard keeps its override, Old had nothing worth keeping, Insane is new.
    assert_eq!(files, ["A - B (me) [Hard].osu", "A - B (me) [Insane].osu"]);
    assert_eq!(
        session
            .project
            .diff("A - B (me) [Hard].osu")
            .unwrap()
            .overrides
            .len(),
        1
    );
    assert_eq!(session.project.channels[0].events, vec![1000]);
    assert_eq!(
        session.workspace().active_diff,
        None,
        "the open layer left with its file"
    );

    session.step_history(false);
    assert_eq!(session.project.mapset_dir, copy);
    assert!(session.project.diff(&old).is_some());
    assert_eq!(session.workspace().available_diffs.len(), 2);
}

#[test]
fn a_dropped_kit_makes_an_instrument_channel_and_a_swap_keeps_its_notes() {
    use hs_core::instrument::MiddleC;
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path(), "1 A - B", &["Hard"]);
    let mut session =
        Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
    let wav = hs_export::wav::encode_pcm16(&hs_audio::AudioBuffer {
        sample_rate: 44_100,
        channels: 1,
        samples: vec![0.2; 441],
    });
    for (kit, octave) in [("Piano", 5), ("Rhodes", 5)] {
        let kit_dir = root.path().join("lib").join(kit);
        std::fs::create_dir_all(&kit_dir).unwrap();
        for name in [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ] {
            std::fs::write(kit_dir.join(format!("{name}{octave}.wav")), &wav).unwrap();
        }
    }
    let piano = root.path().join("lib/Piano");
    let (id, scan) = session
        .use_kit(None, &piano, Some(MiddleC::C5), "#4dd6c8")
        .unwrap();
    assert!(!scan.needs_middle_c);
    let channel = session.project.channel(id).unwrap();
    assert!(channel.is_instrument());
    assert_eq!(
        (channel.sample_set, channel.hitsound),
        (osu_format::SampleSet::Soft, osu_format::Hitsound::Whistle)
    );
    assert_eq!(channel.name, "Piano");
    session
        .edit(&Edit::AddNotes {
            channel: id,
            notes: vec![hs_core::Note {
                time: 1000,
                key: 60,
                length: 100,
                volume: 1.0,
            }],
        })
        .unwrap();
    assert!(session.root().join("samples/kits/Piano/C5.wav").is_file());

    // Under C4, C5.wav is MIDI 72, so the note on 60 has no key.
    session.set_kit_middle_c(id, MiddleC::C4).unwrap();
    assert_eq!(session.instruments.missing_keys[&id], vec![(1000, 60)]);
    session.set_kit_middle_c(id, MiddleC::C5).unwrap();
    assert!(session.instruments.missing_keys.is_empty());

    // Dropping another kit on the channel swaps its sound and keeps the note.
    session
        .use_kit(
            Some(id),
            &root.path().join("lib/Rhodes"),
            Some(MiddleC::C5),
            "#fff",
        )
        .unwrap();
    let channel = session.project.channel(id).unwrap();
    assert_eq!(channel.notes.len(), 1);
    assert!(
        matches!(&channel.instrument, Some(hs_core::InstrumentSource::Kit(k)) if k.name == "Rhodes")
    );
    assert!(session.root().join("samples/kits/Rhodes/C5.wav").is_file());
    // A sample channel refuses a kit.
    let kick = session.project.next_channel_id;
    session
        .edit(&Edit::AddChannel {
            props: hs_core::ChannelProps::from(&hs_core::Channel::new(
                0,
                "Kick",
                osu_format::SampleSet::Normal,
                osu_format::Hitsound::Normal,
            )),
            index: None,
            events: vec![],
            notes: vec![],
        })
        .unwrap();
    assert!(session.use_kit(Some(kick), &piano, None, "#fff").is_err());
}

#[test]
fn a_soundfont_channel_renders_its_notes_and_exports_a_chord_as_one_mix() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path(), "1 A - B", &["Hard"]);
    let mut session =
        Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
    let sf2 = root.path().join("sine.sf2");
    std::fs::write(&sf2, hs_audio::soundfont::test_sine_sf2()).unwrap();
    let (preset, _) = crate::keysounds::soundfont_source(&sf2, 0, 0).unwrap();
    let channel = hs_core::Channel::instrument(
        0,
        "Sine",
        Some(hs_core::InstrumentSource::SoundFont(preset.clone())),
    );
    let note = |key, volume| hs_core::Note {
        time: 1000,
        key,
        length: 300,
        volume,
    };
    session
        .edit(&Edit::AddChannel {
            props: hs_core::ChannelProps::from(&channel),
            index: None,
            events: vec![],
            notes: vec![note(69, 1.0), note(76, 0.5)],
        })
        .unwrap();
    assert_eq!(session.instruments, InstrumentStatus::default());
    let rendered = session
        .root()
        .join("samples/rendered")
        .join(&preset.sha256[..16]);
    assert!(rendered.join("b0-p0-k69-v127-500ms.wav").is_file());
    assert!(rendered.join("b0-p0-k76-v127-500ms.wav").is_file());

    // The chord on Hard's circle is one soft-hitwhistle mix at the louder note's volume.
    let plan = session.plan_export();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    let whistles: Vec<_> = plan
        .samples
        .iter()
        .filter(|s| s.name.starts_with("soft-hitwhistle"))
        .collect();
    assert_eq!(
        whistles.len(),
        1,
        "{:?}",
        plan.samples.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    assert!(
        whistles[0].content.contains("50%"),
        "{}",
        whistles[0].content
    );
    // Undo removes the channel; the cached renders stay for a redo.
    session.step_history(false);
    assert!(session.project.channels.is_empty());
    assert!(rendered.join("b0-p0-k69-v127-500ms.wav").is_file());
}

#[test]
fn a_separated_stem_is_one_undo_step_and_goes_out_of_date_with_the_song() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("1 A - B");
    std::fs::create_dir_all(&dir).unwrap();
    let osu = diff("Hard").replace("Mode: 0", "AudioFilename: audio.wav\nMode: 0");
    std::fs::write(dir.join("A - B (me) [Hard].osu"), osu).unwrap();
    let song =
        |frames| hs_export::wav::encode_pcm16(&hs_audio::AudioBuffer::silent(44_100, 2, frames));
    std::fs::write(dir.join("audio.wav"), song(44_100)).unwrap();
    let dir = dir.canonicalize().unwrap();
    let mut session =
        Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
    let project = session.root().to_path_buf();
    let model = root.path().join("drums.onnx");
    std::fs::write(&model, b"model").unwrap();
    let runtime = root.path().join("onnxruntime.dll");
    std::fs::write(&runtime, b"dll").unwrap();

    let request = session.separation_request(&model, &runtime).unwrap();
    assert_eq!(request.song, dir.join("audio.wav"));
    assert!(request.known.is_empty());
    // Stand in for the thread's result: a real OGG at the song's length.
    std::fs::create_dir(project.join("stems")).unwrap();
    let ogg = hs_export::encode::encode_vorbis(&hs_audio::AudioBuffer::silent(44_100, 2, 44_100));
    std::fs::write(project.join("stems/drums.ogg"), ogg.unwrap()).unwrap();
    let origin = StemOrigin::Separated {
        model_sha256: separation::sha256_file(&model).unwrap(),
        song_sha256: separation::sha256_file(&request.song).unwrap(),
    };
    let stem = SeparatedStem {
        root: project.clone(),
        song: request.song.clone(),
        path: "stems/drums.ogg".into(),
        origin: origin.clone(),
        reused: false,
        scaled_db: None,
    };
    session.apply_separation(&stem).unwrap();
    assert_eq!(session.project.audio.stem_origin.as_ref(), Some(&origin));
    let view = session.workspace();
    assert!(view.stem_ready && !view.stem_outdated && view.can_undo);

    // The song is replaced in the mapset: the stem no longer matches it.
    std::fs::write(dir.join("audio.wav"), song(44_200)).unwrap();
    session.refresh().unwrap();
    let view = session.workspace();
    assert!(view.stem_outdated);
    assert!(
        view.warnings
            .iter()
            .any(|w| w.contains("Separate it again"))
    );

    // One undo step removes it; the history still offers it for reuse.
    session.step_history(false);
    assert_eq!(session.project.audio.stem, None);
    assert_eq!(session.project.audio.stem_origin, None);
    assert!(!session.workspace().stem_outdated);
    let again = session.separation_request(&model, &runtime).unwrap();
    assert_eq!(again.known, vec![("stems/drums.ogg".into(), origin)]);

    // A stem for another project is refused.
    let elsewhere = SeparatedStem {
        root: root.path().to_path_buf(),
        ..stem
    };
    assert!(session.apply_separation(&elsewhere).is_err());
}

#[test]
fn a_separated_stem_shorter_than_its_song_is_out_of_date() {
    // D-111: an older build's Vorbis decode dropped frames, so a stem separated from
    // the same song file can be shorter than the song decodes to now.
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("1 A - B");
    std::fs::create_dir_all(&dir).unwrap();
    let osu = diff("Hard").replace("Mode: 0", "AudioFilename: audio.wav\nMode: 0");
    std::fs::write(dir.join("A - B (me) [Hard].osu"), osu).unwrap();
    let silence = |frames| hs_audio::AudioBuffer::silent(44_100, 2, frames);
    std::fs::write(
        dir.join("audio.wav"),
        hs_export::wav::encode_pcm16(&silence(44_100)),
    )
    .unwrap();
    let dir = dir.canonicalize().unwrap();
    let mut session =
        Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
    let project = session.root().to_path_buf();
    std::fs::create_dir(project.join("stems")).unwrap();
    let separated = |file: &str, frames| {
        let ogg = hs_export::encode::encode_vorbis(&silence(frames)).unwrap();
        std::fs::write(project.join("stems").join(file), ogg).unwrap();
        SeparatedStem {
            root: project.clone(),
            song: dir.join("audio.wav"),
            path: Path::new("stems").join(file),
            origin: StemOrigin::Separated {
                model_sha256: "0".repeat(64),
                song_sha256: separation::sha256_file(&dir.join("audio.wav")).unwrap(),
            },
            reused: false,
            scaled_db: None,
        }
    };

    session
        .apply_separation(&separated("short.ogg", 44_100 - 412))
        .unwrap();
    let view = session.workspace();
    assert!(view.stem_ready && view.stem_outdated);
    assert!(
        view.warnings
            .iter()
            .any(|w| w.contains("not the song's length")),
        "{:?}",
        view.warnings
    );

    session
        .apply_separation(&separated("drums.ogg", 44_100))
        .unwrap();
    let view = session.workspace();
    assert!(view.stem_ready && !view.stem_outdated);
    assert!(
        !view.warnings.iter().any(|w| w.contains("stem")),
        "{:?}",
        view.warnings
    );
}

#[test]
fn importing_a_stem_clears_a_separated_origin() {
    let mut project = Project::new("t", "m");
    project.audio.stem_origin = Some(StemOrigin::Separated {
        model_sha256: "a".into(),
        song_sha256: "b".into(),
    });
    project.audio.stem = Some("stems/drums.ogg".into());
    project
        .apply(&Edit::SetStem {
            path: Some("stems/site.ogg".into()),
            origin: None,
        })
        .unwrap();
    assert_eq!(project.audio.stem_origin, None);
}

#[test]
fn a_moved_mapset_is_reported_and_opens_at_its_new_folder_as_a_change() {
    let root = tempfile::tempdir().unwrap();
    let old = mapset(root.path(), "1 A - B", &["Hard"]);
    let mut session =
        Session::create(Arc::new(|_| {}), &old, &root.path().join("p"), None).unwrap();
    session.save().unwrap();
    let file = session.file().to_path_buf();
    drop(session);
    assert_eq!(moved_mapset(&file, &NetworkTrust::default()), None);

    let songs = root.path().join("Songs");
    std::fs::create_dir(&songs).unwrap();
    std::fs::rename(&old, songs.join("1 A - B")).unwrap();
    let moved = moved_mapset(&file, &NetworkTrust::default()).unwrap();
    assert_eq!(moved.diff_files, ["A - B (me) [Hard].osu"]);
    assert!(Session::open(Arc::new(|_| {}), &file, None, &NetworkTrust::default()).is_err());

    let new = songs.join("1 A - B").canonicalize().unwrap();
    let mut session = Session::open_relocated(
        Arc::new(|_| {}),
        &file,
        None,
        &new,
        &NetworkTrust::default(),
    )
    .unwrap();
    assert_eq!(session.project.mapset_dir, new);
    assert!(
        session.workspace().dirty,
        "the new folder is an unsaved change"
    );
    session.save().unwrap();
    drop(session);
    assert_eq!(moved_mapset(&file, &NetworkTrust::default()), None);
    // A folder without standard or catch difficulties is refused as before.
    let empty = root.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    assert!(
        Session::open_relocated(
            Arc::new(|_| {}),
            &file,
            None,
            &empty,
            &NetworkTrust::default()
        )
        .is_err()
    );
}

#[test]
fn a_restored_project_is_an_unsaved_change_on_its_mapset() {
    // Unsaved work comes back after a crash, and still has to be saved (D-131).
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path(), "1 A - B", &["Hard"]);
    let mut session =
        Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
    assert!(!session.dirty());
    let mut recovered = session.project.clone();
    recovered.name = "Recovered".into();
    recovered.mapset_dir = root.path().join("elsewhere");
    let mut kick = hs_core::Channel::new(
        0,
        "Kick",
        osu_format::SampleSet::Drum,
        osu_format::Hitsound::Normal,
    );
    kick.add_event(1000);
    recovered.add_channel(kick);
    session.restore(recovered);
    assert!(session.dirty());
    assert_eq!(session.project.name, "Recovered");
    assert_eq!(
        session.project.mapset_dir,
        dir.canonicalize().unwrap(),
        "the opened mapset stays"
    );
    assert_eq!(session.project.channels.len(), 1);
    session.save().unwrap();
    assert!(!session.dirty());
}

#[test]
fn network_paths_a_project_names_are_not_opened_unless_trusted() {
    // D-127: `.invalid` never resolves, so a lookup would fail slowly instead of
    // being refused at once with the network message.
    let share = r"\\hitsounds-rs-test.invalid\share";
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path(), "1 A - B", &["Hard"]);
    let mut session =
        Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
    let kit = hs_core::instrument::Kit {
        library_path: PathBuf::from(format!(r"{share}\Piano")),
        name: "Piano".into(),
        middle_c: None,
        variants: vec![hs_core::instrument::KitVariant {
            name: String::new(),
            length_ms: 500,
            keys: [(60, "60.wav".to_owned())].into(),
        }],
        variant_rule: hs_core::instrument::VariantRule::ByLength,
        cut_at_note_end: false,
    };
    let mut piano =
        hs_core::Channel::instrument(0, "Piano", Some(hs_core::InstrumentSource::Kit(kit)));
    piano.add_notes([hs_core::Note {
        time: 1000,
        key: 60,
        length: 100,
        volume: 1.0,
    }]);
    session.project.add_channel(piano);
    session.sync_playback();
    let untrusted = |text: &str| text.contains("network location you haven't chosen");
    assert!(
        session.instruments.errors.iter().any(|e| untrusted(e)),
        "{:?}",
        session.instruments.errors
    );
    assert!(
        !root.path().join("p.hsproj/samples").exists(),
        "nothing was copied"
    );
    session.save().unwrap();
    let file = session.file().to_path_buf();
    drop(session);

    let mut json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    json["mapset_dir"] = format!(r"{share}\1 A - B").into();
    std::fs::write(&file, json.to_string()).unwrap();
    // The shell is told the mapset is missing, so it asks the user for it.
    assert!(moved_mapset(&file, &NetworkTrust::default()).is_some());
    let opened = Session::open(Arc::new(|_| {}), &file, None, &NetworkTrust::default());
    assert!(opened.is_err_and(|e| untrusted(&e)));
}

#[test]
fn a_project_saved_on_windows_opens_with_its_backslash_paths() {
    // D-165: `..\1 A - B` is two names on every OS, not one name with a backslash.
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path(), "1 A - B", &["Hard"]);
    let mut session =
        Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
    session.save().unwrap();
    let file = session.file().to_path_buf();
    drop(session);

    let mut json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    json["mapset_dir"] = r"..\1 A - B".into();
    std::fs::write(&file, json.to_string()).unwrap();
    assert_eq!(moved_mapset(&file, &NetworkTrust::default()), None);
    let opened = Session::open(Arc::new(|_| {}), &file, None, &NetworkTrust::default()).unwrap();
    assert_eq!(opened.project.mapset_dir, dir);
}

#[test]
fn a_missing_link_resolves_through_its_folder() {
    // The watcher compares resolved paths, so a link that isn't there yet still
    // gets one (macOS reports `/private/var/…` for `/var/…`).
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().canonicalize().unwrap();
    let there = root.path().join("song.mid");
    std::fs::write(&there, b"").unwrap();
    assert_eq!(resolved(&there), Some(folder.join("song.mid")));
    assert_eq!(
        resolved(&root.path().join("later.mid")),
        Some(folder.join("later.mid"))
    );
    assert_eq!(resolved(&root.path().join("gone").join("a.mid")), None);
}

#[cfg(unix)]
#[test]
fn a_linked_file_behind_a_symlinked_folder_resolves_to_the_real_one() {
    let root = tempfile::tempdir().unwrap();
    let real = root.path().join("real");
    std::fs::create_dir(&real).unwrap();
    std::fs::write(real.join("song.mid"), b"").unwrap();
    let link = root.path().join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert_eq!(
        resolved(&link.join("song.mid")),
        Some(real.canonicalize().unwrap().join("song.mid"))
    );
    // The key a watcher event for the real path produces is one of the wanted ones.
    let wanted = [
        hs_core::paths::host_key(&link.join("song.mid")),
        hs_core::paths::host_key(&resolved(&link.join("song.mid")).unwrap()),
    ];
    assert!(wanted.contains(&hs_core::paths::host_key(
        &real.canonicalize().unwrap().join("song.mid")
    )));
}

#[test]
fn a_mapset_without_targets_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let real = mapset(root.path(), "1 A - B", &["Hard"]);
    let empty = mapset(root.path(), "2 Empty", &[]);
    let mut session =
        Session::create(Arc::new(|_| {}), &real, &root.path().join("p"), None).unwrap();
    assert!(
        session
            .set_mapset(&empty)
            .unwrap_err()
            .contains("No readable standard or catch")
    );
    assert_eq!(session.project.mapset_dir, real);
}

#[test]
fn a_base_hitsound_difficulty_is_not_a_difficulty_to_hitsound() {
    let root = tempfile::tempdir().unwrap();
    // D-95: the export's own output, sorting before the real difficulty.
    let dir = mapset(
        root.path(),
        "1 A - B",
        &["Hitsounds (base layer)", "Insane"],
    );
    let session = Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
    let files: Vec<_> = session
        .project
        .diffs
        .iter()
        .map(|d| d.file.as_str())
        .collect();
    assert_eq!(files, ["A - B (me) [Insane].osu"]);
}

#[test]
fn mix_in_lists_its_custom_index_cost() {
    // D-188: a channel on Mix in is priced against Keep. The hat shares 1000 ms
    // with the kick and plays alone at 2000 ms.
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("1 A - B");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("A - B (me) [Hard].osu"),
        diff("Hard").replace(
            "256,192,1000,1,0,0:0:0:0:\n",
            "256,192,1000,1,0,0:0:0:0:\n256,192,2000,1,0,0:0:0:0:\n",
        ),
    )
    .unwrap();
    let dir = dir.canonicalize().unwrap();
    let mut session =
        Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
    for (name, sound, events) in [
        ("Kick", osu_format::Hitsound::Normal, vec![1000]),
        ("Hat", osu_format::Hitsound::Whistle, vec![1000, 2000]),
    ] {
        let channel = hs_core::Channel::new(0, name, osu_format::SampleSet::Drum, sound);
        session
            .edit(&Edit::AddChannel {
                props: hs_core::ChannelProps::from(&channel),
                index: None,
                events,
                notes: Vec::new(),
            })
            .unwrap();
    }
    assert!(
        session.stacked_costs().is_empty(),
        "no channel is on Mix in"
    );
    let hat = session.project.channels[1].id;
    let mut props = hs_core::ChannelProps::from(&session.project.channels[1]);
    props.stacked = hs_core::Stacked::Mix;
    session.edit(&Edit::SetChannel { id: hat, props }).unwrap();
    let costs = session.stacked_costs();
    assert_eq!(costs.len(), 1, "only the hat is on Mix in");
    let count = |p: &Project| {
        hs_export::custom_index_count(
            p,
            p.diffs
                .iter()
                .filter_map(|d| Some((d, &session.mapset.diffs.get(&d.file)?.timeline))),
        )
    };
    let mut kept = session.project.clone();
    kept.channels[1].stacked = hs_core::Stacked::Keep;
    assert_eq!(costs[&hat], (count(&session.project), count(&kept)));
}

#[test]
fn monitoring_toggles_and_undone_channel_addition_do_not_leave_project_dirty() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path(), "1 A - B", &["Hard"]);
    let mut session =
        Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
    assert!(!session.dirty());

    let kick = hs_core::Channel::new(
        0,
        "Kick",
        osu_format::SampleSet::Drum,
        osu_format::Hitsound::Normal,
    );
    session
        .edit(&Edit::AddChannel {
            props: hs_core::ChannelProps::from(&kick),
            index: None,
            events: Vec::new(),
            notes: Vec::new(),
        })
        .unwrap();
    assert!(session.dirty());

    // Undoing the only edit returns to the saved state even though next_channel_id advanced.
    session.step_history(false);
    assert!(
        !session.dirty(),
        "undoing back to saved state must clear dirty"
    );
    // A group id is never reused across undo either (D-177).
    session.step_history(true);
    let kick_id = session.project.channels[0].id;
    let group = |session: &mut Session| {
        session
            .edit(&Edit::AddGroup {
                name: "Drums".into(),
                channels: vec![kick_id],
            })
            .unwrap();
        session.project.groups.last().unwrap().id
    };
    let first = group(&mut session);
    session.step_history(false);
    assert_ne!(group(&mut session), first);
    session.step_history(false);
    session.step_history(false);
    assert!(!session.dirty(), "the counters don't make it unsaved");

    // Re-adding, saving, then toggling mute/solo (D-14a) does not mark the project dirty.
    session.step_history(true);
    session.save().unwrap();
    assert!(!session.dirty());
    let id = session.project.channels[0].id;
    session
        .edit(&Edit::SetMonitor {
            id,
            muted: true,
            solo: false,
        })
        .unwrap();
    assert!(!session.dirty(), "mute is monitoring-only (D-14a)");
    // Nor does layout: a row's height (D-176) or a folded group (D-177).
    session
        .edit(&Edit::SetRowHeight {
            id,
            height: Some(60),
        })
        .unwrap();
    assert!(!session.dirty(), "a row height is layout");
    session
        .edit(&Edit::AddGroup {
            name: "Drums".into(),
            channels: vec![id],
        })
        .unwrap();
    session.save().unwrap();
    let group = session.project.groups[0].id;
    session
        .edit(&Edit::FoldGroup {
            id: group,
            folded: true,
        })
        .unwrap();
    assert!(!session.dirty(), "a fold is layout");
}

/// D-189: a load says what it trimmed, once; a whole load keeps the file as it is.
#[test]
fn sample_loads_report_trims_and_can_keep_the_whole_file() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path(), "1 A - B", &["Hard"]);
    let mut session =
        Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
    let mut buf = hs_audio::AudioBuffer::silent(1000, 1, 100);
    buf.samples
        .extend((0..200).map(|i| 0.8 * (1.0 - i as f32 / 200.0)));
    buf.samples.extend(vec![0.0; 300]);
    let src = root.path().join("hat.wav");
    let bytes = hs_export::wav::encode_pcm16(&buf);
    std::fs::write(&src, &bytes).unwrap();
    session.import_audio(&src, false).unwrap();
    let trimmed = session.take_trimmed().expect("the load trimmed");
    assert_eq!(trimmed.name, "hat.wav");
    assert_eq!((trimmed.cut.start_ms, trimmed.cut.end_ms), (100.0, 300.0));
    assert!(session.take_trimmed().is_none(), "said once");
    let whole = session.import_audio_whole(&src).unwrap();
    assert!(session.take_trimmed().is_none());
    assert_eq!(std::fs::read(session.root().join(whole)).unwrap(), bytes);
}

#[test]
fn import_slider_sample_copies_dedups_and_respects_network_trust() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path(), "1 A - B", &["Hard"]);
    let mut session =
        Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();

    let src = root.path().join("slide_loop.wav");
    let buf = hs_audio::AudioBuffer::silent(44_100, 1, 2205);
    std::fs::write(&src, hs_export::wav::encode_pcm16(&buf)).unwrap();

    let first = session.import_slider_sample(&src).unwrap();
    assert!(first.starts_with("samples"));
    let second = session.import_slider_sample(&src).unwrap();
    assert_eq!(
        first, second,
        "identical sample reuses existing copy (D-45)"
    );

    let untrusted = Path::new(r"\\hitsounds-rs-test.invalid\share\slide.wav");
    let err = session.import_slider_sample(untrusted).unwrap_err();
    assert!(err.contains("network location"), "{err}");
}

#[test]
fn restore_backup_reloads_mapset_and_updates_backup_list() {
    let root = tempfile::tempdir().unwrap();
    let dir = mapset(root.path(), "1 A - B", &["Hard"]);
    let diff_path = dir.join("A - B (me) [Hard].osu");
    let original = std::fs::read_to_string(&diff_path).unwrap();
    let mut session =
        Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
    assert!(session.backups().is_empty());

    let sample_path = root.path().join("clap.wav");
    let frames = 2205;
    let pcm: Vec<f32> = (0..frames)
        .flat_map(|i| {
            let s = (i as f32 * 0.1).sin() * 0.6;
            [s, s]
        })
        .collect();
    std::fs::write(
        &sample_path,
        hs_export::wav::encode_pcm16(&hs_audio::AudioBuffer {
            sample_rate: 44_100,
            channels: 2,
            samples: pcm,
        }),
    )
    .unwrap();
    let mut clap = hs_core::Channel::new(
        0,
        "Clap",
        osu_format::SampleSet::Soft,
        osu_format::Hitsound::Clap,
    );
    clap.sample = hs_core::SampleSource::File { path: sample_path };
    session
        .edit(&Edit::AddChannel {
            props: hs_core::ChannelProps::from(&clap),
            index: None,
            events: vec![1000],
            notes: Vec::new(),
        })
        .unwrap();

    let plan = session.plan_export();
    assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    session.export().unwrap();
    assert_ne!(std::fs::read_to_string(&diff_path).unwrap(), original);
    let backups = session.backups();
    assert_eq!(backups.len(), 1);

    let restored = session.restore_backup(&backups[0].id).unwrap();
    assert_eq!(restored.diffs_restored, 1);
    assert_eq!(std::fs::read_to_string(&diff_path).unwrap(), original);
    assert!(session.pending_export().is_err());
    assert_eq!(session.backups().len(), 2);
}

pub(super) fn tone_wav(amp: f32, frames: usize) -> Vec<u8> {
    hs_export::wav::encode_pcm16(&hs_audio::AudioBuffer {
        sample_rate: 44_100,
        channels: 1,
        samples: (0..frames)
            .map(|i| amp * if i % 4 < 2 { 1.0 } else { -1.0 })
            .collect(),
    })
}

/// A session on a one-difficulty mapset with a Kick sample channel hitting 1000.
pub(super) fn kick_session(root: &Path) -> (Session, PathBuf) {
    let dir = mapset(root, "1 A - B", &["Hard"]);
    let mut session = Session::create(Arc::new(|_| {}), &dir, &root.join("p"), None).unwrap();
    let file = root.join("kick.wav");
    std::fs::write(&file, tone_wav(0.5, 4410)).unwrap();
    let copy = session.import_audio_whole(&file).unwrap();
    let mut props = hs_core::ChannelProps::from(&hs_core::Channel::new(
        0,
        "Kick",
        osu_format::SampleSet::Drum,
        osu_format::Hitsound::Normal,
    ));
    props.sample = SampleSource::File { path: copy.clone() };
    session
        .edit(&Edit::AddChannel {
            props,
            index: None,
            events: vec![1000],
            notes: vec![],
        })
        .unwrap();
    (session, copy)
}

/// D-203: a sample's waveform is read once, read again when the file changes, and
/// shaping is measured from the one decode.
#[test]
fn sample_waves_are_cached_and_shaping_is_measured() {
    let root = tempfile::tempdir().unwrap();
    let (mut session, copy) = kick_session(root.path());
    let wave = session.sample_wave(&copy).unwrap();
    assert!((wave.raw_stats.pre_clip_peak - 0.5).abs() < 1e-3);
    assert!((wave.duration_ms - 100.0).abs() < 0.1);
    assert_eq!(wave.peaks.len(), crate::wave::WAVE_BUCKETS);
    assert!(Arc::ptr_eq(&wave, &session.sample_wave(&copy).unwrap()));

    let plain = session
        .sample_fx_stats(&copy, &hs_core::SampleFx::default())
        .unwrap();
    assert!(!plain.clipped && (plain.pre_clip_peak - 0.5).abs() < 1e-3);
    assert_eq!(plain, wave.raw_stats);
    let loud = hs_core::SampleFx {
        gain: 3.0,
        end_ms: Some(50),
        ..hs_core::SampleFx::default()
    };
    let stats = session.sample_fx_stats(&copy, &loud).unwrap();
    assert!(stats.clipped && (stats.pre_clip_peak - 1.5).abs() < 1e-2);
    assert!((stats.duration_ms - 50.0).abs() < 0.1);

    // Replaced on disk: a new wave, and shaping measured from the new file.
    std::fs::write(session.root().join(&copy), tone_wav(0.25, 8820)).unwrap();
    let again = session.sample_wave(&copy).unwrap();
    assert!(!Arc::ptr_eq(&wave, &again));
    assert!((again.duration_ms - 200.0).abs() < 0.1);
    let stats = session.sample_fx_stats(&copy, &loud).unwrap();
    assert!((stats.pre_clip_peak - 0.75).abs() < 1e-2);
    assert!(
        session
            .sample_wave(Path::new("samples/missing.wav"))
            .is_none()
    );

    // D-188: the file cost of shaping, only for a shaped channel.
    let id = session.project.channels[0].id;
    assert_eq!(session.fx_file_costs().get(&id), None);
    let mut props = hs_core::ChannelProps::from(&session.project.channels[0]);
    props.sample_fx = loud;
    session.edit(&Edit::SetChannel { id, props }).unwrap();
    assert_eq!(session.project.channels[0].sample_fx, loud.normalized());
    let (with, without) = session.fx_file_costs()[&id];
    assert_eq!(with, without, "one shaped kick still needs one index");
    session.playback.fake_loop(4000.0, 1000.0);
    session.refresh().unwrap();
    assert!(session.playback.loop_length_ms().is_none());
    assert!(!Arc::ptr_eq(&again, &session.sample_wave(&copy).unwrap()));
    session.playback.fake_loop(4000.0, 1000.0);
    session.restore(session.project.clone());
    assert!(session.playback.loop_length_ms().is_none());
}

/// D-202: a chosen file becomes the default hitnormal, and empty objects play it
/// when nothing else was set; one undo puts both back.
#[test]
fn importing_a_default_hitnormal_sets_it_and_the_fallback() {
    let root = tempfile::tempdir().unwrap();
    let (mut session, _) = kick_session(root.path());
    let file = root.path().join("soft-hn.wav");
    std::fs::write(&file, tone_wav(0.3, 2205)).unwrap();
    let copy = session.import_default_hitnormal(&file).unwrap();
    assert!(session.root().join(&copy).is_file());
    assert_eq!(
        session.project.export.default_hitnormal.source,
        hs_core::DefaultHitnormalSource::File { path: copy.clone() }
    );
    assert_eq!(
        session.project.fallback,
        hs_core::FallbackTarget::DefaultHitnormal
    );
    // Auditioning it needs an output device; without one it says so.
    let heard = session.audition_default_hitnormal();
    assert!(heard.is_ok() || session.playback.device_error().is_some());
    session.step_history(false);
    assert_eq!(
        session.project.export.default_hitnormal,
        hs_core::DefaultHitnormal::default()
    );
    assert_eq!(session.project.fallback, hs_core::FallbackTarget::None);
    // A fallback already chosen is left alone.
    let id = session.project.channels[0].id;
    session
        .edit(&Edit::SetFallback {
            channel: hs_core::FallbackTarget::Channel(id),
        })
        .unwrap();
    session.import_default_hitnormal(&file).unwrap();
    assert_eq!(
        session.project.fallback,
        hs_core::FallbackTarget::Channel(id)
    );
}

/// D-206: one pass of a pattern at the red line's tempo, through the export's
/// packing: muted channels drop out and the loop is the pattern's length.
#[test]
fn a_pattern_loop_lays_one_pass_at_the_red_lines_tempo() {
    let root = tempfile::tempdir().unwrap();
    let (mut session, _) = kick_session(root.path());
    let kick = session.project.channels[0].id;
    let pattern = hs_core::Pattern {
        id: 0,
        name: "Beat".into(),
        length: 2 * hs_core::pattern::TICKS_PER_BEAT,
        steps: vec![
            hs_core::Step {
                channel: kick,
                at: 0,
            },
            hs_core::Step {
                channel: kick,
                at: 24,
            },
            hs_core::Step {
                channel: kick,
                at: 72,
            },
        ],
    };
    session
        .edit(&Edit::PutPattern {
            pattern,
            clips: vec![],
        })
        .unwrap();
    let id = session.project.patterns[0].id;
    // The mapset's red line is 500 ms a beat.
    let (hits, state) = session.pattern_loop_hits(id, 5000.0).unwrap();
    assert_eq!((state.beat_ms, state.length_ms), (500.0, 1000.0));
    assert_eq!(
        hits.iter().map(|h| h.time).collect::<Vec<_>>(),
        vec![0, 250, 750]
    );
    assert!(hits.iter().all(|h| h.sounds.iter().any(|s| {
        s.content
            .iter()
            .any(|m| matches!(&m.source, Source::File { .. }))
    })));
    // The song's own kick at 1000 is not in the loop.
    assert!(hits.iter().all(|h| h.time < 1000));
    assert!(session.pattern_loop_hits(99, 0.0).is_err());

    session
        .edit(&Edit::SetMonitor {
            id: kick,
            muted: true,
            solo: false,
        })
        .unwrap();
    let (hits, _) = session.pattern_loop_hits(id, 0.0).unwrap();
    assert!(hits.iter().all(|h| h.sounds.is_empty()), "{hits:?}");

    // Playing it needs an output device.
    if session.playback.device_error().is_some() {
        assert!(session.start_pattern_loop(id, 0.0).is_err());
        return;
    }
    session.start_pattern_loop(id, 0.0).unwrap();
    let (looping, beat) = session.pattern_loop().unwrap();
    assert_eq!(looping, id);
    assert!((0.0..2.0).contains(&beat));
    session.stop_pattern_loop();
    assert_eq!(session.pattern_loop(), None);
    // Playing the song ends a loop too.
    session.start_pattern_loop(id, 0.0).unwrap();
    session.transport(Transport::Play).unwrap();
    assert_eq!(session.pattern_loop(), None);
    session.transport(Transport::Pause).unwrap();
}

/// D-206: pausing during a pattern loop ends it, so it is never left looping with
/// the song's transport stopped.
#[test]
fn pausing_ends_a_pattern_loop() {
    let root = tempfile::tempdir().unwrap();
    let (mut session, _) = kick_session(root.path());
    session.pattern_loop = Some(PatternLoop {
        pattern: 0,
        at_ms: 0.0,
        beat_ms: 500.0,
        length_ms: 1000.0,
    });
    session.playback.fake_loop(4000.0, 1000.0);
    assert_eq!(session.playback.loop_length_ms(), Some(1000.0));
    // Without an output device the pause itself fails, after the loop ends.
    let _ = session.transport(Transport::Pause);
    assert_eq!(session.playback.loop_length_ms(), None);
    assert_eq!(session.pattern_loop(), None);
    // A rate change leaves a loop alone.
    session.playback.fake_loop(4000.0, 1000.0);
    let _ = session.transport(Transport::Rate { rate: 0.5 });
    assert_eq!(session.playback.loop_length_ms(), Some(1000.0));
}

/// D-203, D-216: a file heard outside the project is shaped as a channel would shape it,
/// and read again each time, so a replaced file never plays its old sound.
#[test]
fn a_file_outside_the_project_is_shaped_and_never_cached() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("tone.wav");
    std::fs::write(&file, tone_wav(0.2, 4410)).unwrap();
    let peak = |a: &hs_audio::AudioBuffer| a.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let plain = audition::shaped_file(&file, &hs_core::SampleFx::default()).unwrap();
    let louder = hs_core::SampleFx {
        gain: 2.0,
        end_ms: Some(50),
        ..Default::default()
    };
    let shaped = audition::shaped_file(&file, &louder).unwrap();
    assert!((peak(&shaped) - 2.0 * peak(&plain)).abs() < 0.01);
    assert!((shaped.duration_ms() - 50.0).abs() < 1.0);
    std::fs::write(&file, tone_wav(0.4, 2205)).unwrap();
    let replaced = audition::shaped_file(&file, &hs_core::SampleFx::default()).unwrap();
    assert_eq!(replaced.frames(), 2205);
    let text = root.path().join("notes.txt");
    std::fs::write(&text, "not audio").unwrap();
    assert!(audition::shaped_file(&text, &louder).is_err());
}
