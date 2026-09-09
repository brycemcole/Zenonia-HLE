# Native performance and input-responsiveness audit — 2026-09-07

Read-only static audit of `native-ios/NativeViewController.m` and the `native-port` Rust
engine. No code was modified by this audit; the only file it owns is this document.
No frame-time or FPS measurement was run, so this document contains no measured
frame-rate numbers. Every claim below is either a static code fact with a file and line
reference, or an explicitly labelled hypothesis with the test that would confirm it.

The parent has already replaced the per-frame integer-millisecond truncation at the
UIKit/engine boundary with a double remainder accumulator, so that defect is treated as
closed here and is described only where it affects what to measure next.

## Scope and target

Goal is precise, responsive gameplay on iPhone 17 Pro that exceeds the original
iPhone 4S build. Two separate quantities matter and are conflated easily:

- **Frame time** — how long one `tick:` plus its committed CoreAnimation transaction takes.
- **Input acceptance latency** — wall time from finger contact to the first nonzero
  movement or attack the simulation acts on.

The findings below are ordered by expected effect on the second quantity, because the
input path, not the draw path, contains the largest concrete defects.

## Native-incomplete gameplay versus HLE

This audit covers only the native Rust + UIKit port. It says nothing about the TouchHLE
path, which runs the original ARMv7 binary under interpretation and has an entirely
different cost model. Two boundaries matter when reading the findings:

- The native port's gameplay is an incomplete vertical slice. Movement, an attack timer,
  eight-way facing, map collision, script stepping, and placement rendering exist; full
  combat resolution, enemy AI, and the wider systems do not. Any performance headroom
  measured today is measured against a lighter simulation than the finished game.
- Because the slice is incomplete, absence of a bottleneck is not evidence of headroom.
  The per-frame costs identified below scale with placement count and entity count, both
  of which grow as the port is completed.

## Finding 1 — Movement uses cumulative pan translation, so there is no D-pad (highest priority)

`handlePan:` at [NativeViewController.m:1751](/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-ios/NativeViewController.m:1751)
feeds the engine `translationInView:` divided by `80.0 * scale`. That is displacement
accumulated since the gesture began, not a stick position. Four consequences follow
directly from the code:

1. **The drawn D-pad is decorative.** `gameDpadView` is a plain `UIImageView` positioned at
   logical `(14, 184, 116, 116)` in `viewDidLayoutSubviews`
   ([NativeViewController.m:963](/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-ios/NativeViewController.m:963))
   with no hit testing and no reference anywhere in `handlePan:` or `handleTap:`. A drag
   starting anywhere on screen moves the player, and a press on the D-pad art itself does
   nothing until the finger travels far enough to start the pan.
2. **Direction is relative to the touch-down point, not to the control.** Pressing "up" on
   the visible D-pad does not move north; dragging upward from an arbitrary origin does.
3. **The analog range collapses past 80 logical points.** `EngineInput::normalized`
   ([engine.rs:75](/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-port/src/engine.rs:75))
   divides by magnitude only when magnitude exceeds 1.0, so every drag beyond 80 points is
   clamped to full speed. Direction survives, proportional control does not.
4. **Reversing requires dragging back through the origin.** Because translation is
   cumulative and never re-centered, changing direction costs the full distance already
   travelled. At a 200-point drag, reversing takes 200 points of travel before the input
   vector even reaches zero.

A thumb resting on a fixed D-pad cannot produce correct input under this model. This is
the single largest gap against the original iPhone 4S control feel and it is a control
design defect rather than a frame-time defect.

### Minimal fix

Replace the cumulative translation with a position-relative vector computed against a
control origin, and drive it from raw touch handling rather than a pan recognizer
(see Finding 2). The vector should be `(touch - origin) / radius`, clamped to unit length,
recomputed on every touch move, and zeroed on touch up. Keep `EngineInput::normalized`
as the clamp so engine-side behaviour and its existing tests stay unchanged. The origin
should be the D-pad centre for a fixed pad, or the touch-down point for a floating pad;
the floating variant preserves current "drag anywhere" behaviour while fixing items 2, 3,
and 4.

## Finding 2 — `UIPanGestureRecognizer` adds recognition slop and delay before any input is delivered

The pan recognizer is created at
[NativeViewController.m:384](/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-ios/NativeViewController.m:384)
and is the only movement source. A pan recognizer does not enter `Began` until the touch
has moved past its internal slop threshold, so the first several points of finger travel
produce exactly zero engine input, and `handlePan:` is not called at all during that
window. Raw `touchesBegan:`/`touchesMoved:` handling delivers on the first touch event
instead, which is what the original game's direct touch handling did.

No `touchesBegan:`, `touchesMoved:`, `touchesEnded:`, or `touchesCancelled:` override
exists in this file — confirmed by search across all 1778 lines. Every input path goes
through a gesture recognizer.

### Minimal fix

Handle movement in `touchesBegan:`/`touchesMoved:`/`touchesEnded:`/`touchesCancelled:`
on the content view and delete the pan recognizer, or keep the recognizer only for
non-gameplay screens. This removes the slop threshold entirely and is a prerequisite for
the fixed-origin D-pad in Finding 1, since both need the touch position rather than an
accumulated translation.

## Finding 3 — A second finger corrupts the movement vector, so move-and-attack is unreliable

`self.panGesture.maximumNumberOfTouches` is never assigned — confirmed absent from the
file. It therefore keeps its default of unlimited touches, and `translationInView:`
reports the translation of the **centroid** of all touches the recognizer is tracking.
When a second thumb lands on the attack area while the first is still moving the player,
the centroid jumps to the midpoint of both fingers, which registers as a large
instantaneous translation change and therefore an abrupt movement direction and speed
change. Lifting the attack thumb produces a second jump back.

Attack itself is bound to `UITapGestureRecognizer` in `handleTap:`
([NativeViewController.m:1713](/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-ios/NativeViewController.m:1713)),
which returns early unless `gesture.state == UIGestureRecognizerStateEnded`. Attack
therefore fires on finger **release**, not on press, adding the entire human hold
duration to attack latency on top of the recognizer's own confirmation delay.

Whether the concurrent tap is recognized at all while the pan is active depends on
recognizer arbitration and is the one part of this finding I could not settle statically;
the centroid corruption does not depend on that question and holds either way. The test
in the next section distinguishes the two.

### Minimal fix

Set `maximumNumberOfTouches = 1` on the pan as an immediate one-line mitigation, then
move attack to a press-triggered hit test in `touchesBegan:` against the
`gameAttackView` rect, tracking movement and attack touches by `UITouch` identity so the
two never interact. Attack on press also removes the release-latency penalty.

## Finding 4 — Display link is capped to 60 Hz on a 120 Hz device

`CADisableMinimumFrameDuration` is absent from
[native-ios/Info.plist](/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-ios/Info.plist),
and `preferredFrameRateRange` is never set on the display link created at
[NativeViewController.m:391](/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-ios/NativeViewController.m:391).
Without the plist key, iOS caps `CADisplayLink` callbacks at 60 Hz on ProMotion hardware.
The iPhone 17 Pro's high-refresh capability is therefore unused, and each frame of input
latency costs 16.7 ms instead of 8.3 ms.

This bounds input responsiveness independently of every other finding: no input fix can
deliver a response faster than the next display-link callback.

### Minimal fix

Add `CADisableMinimumFrameDuration = true` to the native target's Info.plist and set
`displayLink.preferredFrameRateRange = CAFrameRateRangeMake(80, 120, 120)`. This must be
paired with the accumulator fix the parent has already landed, because a variable and
shorter frame interval makes any residual per-frame time truncation worse.

## Finding 5 — Two simulations run per frame and one of them is discarded

`tick:` calls both `z3_native_game_tick` and `z3_native_engine_tick`
([NativeViewController.m:1634](/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-ios/NativeViewController.m:1634)),
and `handlePan:` sends the same input to both via `z3_native_game_set_input` and engine
command 4. But `updateGameplayFrame` then overwrites the result:

```
if (haveEngine && self.engineMapLoaded) {
    snapshot.player_x = engineSnapshot.player_x;
    snapshot.player_y = engineSnapshot.player_y;
}
```

Whenever a map layout loads successfully, the entire `NativeGameState` position
integration at [lib.rs:99](/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-port/src/lib.rs:99)
is computed and thrown away. The cost is small in absolute terms, but it is pure waste on
every frame and it means two position models can silently disagree — a correctness risk as
much as a performance one, since the fallback path uses simple clamping while the engine
path uses real map collision.

### Minimal fix

Skip `z3_native_game_tick` and `z3_native_game_set_input` when `engineMapLoaded` is true,
keeping `NativeGameState` for save/load and HUD state only.

## Finding 6 — Per-frame CoreAnimation work that does not depend on the frame

All in `updateGameplayFrame`
([NativeViewController.m:1012](/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-ios/NativeViewController.m:1012)),
which runs on every display-link callback:

- **HUD layer properties are reassigned every frame.** `contentMode`, `clipsToBounds`,
  `cornerRadius`, `borderWidth`, and `borderColor` are set on `hudPortraitView` each
  frame. The `borderColor` line allocates a fresh `CGColor` per frame and dirties the
  layer. None of these values ever change. Move them to setup.
- **Sprite images are reassigned unconditionally.** The five `playerHeadView` through
  `playerEffectView` assignments happen every frame even when `actionFrame` is unchanged.
  Assigning `.image` marks layer contents dirty regardless of whether the value differs.
  Guard on a stored last-frame index.
- **Placement views have no culling and re-sort the layer tree.** The loop over
  `placementViews` sets a frame and a `layer.zPosition` for every placement on the map,
  including those far outside the 480×320 viewport. Assigning `zPosition` invalidates the
  superlayer's sublayer ordering, so the sort is redone every frame for the full set. Cost
  scales linearly with placement count, which grows as maps are completed. Set
  `zPosition` only when the anchor changes, and set `hidden` from a viewport rect test
  before computing the frame.

Each placement is also a separate `UIImageView` created in `rebuildPlacementViews`
([NativeViewController.m:1554](/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-ios/NativeViewController.m:1554))
with no view reuse. That is a structural ceiling on scene complexity but not a defect at
current scale.

## Finding 7 — Engine-side notes, low priority

- `Engine::tick` clamps to `ENGINE_TICK_CLAMP_MS = 100`
  ([engine.rs:683](/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-port/src/engine.rs:683)).
  With the accumulator now feeding it, confirm the clamp is never reached during normal
  play, since hitting it silently slows game time rather than dropping frames.
- `advance_player` advances at most one walk frame per tick: it tests
  `walk_phase_ms >= ENGINE_WALK_FRAME_PERIOD_MS` once, then applies `%=`. At 120 Hz with a
  40 ms period this is harmless, but the remainder is discarded rather than carried into a
  second advance, so a long frame loses animation phase.
- `advance_script` allocates a `Vec` for completions on every tick even when empty
  ([engine.rs:767](/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-port/src/engine.rs:767)).
  Trivial cost; worth noting only because it is on the per-frame path.
- Movement speed is the fixed constant `ENGINE_WALK_SPEED_PX_PER_S = 90.0`. Input
  magnitude below 1.0 does scale velocity, so restoring proportional control in Finding 1
  automatically restores variable walk speed with no engine change.

## Reproducible measurement plan

None of these have been run. They are written so the parent can execute them and get
numbers that are comparable across changes.

### A. Engine tick cost, offline and deterministic

Isolates Rust cost from UIKit cost. Runs on the host, no device needed.

```
cd /Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern
cargo test -p zenonia3_native_core --release -- --nocapture
```

For a cost number rather than a pass/fail, add a bench-style test that loads a real map
layout, then times a fixed 10,000-tick loop at 8 ms per tick with a constant input vector,
reporting nanoseconds per tick. Deterministic because
`identical_input_sequences_produce_identical_states`
([tests/engine.rs:129](/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-port/tests/engine.rs:129))
already establishes that the engine is reproducible for a fixed input sequence. Record the
per-tick nanoseconds before and after any engine change.

### B. Frame time on device, with signposts

Bracket `tick:` with `os_signpost` intervals under a dedicated
`OS_LOG_CATEGORY_POINTS_OF_INTEREST` log, one interval around the engine calls and one
around `updateGameplayFrame`, so the two costs separate cleanly. Then:

```
xcrun xctrace record --template 'Animation Hitches' \
  --device <iPhone-17-Pro-udid> \
  --launch -- <bundle-id> \
  --output /tmp/zenonia-frametime.trace
```

Report the hitch-time ratio and the signpost interval distribution, not an FPS figure.
Run the same fixed input scenario before and after each change. Verify separately that the
display link is actually running above 60 Hz after Finding 4 by logging
`displayLink.targetTimestamp - displayLink.timestamp`; if that stays near 16.7 ms, the
plist key did not take effect and every other measurement is invalid.

### C. Input acceptance latency

The quantity to measure is touch-down to first nonzero engine input, which no current
instrumentation captures.

1. Log an `os_signpost` event at the very start of `touchesBegan:` (once it exists) or in
   a temporary `touchesBegan:` override alongside the existing recognizers, and a second
   event at the first `z3_native_engine_command` call with nonzero magnitude.
2. The interval between them is the recognizer slop cost from Finding 2. Measure it with
   the current pan recognizer, then again after moving to raw touch handling. This is the
   headline number for the input work and it is measurable without a camera.
3. For end-to-end latency including display, record the device screen at 240 fps and count
   frames from finger contact to first character movement. Use this only as a cross-check
   on the signpost interval, since frame counting has roughly ±4 ms of quantization.

### D. Simultaneous move-and-attack, which settles Finding 3

Log the engine command stream — kind, x, y — for a scripted two-finger interaction: hold a
movement drag steady, then tap the attack area with a second finger without moving the
first. Two outcomes distinguish the cases. If command 4 arrives with changed x or y at the
moment the second finger lands, the pan centroid is corrupting movement as described. If
command 5 never arrives, the tap is additionally losing arbitration to the pan. Both are
fixed by the same change, but the log tells you whether one or two defects were present.

## Suggested order

1. Finding 4, the ProMotion plist key — one line, and it bounds everything else.
2. Findings 2 and 1 together — raw touch handling plus position-relative D-pad, since the
   second depends on the first. This is the substantive input work.
3. Finding 3 — attack on press, touch identity tracking, with `maximumNumberOfTouches = 1`
   as the immediate stopgap.
4. Finding 5, then Finding 6 — wasted simulation, then per-frame CoreAnimation churn.
5. Finding 7 — only if measurement B shows engine time is material.

Items 1 through 3 are input-latency work and are where the responsiveness gap against the
original iPhone 4S build actually lives. Items 4 through 6 are frame-time work and should
be justified by measurement A or B before being spent on.
