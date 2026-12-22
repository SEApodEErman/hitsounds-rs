//! General MIDI names, and the slots new drum channels start on (keysounds.md §12.9).

use osu_format::{Hitsound, SampleSet};

/// The MIDI channel General MIDI keeps for drums, 1-based.
pub const DRUM_CHANNEL: u8 = 10;

/// The GM (and GM2) percussion name of a key on the drum channel.
pub fn drum_name(key: u8) -> Option<&'static str> {
    Some(match key {
        27 => "High Q",
        28 => "Slap",
        29 => "Scratch Push",
        30 => "Scratch Pull",
        31 => "Sticks",
        32 => "Square Click",
        33 => "Metronome Click",
        34 => "Metronome Bell",
        35 => "Acoustic Bass Drum",
        36 => "Bass Drum",
        37 => "Side Stick",
        38 => "Acoustic Snare",
        39 => "Hand Clap",
        40 => "Electric Snare",
        41 => "Low Floor Tom",
        42 => "Closed Hi-Hat",
        43 => "High Floor Tom",
        44 => "Pedal Hi-Hat",
        45 => "Low Tom",
        46 => "Open Hi-Hat",
        47 => "Low-Mid Tom",
        48 => "Hi-Mid Tom",
        49 => "Crash Cymbal 1",
        50 => "High Tom",
        51 => "Ride Cymbal 1",
        52 => "Chinese Cymbal",
        53 => "Ride Bell",
        54 => "Tambourine",
        55 => "Splash Cymbal",
        56 => "Cowbell",
        57 => "Crash Cymbal 2",
        58 => "Vibraslap",
        59 => "Ride Cymbal 2",
        60 => "Hi Bongo",
        61 => "Low Bongo",
        62 => "Mute Hi Conga",
        63 => "Open Hi Conga",
        64 => "Low Conga",
        65 => "High Timbale",
        66 => "Low Timbale",
        67 => "High Agogo",
        68 => "Low Agogo",
        69 => "Cabasa",
        70 => "Maracas",
        71 => "Short Whistle",
        72 => "Long Whistle",
        73 => "Short Guiro",
        74 => "Long Guiro",
        75 => "Claves",
        76 => "Hi Wood Block",
        77 => "Low Wood Block",
        78 => "Mute Cuica",
        79 => "Open Cuica",
        80 => "Mute Triangle",
        81 => "Open Triangle",
        82 => "Shaker",
        83 => "Jingle Bell",
        84 => "Bell Tree",
        85 => "Castanets",
        86 => "Mute Surdo",
        87 => "Open Surdo",
        _ => return None,
    })
}

const PROGRAMS: [&str; 128] = [
    "Acoustic Grand Piano",
    "Bright Acoustic Piano",
    "Electric Grand Piano",
    "Honky-tonk Piano",
    "Electric Piano 1",
    "Electric Piano 2",
    "Harpsichord",
    "Clavinet",
    "Celesta",
    "Glockenspiel",
    "Music Box",
    "Vibraphone",
    "Marimba",
    "Xylophone",
    "Tubular Bells",
    "Dulcimer",
    "Drawbar Organ",
    "Percussive Organ",
    "Rock Organ",
    "Church Organ",
    "Reed Organ",
    "Accordion",
    "Harmonica",
    "Tango Accordion",
    "Acoustic Guitar (nylon)",
    "Acoustic Guitar (steel)",
    "Electric Guitar (jazz)",
    "Electric Guitar (clean)",
    "Electric Guitar (muted)",
    "Overdriven Guitar",
    "Distortion Guitar",
    "Guitar Harmonics",
    "Acoustic Bass",
    "Electric Bass (finger)",
    "Electric Bass (pick)",
    "Fretless Bass",
    "Slap Bass 1",
    "Slap Bass 2",
    "Synth Bass 1",
    "Synth Bass 2",
    "Violin",
    "Viola",
    "Cello",
    "Contrabass",
    "Tremolo Strings",
    "Pizzicato Strings",
    "Orchestral Harp",
    "Timpani",
    "String Ensemble 1",
    "String Ensemble 2",
    "Synth Strings 1",
    "Synth Strings 2",
    "Choir Aahs",
    "Voice Oohs",
    "Synth Voice",
    "Orchestra Hit",
    "Trumpet",
    "Trombone",
    "Tuba",
    "Muted Trumpet",
    "French Horn",
    "Brass Section",
    "Synth Brass 1",
    "Synth Brass 2",
    "Soprano Sax",
    "Alto Sax",
    "Tenor Sax",
    "Baritone Sax",
    "Oboe",
    "English Horn",
    "Bassoon",
    "Clarinet",
    "Piccolo",
    "Flute",
    "Recorder",
    "Pan Flute",
    "Blown Bottle",
    "Shakuhachi",
    "Whistle",
    "Ocarina",
    "Lead 1 (square)",
    "Lead 2 (sawtooth)",
    "Lead 3 (calliope)",
    "Lead 4 (chiff)",
    "Lead 5 (charang)",
    "Lead 6 (voice)",
    "Lead 7 (fifths)",
    "Lead 8 (bass + lead)",
    "Pad 1 (new age)",
    "Pad 2 (warm)",
    "Pad 3 (polysynth)",
    "Pad 4 (choir)",
    "Pad 5 (bowed)",
    "Pad 6 (metallic)",
    "Pad 7 (halo)",
    "Pad 8 (sweep)",
    "FX 1 (rain)",
    "FX 2 (soundtrack)",
    "FX 3 (crystal)",
    "FX 4 (atmosphere)",
    "FX 5 (brightness)",
    "FX 6 (goblins)",
    "FX 7 (echoes)",
    "FX 8 (sci-fi)",
    "Sitar",
    "Banjo",
    "Shamisen",
    "Koto",
    "Kalimba",
    "Bagpipe",
    "Fiddle",
    "Shanai",
    "Tinkle Bell",
    "Agogo",
    "Steel Drums",
    "Woodblock",
    "Taiko Drum",
    "Melodic Tom",
    "Synth Drum",
    "Reverse Cymbal",
    "Guitar Fret Noise",
    "Breath Noise",
    "Seashore",
    "Bird Tweet",
    "Telephone Ring",
    "Helicopter",
    "Applause",
    "Gunshot",
];

/// The GM name of a program number (0–127).
pub fn program_name(program: u8) -> &'static str {
    PROGRAMS[usize::from(program.min(127))]
}

/// The slot a new channel for a GM drum key starts on: the user's convention from
/// 2026-11-24 (keysounds.md §12.9). Saved maps override it. Keys the table doesn't name
/// go to Normal hitnormal ("ignore … for now").
pub fn drum_slot(key: u8) -> (SampleSet, Hitsound) {
    use Hitsound::{Clap, Finish, Normal as Hit, Whistle};
    use SampleSet::{Drum, Normal, Soft};
    match key {
        35 | 36 => (Normal, Hit),
        37..=40 => (Soft, Clap),
        49 | 57 | 52 | 55 => (Soft, Finish),
        42 | 44 | 46 | 51 | 53 | 59 | 80 | 81 => (Soft, Whistle),
        47 | 48 | 50 | 60 | 62 | 63 | 65 | 67 => (Drum, Clap),
        41 | 43 | 45 | 61 | 64 | 66 | 68 | 69 => (Drum, Finish),
        54 | 56 | 70 | 82 => (Drum, Whistle),
        75..=77 => (Drum, Hit),
        _ => (Normal, Hit),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drum_keys_follow_the_users_slot_table() {
        assert_eq!(drum_slot(36), (SampleSet::Normal, Hitsound::Normal));
        assert_eq!(drum_slot(38), (SampleSet::Soft, Hitsound::Clap));
        assert_eq!(drum_slot(39), (SampleSet::Soft, Hitsound::Clap));
        assert_eq!(drum_slot(49), (SampleSet::Soft, Hitsound::Finish));
        assert_eq!(drum_slot(42), (SampleSet::Soft, Hitsound::Whistle));
        assert_eq!(drum_slot(81), (SampleSet::Soft, Hitsound::Whistle));
        assert_eq!(drum_slot(48), (SampleSet::Drum, Hitsound::Clap));
        assert_eq!(drum_slot(41), (SampleSet::Drum, Hitsound::Finish));
        assert_eq!(drum_slot(82), (SampleSet::Drum, Hitsound::Whistle));
        assert_eq!(drum_slot(76), (SampleSet::Drum, Hitsound::Normal));
        assert_eq!(drum_slot(60), (SampleSet::Drum, Hitsound::Clap));
        assert_eq!(drum_slot(69), (SampleSet::Drum, Hitsound::Finish));
        for other in [27, 58, 71, 73, 78, 86, 100] {
            assert_eq!(drum_slot(other), (SampleSet::Normal, Hitsound::Normal));
        }
        assert_eq!(drum_name(39), Some("Hand Clap"));
        assert_eq!(program_name(0), "Acoustic Grand Piano");
        assert_eq!(program_name(127), "Gunshot");
    }
}
