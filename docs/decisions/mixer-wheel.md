# Decisions: Mixer faders turn with the wheel (D-195)

Index: [decisions.md](../decisions.md)

| ID | Decision |
|---|---|
| D-195 | **The wheel turns a mixer fader** (user, 2026-12-20, so levels can be fine-tuned without dragging; extends D-61, D-77). With the pointer over any fader in the Mixer (a channel strip, or Master, Music or Effects under *Listening*), each wheel notch moves it **1 %**, and **5 %** with Shift, as Shift+wheel takes bigger steps on the timeline (D-191). A touchpad's smooth scroll counts 40 points as a notch, as the timeline does; Ctrl and Alt turns are left alone. The fader swallows the scroll while the pointer is over it, so the dock doesn't scroll sideways under it. A run of notches is **one gesture** (D-47): it commits once the wheel has rested for 0.4 s or the pointer leaves, so a channel's turn is one undo step. A listening level is heard live while it turns, as a dragged one is (D-77). The rack's volume knob keeps the wheel for scrolling the channels. The hint bar names *Wheel / Shift+wheel: Change*. |
