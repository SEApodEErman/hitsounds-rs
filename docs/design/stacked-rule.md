# Design: On shared hits (was *When stacked*) — a channel's rule under a higher channel (§20)

Status: built. Decisions: [D-178](../decisions/tester-feedback-1-2.md).
Checklist: [roadmap/tester-feedback-1-2.md](../roadmap/tester-feedback-1-2.md).

## 20.1 The problem

The hierarchy merge (D-09, findings §5) plays every channel at a moment as its own
hitsound, in the sample set of the highest channel of its kind. A tester's hi-hats on
Soft hitwhistle therefore became **whistles on every snare hit**: the hat sets the
whistle flag wherever it lands. With beatmap hitsounds on, the custom file sounds as
built; with them off, the player hears a skin whistle on every snare (D-125). The tester
wanted the hats absorbed into the kick or snare where those play, and a Drum hitwhistle
only where the hat is alone, so the map sounds right either way.

The user chose a **per-channel option** over a rule graph (2026-12-12).

## 20.2 The rule (D-178)

Each channel has **On shared hits** (named *When stacked* until D-186), in Channel settings under *Hitsound in osu!*:

| Choice | Where a higher channel plays too | Alone |
|---|---|---|
| **Keep** (default) | Today's hierarchy merge (D-09): it plays its own hitsound, in the set of the highest channel of its kind. | Its own slot |
| **Drop** | It is left out; the higher channels play without it. | Its own slot |
| **Mix in** | Its audio is mixed into the **highest channel's** sample, in that channel's slot. It sets no hitsound flag, so a player who ignores beatmap hitsounds doesn't hear it there. | Its own slot |

- **"Shares a moment with a higher channel"** means: at one hit (one object edge or
  custom tick in a difficulty, one moment on Base), a channel higher in the priority
  order also produces sound. A channel whose only sound is a note its kit lacks (D-99)
  doesn't count. The fallback (D-18) only plays at hits nothing else landed on, so it
  is never stacked.
- **The highest sounding channel** of the moment always plays its own slot. *Mix in*
  goes into that channel, not into the nearest higher one: with kick, snare and hat on
  one moment, the hat rides in the kick's hitnormal. It is the one sound every player
  hears there, and the rule never chains.
- A **mixed** sample keeps its level: the loudest sample of the moment still sets the
  greenline volume and the rest bake in at their share (D-14), so mixing costs custom
  indices the way any mix does, and the index count shows it.
- On a **custom slider tick** everything is one `slidertick` already (D-05); *Drop*
  still leaves the channel out there, and *Mix in* changes nothing.
- The rule is applied where every hit is packed (`hs_core::packing::package`), so the
  editor's preview, the Base preview, export, the base hitsound difficulty (D-95) and
  the merge warnings (D-125) all agree. A mixed channel takes no set of its own, so it
  is never a "Sets merged" issue.

## 20.3 In the editor

- Channel settings: a three-way switch (*Keep* / *Drop* / *Mix in*) with a line of help
  for the current choice that names the slot it plays alone (`drum-hitwhistle`). On
  *Mix in* a line under it gives the cost against *Keep*, as the volume curve's does:
  *+1 custom index (4 → 5)* (`Session::stacked_costs`, D-188). On the top channel the
  switch is disabled with a note that nothing sits above it (D-188).
- Lanes: a **dropped** hit gets a dark veil over its whole pad or note, as drawn at the
  current zoom; a **mixed** hit gets a cap along its pad's top in the colour of the
  channel it rides in, apart from the merge warning's amber bar under the pad (D-134). Hovering either says so
  (*Hat at 00:12.345 · mixed into Kick*). The marks show on Base and in difficulties.
- Undo: the rule is part of the channel's settings (`ChannelProps`), so a change is one
  undo step.

## 20.4 Settled in planning

| Question | Answer |
|---|---|
| A per-channel option, or a rule graph between channels? | **Per-channel option** (user, 2026-12-12). |
| The choices | **Keep** (the hierarchy merge), **Drop**, **Mix into the higher channel's sample** (user). On its own the channel plays its own slot (user). |
| Default | *Claude's call:* **Keep**, so existing projects export exactly as before. |
| Which higher channel does *Mix in* go into? | *Claude's call:* the **highest sounding** channel of the moment: its sound always plays, so the mix is heard by every player, and rules never chain. |
| Does a channel that makes no sound at the moment count as higher? | *Claude's call:* **no** (a note on a key the kit lacks). |
| Does it change custom index cost? | Yes, as any mix does; *Claude's call:* no separate warning, the index count already shows it. |
| Marks in the lanes? | *Claude's call:* **yes**, a veil for dropped hits and a cap in the host channel's colour for mixed ones, with a hover line. |
