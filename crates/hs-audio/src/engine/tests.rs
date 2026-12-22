//! Device selection, stream recovery, shutdown and sample rate conversion.

use super::*;
use cpal::SupportedBufferSize;

fn config(channels: u16, rate: u32, format: SampleFormat) -> SupportedStreamConfig {
    SupportedStreamConfig::new(channels, rate, SupportedBufferSize::Unknown, format)
}

fn range(channels: u16, min: u32, max: u32, format: SampleFormat) -> SupportedStreamConfigRange {
    SupportedStreamConfigRange::new(channels, min, max, SupportedBufferSize::Unknown, format)
}

fn summary(c: &SupportedStreamConfig) -> (u16, u32, SampleFormat) {
    (c.channels(), c.sample_rate(), c.sample_format())
}

#[test]
fn a_device_that_never_answers_is_an_error_and_stays_silent_when_it_does() {
    // D-209: the driver blocks until `answer`, long after `start_with` gave up.
    let (answer, driver) = mpsc::channel::<()>();
    let (told_tx, told) = mpsc::channel();
    let started = Engine::start_with(
        Duration::from_millis(20),
        move |_commands, _clock, stop, ready| {
            let _ = driver.recv();
            let heard = ready.send(Ok(48_000)).is_ok();
            let _ = told_tx.send((heard, stop.load(Ordering::Acquire)));
        },
    );
    assert!(matches!(started, Err(EngineError::Timeout)));
    answer.send(()).unwrap();
    // Nobody listens any more, and the thread is told to stop.
    assert_eq!(told.recv(), Ok((false, true)));
}

#[test]
fn a_device_that_opens_or_fails_in_time_is_reported_as_it_is() {
    let opened = Engine::start_with(OPEN_WAIT, |_, _, _, ready| {
        let _ = ready.send(Ok(44_100));
    });
    assert_eq!(opened.unwrap().sample_rate(), 44_100);
    let failed = Engine::start_with(OPEN_WAIT, |_, _, _, ready| {
        let _ = ready.send(Err(EngineError::NoDevice));
    });
    assert!(matches!(failed, Err(EngineError::NoDevice)));
    let died = Engine::start_with(OPEN_WAIT, |_, _, _, _| {});
    assert!(matches!(died, Err(EngineError::Device(_))));
}

#[test]
fn closing_does_not_wait_for_a_stuck_driver() {
    // A thread the driver holds is left behind, so the app can close (D-209).
    let (answer, driver) = mpsc::channel::<()>();
    let stuck = std::thread::spawn(move || {
        let _ = driver.recv();
    });
    assert!(!finish(&stuck, Duration::from_millis(20)));
    drop(answer);
    assert!(finish(&stuck, CLOSE_WAIT));
    // Closing only observes completion. It never consumes the handle to join.
    stuck.join().unwrap();
}

#[test]
fn closing_during_reconnect_discards_the_stream_and_silences_late_callbacks() {
    let (flag_tx, flag_rx) = mpsc::channel();
    let engine = Engine::start_with(OPEN_WAIT, move |_, _, stop, ready| {
        flag_tx.send(stop).unwrap();
        ready.send(Ok(48_000)).unwrap();
    })
    .unwrap();
    let stop = flag_rx.recv().unwrap();
    let mut block = [1_u16, 65535];
    assert!(!silence_if_stopped(&stop, &mut block));
    assert_eq!(block, [1, 65535]);

    // The replacement returns from the driver after the project has closed.
    drop(engine);
    let reopened = start_if_open(&stop, live(2), |_| panic!("played a closed project"));
    assert!(reopened.unwrap().is_none());
    assert!(silence_if_stopped(&stop, &mut block));
    assert_eq!(block, [32768; 2]);
    let mut floats = [-1.0_f32, 1.0];
    assert!(silence_if_stopped(&stop, &mut floats));
    assert_eq!(floats, [0.0; 2]);
}

#[test]
fn the_default_config_opens_when_it_fits() {
    let default = config(2, 48_000, SampleFormat::F32);
    let ranges = [range(2, 44_100, 96_000, SampleFormat::I16)];
    for rate in [None, Some(48_000)] {
        let chosen = choose_config(Some(default), &ranges, rate).unwrap();
        assert_eq!(summary(&chosen), (2, 48_000, SampleFormat::F32));
    }
}

#[test]
fn a_replacement_device_opens_at_the_mixer_rate_when_it_lists_it() {
    // cross-platform.md §17.6: the mixer ran at 44.1 kHz; the new device defaults to
    // 48 kHz.
    let default = config(2, 48_000, SampleFormat::F32);
    let ranges = [
        range(6, 44_100, 48_000, SampleFormat::F32),
        range(2, 48_000, 48_000, SampleFormat::F32),
        range(2, 44_100, 48_000, SampleFormat::I16),
        range(2, 44_100, 48_000, SampleFormat::I32),
    ];
    let chosen = choose_config(Some(default), &ranges, Some(44_100)).unwrap();
    assert_eq!(summary(&chosen), (2, 44_100, SampleFormat::I32));
}

#[test]
fn a_device_without_the_mixer_rate_opens_at_its_own() {
    let default = config(2, 48_000, SampleFormat::F32);
    let ranges = [range(2, 48_000, 48_000, SampleFormat::F32)];
    let chosen = choose_config(Some(default), &ranges, Some(44_100)).unwrap();
    assert_eq!(summary(&chosen), (2, 48_000, SampleFormat::F32));
}

#[test]
fn a_24_bit_only_device_is_played() {
    // Some USB interfaces offer 24-bit only (cross-platform.md §17.6).
    let default = config(2, 96_000, SampleFormat::I24);
    let chosen = choose_config(Some(default), &[], None).unwrap();
    assert_eq!(summary(&chosen), (2, 96_000, SampleFormat::I24));
    assert!(PLAYABLE.contains(&SampleFormat::U24));
}

#[test]
fn a_dsd_default_falls_back_to_pcm_and_dsd_only_is_refused() {
    let default = config(2, 2_822_400, SampleFormat::DsdU8);
    let ranges = [
        range(2, 2_822_400, 2_822_400, SampleFormat::DsdU8),
        range(2, 44_100, 192_000, SampleFormat::I32),
    ];
    let chosen = choose_config(Some(default), &ranges, None).unwrap();
    assert_eq!(summary(&chosen), (2, 48_000, SampleFormat::I32));
    let error = choose_config(Some(default), &ranges[..1], None).unwrap_err();
    assert!(
        matches!(error, EngineError::Format(ref f) if f.contains("dsd")),
        "{error}"
    );
    assert!(matches!(
        choose_config(None, &[], None),
        Err(EngineError::Format(_))
    ));
}

#[test]
fn the_devices_configs_are_listed_only_when_the_default_does_not_fit() {
    let default = config(2, 48_000, SampleFormat::F32);
    // A default at the right rate plays as it is, with no listing.
    for rate in [None, Some(48_000)] {
        let chosen = config_for(
            Ok(default),
            || panic!("the device's configs were listed"),
            rate,
        )
        .unwrap();
        assert_eq!(summary(&chosen), (2, 48_000, SampleFormat::F32));
    }
    // At another rate, the device is asked once.
    let mut asked = 0;
    let chosen = config_for(
        Ok(default),
        || {
            asked += 1;
            vec![range(2, 44_100, 48_000, SampleFormat::I16)]
        },
        Some(44_100),
    )
    .unwrap();
    assert_eq!(asked, 1);
    assert_eq!(summary(&chosen), (2, 44_100, SampleFormat::I16));
    // A default the stream can't write needs the listing too.
    let mut asked = 0;
    let dsd = config(2, 2_822_400, SampleFormat::DsdU8);
    let chosen = config_for(
        Ok(dsd),
        || {
            asked += 1;
            vec![range(2, 44_100, 192_000, SampleFormat::I32)]
        },
        None,
    )
    .unwrap();
    assert_eq!(asked, 1);
    assert_eq!(summary(&chosen), (2, 48_000, SampleFormat::I32));
    // No default at all: the listing is all there is, and with none the error is
    // the device's own.
    let chosen = config_for(
        Err("no default".into()),
        || vec![range(2, 44_100, 48_000, SampleFormat::I16)],
        None,
    )
    .unwrap();
    assert_eq!(summary(&chosen), (2, 48_000, SampleFormat::I16));
    let error = config_for(Err("no default".into()), Vec::new, None).unwrap_err();
    assert!(
        matches!(error, EngineError::Device(ref why) if why == "no default"),
        "{error}"
    );
}

#[test]
fn a_default_the_stream_cannot_write_is_named_when_nothing_else_is_listed() {
    let dsd = config(2, 2_822_400, SampleFormat::DsdU8);
    let check = |error: EngineError| match error {
        EngineError::Format(formats) => assert_eq!(formats, "dsdu8"),
        other => panic!("{other}"),
    };
    check(choose_config(Some(dsd), &[], None).unwrap_err());
    check(config_for(Ok(dsd), Vec::new, None).unwrap_err());
    // The default's format and the listed ones, each named once.
    let ranges = [
        range(2, 2_822_400, 2_822_400, SampleFormat::DsdU8),
        range(2, 5_644_800, 5_644_800, SampleFormat::DsdU16),
    ];
    match choose_config(Some(dsd), &ranges, None).unwrap_err() {
        EngineError::Format(formats) => assert_eq!(formats, "dsdu8, dsdu16"),
        other => panic!("{other}"),
    }
    // With no default and no listing there is nothing to name.
    match choose_config(None, &[], None).unwrap_err() {
        EngineError::Format(formats) => assert_eq!(formats, "none listed"),
        other => panic!("{other}"),
    }
}

#[test]
fn a_device_with_no_default_opens_its_best_listed_config() {
    let ranges = [
        range(1, 8_000, 22_050, SampleFormat::I16),
        range(2, 8_000, 22_050, SampleFormat::U8),
    ];
    let chosen = choose_config(None, &ranges, None).unwrap();
    assert_eq!(summary(&chosen), (2, 22_050, SampleFormat::U8));
}

/// Renders `frames` device frames in blocks of `sizes`, from a mixer that counts
/// up one per frame on both channels.
fn convert(mixer_rate: u32, device_rate: u32, sizes: &[usize]) -> (Vec<f32>, usize) {
    let mut converter = RateConverter::new(mixer_rate, device_rate, 2);
    let mut next = 0.0_f32;
    let mut rendered = 0;
    let mut out = Vec::new();
    for &size in sizes {
        let mut block = vec![f32::NAN; size * 2];
        converter.render(&mut block, |frames| {
            for frame in frames.as_chunks_mut::<2>().0 {
                frame.fill(next);
                next += 1.0;
                rendered += 1;
            }
        });
        out.extend(block.as_chunks::<2>().0.iter().map(|f| {
            assert_eq!(f[0], f[1]);
            f[0]
        }));
    }
    (out, rendered)
}

#[test]
fn converting_steps_through_the_mixer_at_the_rate_ratio() {
    // 44.1 kHz into a 48 kHz device: each device frame advances 0.91875 mixer frames,
    // the same whatever the block sizes.
    let (one, rendered) = convert(44_100, 48_000, &[960]);
    let (split, _) = convert(44_100, 48_000, &[7, 512, 1, 440]);
    let step = 44_100.0 / 48_000.0;
    for (i, (a, b)) in one.iter().zip(&split).enumerate() {
        let expected = (i as f64 * step) as f32;
        assert!((a - expected).abs() < 1e-3, "frame {i}: {a} vs {expected}");
        assert!((a - b).abs() < 1e-3, "frame {i}: {a} vs {b}");
    }
    assert_eq!(rendered, (959.0 * step) as usize + 2);
}

#[test]
fn converting_down_skips_mixer_frames_without_losing_time() {
    // 96 kHz into 44.1 kHz: more than two mixer frames per device frame.
    let (out, rendered) = convert(96_000, 44_100, &[100, 3, 250]);
    let step = 96_000.0 / 44_100.0;
    for (i, v) in out.iter().enumerate() {
        let expected = (i as f64 * step) as f32;
        assert!((v - expected).abs() < 1e-2, "frame {i}: {v} vs {expected}");
    }
    assert!(rendered >= (352.0 * step) as usize);
}

#[test]
fn a_partial_frame_is_silent() {
    let mut converter = RateConverter::new(44_100, 48_000, 2);
    let mut block = [f32::NAN; 5];
    converter.render(&mut block, |frames| frames.fill(0.5));
    assert_eq!(block[4], 0.0);
    assert!(block[..4].iter().all(|v| (v - 0.5).abs() < 1e-6));
}

fn live(id: u32) -> Live<u32> {
    Live {
        stream: id,
        failed: Arc::new(AtomicBool::new(false)),
    }
}

/// What the stream's error callback does to its own flag.
fn fail<S>(live: &Live<S>) {
    live.failed.store(true, Ordering::Release);
}

const MS: fn(u64) -> Duration = Duration::from_millis;

#[test]
fn the_wait_doubles_with_each_quick_failure_and_a_stable_stream_resets_it() {
    let mut backoff = Backoff::default();
    let mut now = Instant::now();
    let mut waits = Vec::new();
    for _ in 0..8 {
        backoff.opened(now);
        now += MS(10);
        backoff.failed(now);
        let reopen_at = backoff.not_before.unwrap();
        waits.push(reopen_at - now);
        assert!(!backoff.ready(reopen_at - MS(1)));
        assert!(backoff.ready(reopen_at));
        now = reopen_at;
    }
    assert_eq!(waits, [200, 400, 800, 1600, 3200, 5000, 5000, 5000].map(MS));

    // A stream that played for a while and then failed is replaced at once.
    backoff.opened(now);
    now += STABLE;
    backoff.failed(now);
    assert!(backoff.ready(now));
    // And the next quick failure starts from the short wait again.
    backoff.opened(now);
    now += MS(10);
    backoff.failed(now);
    assert_eq!(backoff.not_before.unwrap() - now, RETRY_INTERVAL);
}

#[test]
fn a_device_that_fails_right_after_it_opens_is_not_reopened_in_a_loop() {
    let t0 = Instant::now();
    let mut keeper = Keeper::new(live(0), t0);
    let mut opened = vec![t0];
    // Every stream fails the moment it opens, and the worker looks every
    // millisecond for a minute: without a back-off that is tens of thousands of
    // opens.
    for ms in 0..60_000 {
        let now = t0 + MS(ms);
        if let Some(stream) = &keeper.live {
            fail(stream);
        }
        keeper.reap(now);
        keeper.reopen(now, || {
            opened.push(now);
            Some(live(opened.len() as u32))
        });
    }
    let gaps: Vec<_> = opened.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert!(opened.len() < 20, "{} opens in a minute", opened.len());
    assert!(gaps[0] >= RETRY_INTERVAL, "{gaps:?}");
    assert!(gaps.windows(2).all(|pair| pair[0] <= pair[1]), "{gaps:?}");
    assert!(
        gaps.last().is_some_and(|gap| *gap >= BACKOFF_MAX),
        "{gaps:?}"
    );
}

#[test]
fn a_late_error_from_a_replaced_stream_does_not_reopen_the_new_one() {
    let t0 = Instant::now();
    let first = live(1);
    let first_flag = first.failed.clone();
    let mut keeper = Keeper::new(first, t0);
    let later = t0 + Duration::from_secs(10);

    // The first stream plays, then fails, and is replaced.
    first_flag.store(true, Ordering::Release);
    assert!(keeper.reap(later));
    assert!(!keeper.is_open());
    keeper.reopen(later, || Some(live(2)));
    assert_eq!(keeper.live.as_ref().map(|l| l.stream), Some(2));

    // The audio host reports the old stream's failure again, late.
    first_flag.store(true, Ordering::Release);
    assert!(!keeper.reap(later + MS(1)), "the new stream was dropped");
    assert_eq!(keeper.live.as_ref().map(|l| l.stream), Some(2));
    // Its own failure still counts.
    fail(keeper.live.as_ref().unwrap());
    assert!(keeper.reap(later + MS(2)));
}

#[test]
fn a_stream_that_could_not_be_opened_is_tried_again_at_the_next_look() {
    let t0 = Instant::now();
    let mut keeper = Keeper::new(live(1), t0);
    fail(keeper.live.as_ref().unwrap());
    assert!(keeper.reap(t0 + Duration::from_secs(10)));
    let now = t0 + Duration::from_secs(10);
    keeper.reopen(now, || None);
    assert!(!keeper.is_open());
    keeper.reopen(now + RETRY_INTERVAL, || Some(live(2)));
    assert!(keeper.is_open());
}

#[test]
fn only_a_lost_device_raises_the_flag() {
    let worker = std::thread::current();
    let flag = AtomicBool::new(false);
    for kind in [
        ErrorKind::DeviceChanged,
        ErrorKind::DeviceBusy,
        ErrorKind::RealtimeDenied,
    ] {
        report(&flag, &worker, kind);
        assert!(!flag.load(Ordering::Acquire), "{kind:?}");
    }
    for kind in [ErrorKind::StreamInvalidated, ErrorKind::DeviceNotAvailable] {
        flag.store(false, Ordering::Release);
        report(&flag, &worker, kind);
        assert!(flag.load(Ordering::Acquire), "{kind:?}");
    }
}
