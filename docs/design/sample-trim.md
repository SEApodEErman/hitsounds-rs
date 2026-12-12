# Design: Loaded samples lose their silence (§22)

Status: built. Decisions: [D-180](../decisions/tester-feedback-1-2.md).
Checklist: [roadmap/tester-feedback-1-2.md](../roadmap/tester-feedback-1-2.md).

## 22.1 What happens

A tester's library samples carried silence at the start (late hits in the editor) and
long silent tails (bigger files, a longer "rings" count in the preview). The export's
auto-fix (D-12) trimmed only the leading part, and only at export, so the editor
played a different sound from the one exported. Now the sound is trimmed **when it is
loaded into the project**:

- **A sample file put on a channel** (Browser, *Choose file…*, a drop from the file
  manager, *Add channel*): `Session::import_audio` copies it into `samples/` without its
  leading and trailing silence.
- **A kit key** (D-99): the copy made the first time a note needs it
  (`samples/kits/…`), and a note's cut (D-107, `samples/rendered/kits/…`), which is now
  cut from the trimmed sound, so a 125 ms note keeps 125 ms of sound.

**Silence** is any frame quieter than **-60 dB under the sound's own peak**
(`hs_audio::buffer::SILENCE_SHARE`, 0.001), the same share the export's auto-fix already
uses for leading silence. Judging against the sample's own peak means a quiet sample's
tail isn't cut early, and only what can't be heard is removed. A sound that is silent
throughout is left alone (it may be meant as a blank).

**What it is written as**, so the copy plays everywhere it did before:

| Source | Copy |
|---|---|
| Nothing to trim | The file itself, byte for byte, as before. |
| 16-bit WAV | A 16-bit PCM WAV, so *Same as source* (D-69) still exports what people expect (OQ-12). |
| Float or 24/32-bit WAV | A 32-bit float WAV: lossless. |
| OGG | Ogg Vorbis again (`encode_vorbis`), so *Same as source* (D-69) still writes OGG. |
| MP3 or FLAC sample | A 16-bit WAV, `name.wav`: a sample's copy is free to take a new name. |
| MP3 or FLAC kit key | The file as it is: a kit key's copy keeps the library file's name (it is its identity, D-106), so it can't become a WAV. |

Untouched: the library (never written to), **stems** (they must stay in step with the
song; they are not even decoded for it), **slider body samples** (`sliderslide` and
`sliderwhistle` loop, so their ends set the loop's length and phase, D-145), SoundFont renders (they start at note-on), copies already in a project (only new
loads are trimmed), and the export's auto-fix, which still runs on mixes.

## 22.1a Saying what was cut (D-189)

- **A toast names the cut**: loading a sample onto a channel says *Loaded kick.wav
  (trimmed 14 ms start, 120 ms tail)*; several files dropped at once say how many were
  trimmed. `Session::take_trimmed` hands the app the last load's cut, once.
- **Under 1 ms at both ends** is left alone: the file is copied as it is rather than
  encoded again (an OGG would lose quality for nothing anyone could hear).
- **Choose again without trimming…** in the channel's sample menu loads a sample
  whole, its silence kept (`Session::import_audio_whole`). It asks for the file again:
  a channel keeps only the project's copy, not where it came from, so there is nothing
  to reload by itself.
- **MP3 and FLAC kit keys** keep their names (D-106), so they can't become trimmed
  WAVs: loading such a kit adds *N keys are MP3 or FLAC, so they keep any silence they
  start with* to its toast.

## 22.2 Settled in planning

| Question | Answer |
|---|---|
| When? | **When a sample or a kit key is loaded into a channel, not at export** (user, 2026-12-12). |
| Threshold | *Claude's call:* **-60 dB under the sample's own peak**, both ends, the share the export's auto-fix already uses. |
| A setting? | *Claude's call:* **no.** It removes only inaudible audio, which the ranking criteria want gone (peak within 5 ms, no padding), so there's nothing to choose; the library keeps the original. |
| Formats | *Claude's call:* a 16-bit WAV stays 16-bit PCM and a float or 24/32-bit WAV becomes float WAV, OGG stays OGG, an MP3 or FLAC sample becomes WAV; an MP3 or FLAC kit key is copied as it is, since its copy must keep its name. |
| Existing projects | *Claude's call:* copies already made stay as they are; nothing is rewritten behind the user's back. |
