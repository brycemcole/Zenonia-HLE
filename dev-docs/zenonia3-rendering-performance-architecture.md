# Zenonia 3 Rendering and Performance Architecture

Status: implemented benchmark harness, rev69 portable fix and signed phone
delivery, and rev70 Simulator JIT ceiling validation

Last reviewed: 2026-08-03

Scope: Zenonia-specific touchHLE rendering and CPU work. The public release
target is macOS; modern-iPhone work is experimental and not distributed here.

## Executive summary

Zenonia 3 is not a native source port. The original 32-bit ARM game binary runs
inside touchHLE, which supplies replacement iPhone frameworks and forwards the
game's OpenGL ES 1.1 work to the host GPU.

The visible slowdown after selecting higher graphics is most likely caused
primarily by **additional guest CPU work**: more effects, sprites, legacy
RGB565 pixel blending, draw setup, and game logic must pass through the portable
ARM/IR interpreter. The host GPU already executes the final GLES work. The safe
presentation path also has a known secondary cost because forced composition
can copy each game frame from GPU to RAM and back to the GPU.

There is no separate touchHLE “High graphics” switch in the current iOS
launcher. The launcher uses the normal scale factor of 1, and Zenonia's
framebuffer remains nominally 480×320. Therefore, the reported setting is
Zenonia's own resolution/effects option stored in `option.sav`, not a Retina or
host-resolution multiplier. A controlled matched-file comparison established
that `option.sav[0x03]` is `0` for Low and `2` for High. The binary also
contains `getResolutionOption`, `isSlowDevice`, and effect-renderer names.

The practical target should be a stable **30 gameplay FPS** first. A 60 Hz
compositor cannot make a guest producing about 20 unique frames per second look
like true 60 FPS.

## 2026-08-12 build-level optimization pass

This pass changed only how the existing interpreter is compiled and dispatched.
No guest semantics, rendering path, or save handling was modified.

- Added a workspace `[profile.release]` with `lto = "fat"` and
  `codegen-units = 1`. The tree previously used Cargo defaults, so the
  interpreter was built as 16 independent codegen units with no cross-crate
  inlining. The `aarch64-apple-ios` `libtouchHLE.a` went from about 54.7 MB to
  about 27.0 MB, confirming LTO is active.
- Raised the `dynarmic_wrapper` C++ translation unit to `-O3` in release
  builds. `cc` defaults to `-O2`; `-O3` allows the fused native span helpers to
  inline into the dispatch loop.
- Rewrote `execute_native_block` in `portable_interpreter.cpp` from a
  twelve-arm `if`/`else if` chain into a `switch`, so the compiler can emit a
  jump table instead of a linear sequence of equality tests on the hottest loop
  in the runtime.

### Corrected assumption: thread QoS

A proposed change to raise the emulation thread's QoS class was investigated
and rejected as a no-op. SDL's `postFinishLaunch` in
`vendor/SDL/src/video/uikit/SDL_uikitappdelegate.m` calls `forward_main`
directly, so `SDL_main`, `Environment::run`, and the whole guest CPU loop
already execute on the application main thread, which iOS schedules at
user-interactive QoS. There is no separate emulation thread to promote.

### Verification status

`cargo rustc --release --target aarch64-apple-ios --lib --crate-type staticlib`
succeeds with `DEVELOPER_DIR` pointed at Xcode-beta and
`TOUCHHLE_BOOST_INCLUDE=/opt/homebrew/opt/boost/include`. Building the default
crate types additionally attempts a `cdylib` link that fails on
`_UIKit_GL_BindCurrentDrawable` and `___chkstk_darwin`; those resolve at final
app link, so build the staticlib explicitly.

These are compile-level and dispatch-level changes with a plausible but
**unmeasured** effect. No device FPS comparison has been run for this pass.
The next step is a matched High-mode calm-scene A/B against the existing
`saves/benchmarks/high-mode-calm-20260803/` fixture.

## 2026-08-03 implementation results

The initial optimization pass produced a recoverable benchmark and two
separately scoped runtime builds:

| Build | CPU path | Calm High-mode guest FPS | Compositor FPS | Result |
| --- | --- | ---: | ---: | --- |
| rev69 | Portable interpreter; phone-safe | about 21.0–22.8 | about 41–49 | Correct visible gameplay |
| rev70 | Dynarmic JIT; Simulator-only | about 26.8–27.4 | about 86–106 | Correct visible gameplay; installed in the test Simulator |

The JIT result is roughly 24–27% faster in the same stationary High-mode scene.
Because the compositor remains substantially ahead of the guest in both builds,
this confirms that host presentation/GPU capacity is not the primary steady
state ceiling. The game appears to approach its own roughly 27 FPS cadence once
guest ARM execution is accelerated.

Implemented in this pass:

- Added `dev-scripts/zenonia3-option-mode.py`, which validates the exact
  712-byte options format and creates non-overwriting Low/Medium/High copies.
- Confirmed quality/resolution byte `option.sav[0x03]`: Low is `0`, High is
  `2`; the generated matched pair differs at that byte only.
- Added unit coverage for bad size, prefix, and mode values.
- Preserved untouched recovery saves plus a visibly verified alive/stationary
  High-mode fixture under `saves/benchmarks/high-mode-calm-20260803/`.
- Fixed deferred touch releases so a quick native `TouchesUp` schedules a guest
  run-loop wake instead of remaining stranded at the queue head.
- Built and validated rev69 with the latest guarded Zenonia renderer HLE paths.
- Built rev70 in a separate `target-jit` tree and validated the existing
  Simulator-only Dynarmic JIT path without changing the phone-safe artifact.
- Preserved screenshots, logs, and pre-install live saves under
  `evidence/performance/high-mode-20260803/`.

### Experimental physical-device boundary

A normally signed iPhone build was produced with the portable interpreter and
without JIT or unsigned-executable-memory entitlements. In-place installation
and detached launch were verified without changing the preserved live save
files.

That evidence is intentionally narrower than a gameplay claim: build, signing,
installation, process launch, visible title/menu state, Continue, controls,
graphics-mode selection, save integrity, and sustained gameplay performance
are separate checks. The public Mac release does not include the experimental
iPhone launcher, a bundled game, signing material, device identifiers, personal
saves, or private validation artifacts.

Not enabled as delivery defaults:

- Direct EAGL presentation and removal of `--force-composition`. Earlier
  variants produced black/stale frames, while current measurements show
  composition is not the steady-state limiter.
- Range-aware interpreter invalidation, new superinstructions, or unprofiled
  game binary patches. These remain measured follow-up work because stale code
  pointers or altered effects would be correctness regressions.

## Architecture

```mermaid
flowchart TD
    A["Host app<br/>public Mac app or experimental iOS host"] --> B["SDL host window"]
    B --> C["touchHLE Environment + run loop"]

    I["UIKit touch overlay"] --> J["Bounded native touch queue"]
    J --> K["Viewport + rotation mapping"]
    K --> L["Zenonia 480×320 touch events"]
    L --> D

    C --> D["Original Zenonia 3 ARM32 binary"]
    D --> E["Dynarmic ARM decoder / IR translator"]
    E --> F{"Execution tier"}
    F -->|ordinary blocks| G["Portable IR interpreter<br/>required on normal iOS signing"]
    F -->|common IR patterns| H["Fused native C++ spans"]
    F -->|version-guarded hot loops| HLE["Zenonia RGB565 / font HLE loops"]
    G --> D
    H --> D
    HLE --> D

    D --> SVC["Guest system/framework calls"]
    SVC --> FW["touchHLE HLE frameworks<br/>Foundation, UIKit, OpenGLES, etc."]
    FW --> GL["Native GLES 1.1 driver"]
    GL --> RB["Zenonia renderbuffer<br/>nominally 480×320"]

    RB --> FC["Current safe path: forced composition"]
    FC --> READ["glReadPixels<br/>GPU → RAM"]
    READ --> CA["Core Animation layer bitmap"]
    CA --> TEX["Compositor texture/FBO<br/>RAM → GPU"]
    TEX --> PRESENT["Scale / rotate / letterbox / present"]
    PRESENT --> B

    RB -. "Experimental, not delivery-safe yet" .-> DIRECT["Direct EAGL presentation<br/>avoids RAM readback"]
    DIRECT -.-> PRESENT
```

### A frame in plain language

1. The original game executes ARM instructions until it calls an iPhone API or
   submits GLES work.
2. On iOS, normal signing does not permit touchHLE to allocate executable JIT
   memory, so `PortableInterpreter` executes Dynarmic IR.
3. Common IR sequences use C++ fused spans, and recognized Zenonia renderer
   loops can use guarded native equivalents. Everything else uses generic IR
   dispatch.
4. OpenGL ES calls are high-level emulated and forwarded to the native GLES
   implementation, so the host GPU already rasterizes the final geometry.
5. `--force-composition` deliberately disables fullscreen-layer direct
   presentation. The renderbuffer is read into RAM, represented as layer
   content, uploaded to the compositor texture, then presented through the SDL
   view.
6. UIKit receives physical input independently, maps it through the visible
   viewport/rotation into the game's 480×320 coordinates, and feeds it back to
   the guest.

## Code map

| Responsibility | Current implementation |
| --- | --- |
| Public Mac process launch | `src/bin.rs` |
| Experimental iOS process launch | Maintained outside the public Mac release |
| Per-app rendering options | `touchHLE_default_options.txt` |
| Guest call/timeslice execution | `src/environment.rs`, `src/cpu.rs` |
| iOS portable CPU vs optional Simulator JIT | `src/cpu/dynarmic_wrapper/lib.cpp` |
| IR cache, fused spans, profiling, Zenonia HLE loops | `src/cpu/dynarmic_wrapper/portable_interpreter.cpp` |
| Guest GLES call forwarding and scale factor | `src/frameworks/opengles/gles_guest.rs` |
| EAGL renderbuffer allocation and presentation | `src/frameworks/opengles/eagl.rs` |
| Fullscreen/direct-path eligibility | `src/frameworks/core_animation/ca_eagl_layer.rs` |
| Layer-tree rendering | `src/frameworks/core_animation/composition.rs` |
| Final textured-quad presentation | `src/gles/present.rs` |

## What is already optimized

The current implementation is substantially beyond a basic interpreter:

- Direct guest-memory access is enabled on the portable CPU unless explicitly
  disabled.
- Translated blocks are cached, the main cache reserves room in advance, and a
  16K-entry direct-mapped L1 avoids many hash-table lookups.
- Direct block links bypass repeated dispatch lookup.
- IR is prepared once rather than decoded on every execution.
- Several common register/arithmetic/load/store/NZCV sequences use fused native
  C++ spans with generic fallback.
- The guest-PC, opcode, cache, throughput, and hot-block profiling hooks already
  exist.
- The interpreter has guarded Zenonia-specific fast paths for font command
  streams, RLE scanning, byte thresholds, and multiple RGB565 blend variants.
- The measured level-transition alpha-add RGB565 loop has a native guarded
  replacement. Its former hot PC range disappeared from the post-change
  Simulator profile.

These are important constraints: new work should extend the measured tiering
strategy rather than replacing it with an unverified rewrite.

## Current bottlenecks and confidence

| Finding | Confidence | Meaning |
| --- | --- | --- |
| Guest CPU execution is the established gameplay ceiling | High | Prior bounded captures put about one host core in `Environment::run_call` → `DynarmicWrapper::run_or_step` → `PortableInterpreter::run`. |
| Higher Zenonia graphics likely increases guest effect/pixel work | Medium-high | The setting is game-owned, and the binary contains resolution/effect paths, but a matched low/high profile has not yet been captured. |
| Forced composition adds a real GPU-readback/upload cost | High from code | The path explicitly calls `glReadPixels`, copies into layer storage, and later uploads/presents it. |
| Forced composition is the primary high-graphics regression | Not proven | Existing results show guest FPS below compositor FPS, so presentation work must be timed before it is blamed. |
| The known level-transition alpha-add loop is still the current slowdown | Not proven | That loop was removed from the post-fix Simulator hot profile. High-effects gameplay may expose a different loop. |
| Increasing resolution through touchHLE caused the regression | Low | `scale_hack` defaults to 1; the iOS launcher does not request a larger internal framebuffer. |

## Improvement plan

### P0 — Establish a matched low/high graphics benchmark

Do this before changing runtime code.

1. Preserve the known playable artifact and save set.
2. At one reproducible enemy/effect-heavy field location, capture separate
   `option.sav` snapshots for Low and High. Change only the graphics setting.
3. Warm each run to the same state, then record at least five bounded 10–15
   second samples.
4. Record unique guest EAGL FPS, compositor FPS, process CPU, frame-time
   percentiles, and a host stack sample.
5. For one run per setting, enable guest-PC, IR-opcode, interpreter-throughput,
   and cache profiling. Do not compare instrumentation-heavy FPS to a clean
   release run.
6. Compare the two `option.sav` files byte-for-byte. This is the safe way to
   identify the graphics field; do not infer it from old save files that also
   contain timestamps and unrelated settings.
7. Repeat the winning candidate on the unlocked physical iPhone. Keep
   Simulator and phone results in separate rows.

Useful opt-in instrumentation already in the interpreter includes:

- `TOUCHHLE_GUEST_PC_PROFILE`
- `TOUCHHLE_IR_OPCODE_PROFILE`
- `TOUCHHLE_INTERPRETER_PERF`
- `TOUCHHLE_INTERPRETER_CACHE_PROFILE`
- `TOUCHHLE_AOT_PROFILE`

`TOUCHHLE_INTERPRETER_BLOCK_CAP` is a diagnostic yield control. It materially
reduces FPS and must not be present in benchmarks or delivery builds.

**Definition of done:** the same scene proves where the additional High-setting
milliseconds go: guest code, framework/GLES submission, readback/composition,
or more than one of those.

### P1 — Add a low-overhead frame-time budget

The existing FPS counters report rates but do not attribute the frame.
Add release-safe counters for:

- guest/timeslice execution;
- guest-to-host/framework calls;
- GLES submission;
- `glReadPixels`;
- layer composition/upload;
- final present/swap;
- translated-block misses and translation time during the frame.

Report aggregates every few seconds or on demand: count, mean, p50, p95, p99,
and maximum. Make output tolerant of closed stderr so diagnostics cannot abort
the game.

**Why first:** it prevents another GPU-versus-CPU guess and makes every later
optimization independently measurable.

### P1 — Profile High mode and extend guarded hot-loop HLE

Use the High-mode guest-PC histogram to find repeated renderer loops not covered
by the current fast paths. For each candidate:

1. Verify the guest instruction signature and calling/register contract.
2. Implement a bounded native equivalent.
3. Preserve registers, CPSR/FPSCR, memory-fault behavior, and guest tick
   accounting.
4. Keep the generic interpreter fallback and add an environment-variable
   disable switch for A/B testing.
5. Validate pixels or framebuffer hashes where possible, then visually inspect
   effects on Simulator and phone.

This is the highest-probability route when High mode exposes another tight
RGB565, alpha, particle, or sprite loop.

### P1 — Reduce portable-interpreter dispatch using measured superinstructions

Continue the existing fused-span approach, driven by High-mode opcode
sequences. Candidate work:

- fuse the most frequent load/arithmetic/store combinations not already
  covered;
- fuse condition/terminal patterns that still return frequently to generic
  dispatch;
- use a per-block specialized runner only after its hit rate and code-size
  tradeoff are measured;
- reduce branches in the native-span selection loop;
- preserve exact flags, unaligned-memory behavior, invalidation, and fallback.

Do not call the current C++ fused spans “AOT ARM64 code generation.” They are
specialized native helpers over cached IR. True generated native code on a
normally signed iPhone is constrained by executable-memory policy.

### P1 — Make code-cache invalidation range-aware

`PortableInterpreter::invalidate_cache_range` currently clears the entire
translated-block cache and L1 regardless of the requested address range. If
Zenonia invalidates a small range during room/effect loading, this can create a
translation storm on the critical path.

Measure invalidation frequency first. If it correlates with High-mode or room
hitches:

- index cached blocks by guest address range;
- invalidate only overlapping blocks;
- clear affected L1 entries;
- remove or repair direct-target pointers that referenced invalidated blocks;
- add self-modifying-code and stale-pointer tests.

This could improve both frame pacing and transition spikes, but correctness is
more important than retaining cache entries.

### P2 — Make the existing direct gameplay presentation path safe

The largest known presentation cost is forced composition:

```text
renderbuffer → glReadPixels → RAM layer bitmap → compositor upload → present
```

The desired gameplay path is:

```text
renderbuffer → GPU texture/copy → present
```

There is already an opt-in `--zenonia-native-fast-path` and game-frame readiness
logic, but delivery defaults retain `--force-composition` because previous
direct-path revisions produced black screens or stale menu frames.

To finish this safely:

1. Keep composition for splash/title/menu/native UIKit overlays.
2. Detect a stable gameplay handoff using explicit layer/controller state if
   available; content heuristics should be a fallback, not the only signal.
3. Switch only when the EAGL layer is truly the visible fullscreen source.
4. Restore composition when native overlays or dialogs reappear.
5. Test title, Options, Continue, save selection, gameplay, pause/dialogs, room
   transitions, background/foreground, rotation, and device lock/unlock.
6. Require visual proof on both Simulator and the unlocked physical phone.

Until that matrix passes, keep `--force-composition`. A faster black screen is
not an improvement.

### P2 — Stop recompositing unchanged guest frames

The compositor can run near 60 Hz while Zenonia supplies roughly 20 unique
frames per second. Add a dirty-generation counter to the EAGL/layer content and
skip expensive texture upload/composition when:

- no new guest renderbuffer has been presented;
- no UIKit/Core Animation layer changed;
- no animation or cursor update is due.

The display may still present at the system cadence, but it should reuse the
last completed texture. Measure this independently; it should reduce power and
host overhead even when guest FPS remains unchanged.

### P2 — Reuse direct-path presentation resources safely

The direct presenter currently creates and deletes a temporary FBO and texture
for each frame. The comment correctly warns that guest texture names can collide
with cached host names.

A safe improvement would put persistent presentation resources in a dedicated
host-owned context/namespace or attach them to a generation-tracked owner that
cannot collide with guest allocations. Reuse the texture with
`glCopyTexSubImage2D` when dimensions are unchanged, and recreate it only on
size/context changes.

This should be attempted only after frame attribution shows meaningful time in
direct presentation.

### P2 — Tune cache structures from real counters

The interpreter already has a 16K direct-mapped block L1, direct links, a
reserved main cache, and hit/miss/rehash counters. Use those counters in the
High workload before changing sizes.

Possible changes, only if supported by collision data:

- a small two-way L1 rather than direct-mapped;
- a better index mix for observed location hashes;
- reserving from measured peak unique blocks;
- retaining immutable translated blocks across safe scene boundaries;
- bounded background translation/prewarming that never mutates live guest CPU
  state and only publishes complete immutable blocks.

Avoid unconstrained prewarming: it can move a hitch, increase memory, and create
thread-safety problems without improving steady-state FPS.

### P3 — Build-level experiments

Run matched A/B builds for:

- thin LTO versus the default release profile;
- one codegen unit for the portable interpreter;
- target-specific compiler tuning where App Store/device compatibility permits;
- profile-guided optimization using a representative High-mode workload.

These are secondary multipliers. They cannot replace algorithmic removal of a
hot guest pixel loop.

### P3 — Game-content patches, only if runtime optimization plateaus

If High mode still exceeds the 33.3 ms frame budget after interpreter and
presentation work, consider an explicit compatibility preset between the
game's Low and High modes:

- limit effect/particle counts;
- reduce offscreen or fully transparent effect work;
- reduce expensive software-blended layers;
- retain high-resolution art while lowering effect density.

This requires careful binary/save reverse engineering and visible comparison.
It changes game behavior and should be opt-in, version-gated, and reversible.

## Things not to do

- Do not increase `scale_hack` while diagnosing High-mode slowness. Pixel count
  grows approximately with the square of the scale.
- Do not enable ultrawide rendering in baseline comparisons; it changes the
  rendered area and workload.
- Do not compare menu FPS with enemy-heavy gameplay FPS.
- Do not use the Simulator JIT result as proof of phone performance. It is a
  useful ceiling experiment only.
- Do not remove `--force-composition` from delivery merely because a process
  launches. Require live pixels through menus and gameplay on both targets.
- Do not benchmark with `TOUCHHLE_INTERPRETER_BLOCK_CAP`.
- Do not broadly reset this imported dirty checkout to recover a performance
  baseline. Preserve the last playable artifact and change one bounded item at
  a time.
- Do not claim a phone result from build, signing, install, or launch evidence.
  Phone gameplay and frame pacing require an unlocked-device run.

## Recommended order

```mermaid
flowchart LR
    A["Matched Low/High capture"] --> B{"Where did frame time grow?"}
    B -->|Guest PC / IR| C["Guarded renderer HLE<br/>+ measured fused spans"]
    B -->|Translation/cache| D["Range invalidation<br/>+ cache tuning"]
    B -->|Readback/composition| E["Dirty-frame gating<br/>+ safe phase-aware direct path"]
    B -->|Mixed| F["One change per layer<br/>repeat matched A/B"]
    C --> G["Simulator visual + performance validation"]
    D --> G
    E --> G
    F --> G
    G --> H["Unlocked phone gameplay validation"]
    H --> I{"Stable ≥30 FPS<br/>and correct pixels?"}
    I -->|No| A
    I -->|Yes| J["Preserve artifact and baseline"]
```

## Success criteria

A performance revision is acceptable when all of the following are true:

- the same High-graphics gameplay scene improves p95 frame time and unique
  guest FPS over the preserved baseline;
- title/menu/Continue/gameplay pixels remain correct;
- controls remain aligned and responsive;
- save hashes are preserved across in-place installation;
- no new crash, memory-growth, or transition regression appears;
- Simulator and physical-device results are reported separately;
- clean Release performance is measured without diagnostic throttles;
- each specialized fast path retains a tested fallback/disable route.
