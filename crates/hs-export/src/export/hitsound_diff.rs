//! Difficulties made for hitsounds alone: the hitsound-only copies (D-19) and the base
//! hitsound difficulty (D-95).

use super::planning::osu_file;
use crate::export_notice::Notice;
use crate::slider_sounds::SliderPlaying;
use hs_core::paths::name_key;
use hs_core::projection::DiffTimeline;
use osu_format::OsuDocument;
use std::collections::BTreeMap;
use std::path::Path;

/// The `[Metadata] Version` of the base hitsound difficulty (D-95).
pub const BASE_VERSION: &str = "Hitsounds (base layer)";

/// Whether `file` is named as a base hitsound difficulty (D-95). Such a file is output,
/// never a difficulty to hitsound.
pub fn is_base_file(file: &str) -> bool {
    file.to_ascii_lowercase()
        .ends_with(&format!("[{}].osu", BASE_VERSION.to_ascii_lowercase()))
}

/// The base hitsound difficulty's file name, after the template's
/// `Artist - Title (Creator) [Version].osu`.
pub(super) fn base_file_name(template: &str) -> String {
    let stem = template.rsplit_once('.').map_or(template, |(stem, _)| stem);
    match stem.rfind('[').filter(|_| stem.ends_with(']')) {
        Some(open) => format!("{}[{BASE_VERSION}].osu", &stem[..open]),
        None => format!("{stem} [{BASE_VERSION}].osu"),
    }
}

/// A copy of the difficulty holding nothing but its timing and one circle per hit,
/// for mappers who copy hitsounds by hand (D-19). Every `combo_length` circles start a
/// combo and nothing stacks, as in [`base_document`] (D-214, D-217).
pub(super) fn hitsound_only(
    written: &OsuDocument,
    timeline: &DiffTimeline,
    hits: &[crate::WrittenHit],
    ticks: &[(hs_core::Ms, SliderPlaying)],
    file: &str,
    combo_length: usize,
) -> (String, String) {
    let mut doc = written.clone();
    let mut circles: Vec<_> = hits
        .iter()
        .map(|h| {
            let flags = u8::from(h.whistle) * 2 + u8::from(h.finish) * 4 + u8::from(h.clap) * 8;
            (
                timeline.edges[h.edge].time,
                flags,
                h.normal_set.index(),
                h.addition_set.index(),
                0,
                0,
            )
        })
        .chain(
            ticks
                .iter()
                .map(|(time, tick)| (*time, 0, tick.set.index(), 0, tick.index, tick.volume)),
        )
        .collect();
    circles.sort_by_key(|circle| circle.0);
    let lines = circles
        .iter()
        .enumerate()
        .map(|(i, &(time, flags, set, addition, index, volume))| {
            let kind = circle_type(i, combo_length);
            format!("256,192,{time},{kind},{flags},{set}:{addition}:{index}:{volume}:")
        })
        .collect();
    if let Some(section) = doc.section_mut("HitObjects") {
        section.replace_lines(lines);
    }
    if let Some(section) = doc.section_mut("Events") {
        section.replace_lines(vec![String::new()]);
    }
    no_stacking(&mut doc);
    rename(&mut doc, |version| format!("{version} (hitsounds)"));
    let out_file = match file.rsplit_once('.') {
        Some((stem, ext)) if stem.ends_with(']') => {
            format!("{} (hitsounds)].{ext}", &stem[..stem.len() - 1])
        }
        Some((stem, ext)) => format!("{stem} (hitsounds).{ext}"),
        None => format!("{file} (hitsounds)"),
    };
    (out_file, doc.serialize())
}

/// The osu! object type of the circle at `position`: 5 when it starts a combo, else 1.
fn circle_type(position: usize, combo_length: usize) -> u8 {
    if position.is_multiple_of(combo_length) {
        5
    } else {
        1
    }
}

/// Sets `[Metadata] Version` from the old one and clears `BeatmapID`, so osu! treats
/// the file as a new difficulty of the set.
fn rename(doc: &mut OsuDocument, version: impl Fn(&str) -> String) {
    if let Some(section) = doc.section_mut("Metadata") {
        for line in &mut section.lines {
            if let Some((key, value)) = line.split_once(':') {
                match key.trim() {
                    "Version" => *line = format!("Version:{}", version(value.trim())),
                    "BeatmapID" => *line = "BeatmapID:0".into(),
                    _ => {}
                }
            }
        }
    }
}

/// The difficulty the base hitsound difficulty is made from (D-95).
pub(super) struct Template {
    pub(super) file: String,
    pub(super) doc: OsuDocument,
    pub(super) timeline: DiffTimeline,
}

/// The difficulty the base hitsound difficulty copies its settings and timing from
/// (D-95). Honors `preferred` (`project.audio.reference_diff`) when readable; otherwise
/// prefers the majority `AudioFilename` across readable standard/catch difficulties,
/// breaking ties by file name. An earlier base hitsound difficulty is never one.
pub(super) fn base_template(
    mapset: &Path,
    inputs: &BTreeMap<String, crate::safe_write::FileStamp>,
    generated: Option<&str>,
    preferred: Option<&str>,
) -> Result<Template, Notice> {
    let readable: Vec<Template> = inputs
        .keys()
        .filter(|f| osu_file(f) && !is_base_file(f))
        .filter(|f| generated.is_none_or(|g| name_key(g) != name_key(f)))
        .filter_map(|file| {
            let text = std::fs::read_to_string(mapset.join(file)).ok()?;
            let doc = OsuDocument::parse(&text);
            doc.format_version()?;
            if !matches!(doc.value("General", "Mode"), None | Some("0") | Some("2")) {
                return None;
            }
            let timeline = DiffTimeline::from_document(&doc).ok()?;
            Some(Template {
                file: file.clone(),
                doc,
                timeline,
            })
        })
        .collect();
    if readable.is_empty() {
        return Err(Notice::NoBaseTemplate);
    }
    if let Some(pref) = preferred
        && let Some(pos) = readable
            .iter()
            .position(|t| name_key(&t.file) == name_key(pref))
    {
        return Ok(readable.into_iter().nth(pos).unwrap());
    }
    // Group by case-insensitive AudioFilename so a lone rate-changed practice diff
    // doesn't hijack the base hitsound difficulty when it happens to sort first.
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for t in &readable {
        let key = t
            .doc
            .value("General", "AudioFilename")
            .unwrap_or("")
            .trim_matches('"')
            .to_ascii_lowercase();
        *counts.entry(key).or_default() += 1;
    }
    let best_idx = (0..readable.len())
        .max_by(|&a, &b| {
            let key_of = |i: usize| {
                readable[i]
                    .doc
                    .value("General", "AudioFilename")
                    .unwrap_or("")
                    .trim_matches('"')
                    .to_ascii_lowercase()
            };
            counts[&key_of(a)]
                .cmp(&counts[&key_of(b)])
                .then_with(|| b.cmp(&a))
        })
        .unwrap_or(0);
    Ok(readable.into_iter().nth(best_idx).unwrap())
}

/// The base layer as a difficulty of its own (D-95): the template's settings and timing,
/// no storyboard or breaks, and one circle per base-layer moment, as in a hitsound
/// difficulty made by hand. Its hitsounds are then applied like any difficulty's.
///
/// Every circle starts a combo and nothing stacks, as in Mapping Tools' Hitsound Studio
/// export: the circles share one spot, so stacking would only shift them (D-214). A
/// `combo_length` above 1 makes longer combos (D-217).
pub(super) fn base_document(
    template: &OsuDocument,
    timeline: &DiffTimeline,
    combo_length: usize,
) -> OsuDocument {
    let mut doc = template.clone();
    let circles = timeline
        .edges
        .iter()
        .enumerate()
        .map(|(i, edge)| {
            let kind = circle_type(i, combo_length);
            format!("256,192,{},{kind},0,0:0:0:0:", edge.time)
        })
        .collect();
    if let Some(section) = doc.section_mut("HitObjects") {
        section.replace_lines(circles);
    }
    if let Some(section) = doc.section_mut("Events") {
        // Keep the blank line that separates it from the next section.
        section.replace_lines(vec![String::new()]);
    }
    no_stacking(&mut doc);
    rename(&mut doc, |_| BASE_VERSION.into());
    doc
}

/// Sets `[General] StackLeniency` to 0, adding the line when the template has none, since
/// osu! would then use its own default.
fn no_stacking(doc: &mut OsuDocument) {
    const LINE: &str = "StackLeniency: 0";
    let Some(section) = doc.section_mut("General") else {
        return;
    };
    let mut lines = section.lines.clone();
    let is_key = |line: &String| {
        line.split_once(':')
            .is_some_and(|(key, _)| key.trim() == "StackLeniency")
    };
    if let Some(line) = lines.iter_mut().find(|line| is_key(line)) {
        *line = LINE.into();
    } else {
        // Before the blank line that separates it from the next section.
        let end = lines
            .iter()
            .rposition(|line| !line.trim().is_empty())
            .map_or(0, |last| last + 1);
        lines.insert(end, LINE.into());
    }
    section.replace_lines(lines);
}
