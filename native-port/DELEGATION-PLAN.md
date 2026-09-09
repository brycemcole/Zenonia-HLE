> Historical planning document. For current status and portable contributor instructions, see [the public roadmap](../docs/NATIVE-ROADMAP.md).

# Zenonia 3 native restoration delegation plan

This plan converts the remaining native restoration into bounded tasks that can
be assigned to fast, inexpensive coding agents. It supersedes the task status in
`WORKSTREAM-PROMPTS.md`; that file remains useful as historical evidence, but
several of its tasks have since advanced substantially.

The target is a native iOS implementation that reads the recovered retail assets
and does not depend on touchHLE for gameplay. It is not complete when it merely
builds, launches, renders a selected map, or passes parser tests.

## Delegation contract

Every delegated agent must follow this contract.

1. Work only in `/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern`.
2. Run `git status --short` before editing. The checkout contains intentional
   dirty and untracked shared work. Never reset, clean, checkout, delete, revert,
   or broadly reformat files.
3. Read this document, `native-port/ROADMAP.md`, and the files named by the task.
4. Stay inside the task's ownership boundary. Do not edit integration files
   (`native-port/src/lib.rs`, `native-port/include/zenonia3_native_core.h`,
   `native-ios/NativeViewController.m`, or the Xcode project) unless the task
   explicitly owns them.
5. Treat binary addresses, byte layouts, real-asset tests, and observed runtime
   captures as evidence. Never rename an unknown field or invent behavior from a
   plausible guess.
6. Preserve unknown values losslessly. Unsupported behavior must fail explicitly
   or remain labelled unknown.
7. Do not add page-level docstrings or explanatory source comments. Put reverse-
   engineering evidence in `native-port/diagnostics/re/`.
8. Run `cargo fmt --check --manifest-path native-port/Cargo.toml` and
   `cargo test -p zenonia3_native_core` after Rust changes. A task may run focused
   tests while iterating, but the final handoff requires the complete native-core
   suite.
9. Use `DEVELOPER_DIR=/Applications/Xcode-beta.app/Contents/Developer` for Apple
   commands. The native scheme is `Zenonia3Native`, bundle ID
   `com.bryce.zenonia3native`, and named Simulator
   `43F5CCB5-8DC3-46C1-8CCF-EE8CEC9274F5`.
10. Do not install to a physical phone unless the task explicitly owns physical-
    device acceptance.
11. End with a handoff containing: evidence recovered, behavior implemented,
    exact files changed, tests and results, runtime captures, open unknowns, and
    the next task that can now start.

An agent that cannot establish semantics from evidence should leave a focused
diagnostic artifact and report the precise unknown. It must not fill the gap with
a synthetic gameplay rule.

## Current baseline

- `cargo test -p zenonia3_native_core` passes 114 tests.
- ZT1, GST/GXL, PZX, PZD, map layouts, command scripts, dialogue, and structural
  PZA/PZF parsing are present.
- All recovered command scripts parse without unknown opcodes.
- Boot, title, menu, New Game intro, selected-map rendering, basic movement,
  attack-effect presentation, and a small custom Continue state exist.
- `combat.rs`, `inventory.rs`, `quests.rs`, `map_navigation.rs`, and
  `animation_player.rs` are foundations, not a connected game.
- `map_navigation.rs` and `animation_player.rs` are compiled by their integration
  tests through `#[path]`; they are not exported by the main library.
- `NativeGameState` only contains screen, position, input, an attack timer, and
  world bounds. The save format is a 20-byte native demo record.
- UIKit pins armor, hand, and weapon to frame zero and advances dialogue on a
  demonstration timer.
- `.mpl` and `.ptc` semantics remain unresolved.

## Architecture and ownership

The native runtime should converge on these layers:

```text
Recovered retail assets
        |
        v
Format parsers and typed tables
        |
        v
Evidence-backed domain systems
  map | animation | script | items | quests | combat | skills
        |
        v
NativeEngine world state and deterministic tick
        |
        v
C FFI snapshot + command/event boundary
        |
        v
iOS renderer, input, audio, menus, lifecycle, persistence
```

Only the integration-owner tasks may change a downstream boundary. Foundation
tasks return Rust APIs and evidence but do not wire themselves into UIKit.

## Dependency graph

```text
Z3-00 baseline
  |-- Z3-01 MPL semantics ---------|
  |-- Z3-02 PTC semantics ---------|
  |-- Z3-03 animation semantics ---|
  |-- Z3-04 portal semantics ------|--> Z3-07 engine spine
  |-- Z3-05 table field recovery --|
  `-- Z3-06 script semantics ------|
                                      |-- Z3-08 map/world integration
                                      |-- Z3-09 animation/renderer integration
                                      |-- Z3-10 script/cutscene integration
                                      |-- Z3-11 combat/entity integration
                                      |-- Z3-12 inventory/equipment integration
                                      `-- Z3-13 quest/NPC/shop integration
                                               |
                                               v
                                      Z3-14 skills/progression
                                               |
                         Z3-15 audio  Z3-16 UI/menu  Z3-17 saves
                                  \       |       /
                                   Z3-18 parity campaign
                                            |
                                   Z3-19 physical-device release
```

Tasks Z3-01 through Z3-06 may run concurrently because they have disjoint source
ownership. Z3-07 is a merge gate and must run alone. Tasks Z3-08 through Z3-13
may overlap only when their stated files remain disjoint; changes to shared
engine types must be queued through the Z3-07 owner. Z3-18 and Z3-19 are serial
acceptance gates.

## Task Z3-00 — Freeze a reproducible baseline

**Suggested model:** cheapest available model.

**Goal:** make every later handoff comparable without altering runtime behavior.

**Owns:**

- `native-port/diagnostics/baseline/`
- A new read-only verification script under `native-port/dev-scripts/`

**Inputs:**

- `native-port/diagnostics/re/binary.sha256`
- `native-port/diagnostics/re/z3-armv7.nm`
- `native-port/diagnostics/re/z3-armv7.asm`
- `dev-scripts/verify-zenonia3-native-assets.sh`
- Current native-core tests

**Plan:**

1. Record current Git status, tool versions, payload path, binary hash, asset
   counts by extension, native test count, and native Xcode scheme names.
2. Add a non-mutating baseline verifier that checks required evidence and local
   recovered assets without embedding or copying copyrighted content.
3. Save machine-readable output containing the hashes and counts used by later
   tasks.
4. Do not update parsers or runtime code.

**Acceptance:** verifier exits nonzero for missing/mismatched evidence, succeeds
for the current checkout, and the 114-test baseline remains green.

**Handoff unlocks:** Z3-01 through Z3-06.

## Task Z3-01 — Recover `.mpl` semantics

**Suggested model:** inexpensive model with strong code search; escalate only the
final ambiguous disassembly slice if necessary.

**Goal:** parse all 214 MPL files and prove what the format controls.

**Owns:**

- New `native-port/src/mpl.rs`
- New `native-port/tests/mpl.rs`
- `native-port/diagnostics/re/mpl-*`

**Must not edit:** `lib.rs`, the C header, UIKit, map renderer, or existing map
tests.

**Evidence leads:** `CGsPzxResourceMgr::GetMPLFilePath` at `0x48e28`, MPL parser
symbols and strings in the recovered binary, `map/001.mpl`, and the existing map
draw/first-town evidence notes.

**Plan:**

1. Inventory all MPL sizes, header shapes, repeated record widths, and path
   families (`map`, `obj`, and other users).
2. Trace the actual loader, constructor, accessors, and draw-time call sites.
3. Document each proven field with address and instruction evidence.
4. Implement a bounds-checked parser that preserves every unresolved byte.
5. Test every MPL file, malformed/truncated inputs, and representative map/object
   files.
6. Determine whether MPL affects palette/tint, frame choice, animation metadata,
   or another resource role. Explicitly disprove the alternatives tested.

**Acceptance:** all 214 files parse or are explicitly classified by a proven
variant; byte coverage is reported; map rendering is not changed until a
consumer rule is proven.

**Handoff unlocks:** MPL consumption in Z3-08 or Z3-09.

## Task Z3-02 — Recover `.ptc` semantics

**Suggested model:** cheapest model capable of binary-layout analysis.

**Goal:** parse all 56 PTC files and determine their runtime role.

**Owns:**

- New `native-port/src/ptc.rs`
- New `native-port/tests/ptc.rs`
- `native-port/diagnostics/re/ptc-*`

**Must not edit:** integration files or particle rendering.

**Plan:**

1. Inventory file shapes and correlate PTC IDs with `XlsParticle`,
   `ptc/ptcimg.pzx`, scripts, and binary path strings.
2. Find the loader/parser and all consumers in the ARMv7 evidence.
3. Recover header, record, timing, texture/frame, transform, color, and lifecycle
   fields only where instructions establish them.
4. Implement a lossless parser with raw storage for unknown fields.
5. Add corpus and malformed-input tests.
6. Produce one decoded trace for a representative effect that Z3-09 or Z3-14 can
   consume later.

**Acceptance:** every PTC byte is parsed or retained, all 56 files pass corpus
tests, and the runtime role is supported by call-site evidence.

**Handoff unlocks:** particle/effect work in Z3-09 and Z3-14.

## Task Z3-03 — Complete animation semantics

**Suggested model:** fast general coding model.

**Goal:** convert the structural PZA/PZF work into an evidence-backed animation
contract for idle, movement, attacks, equipment layers, and directions.

**Owns:**

- `native-port/src/animation_player.rs`
- `native-port/tests/animation_player.rs`
- `native-port/diagnostics/re/animation-*`

**Must not edit:** `lib.rs`, header, UIKit, asset embedding scripts, or Xcode.

**Plan:**

1. Reconcile the duplicate PZA/PZF structures in `lib.rs` and
   `animation_player.rs` conceptually; do not move them during this task.
2. Trace `CMvObject::GetPzxFrame`, `CMvObject::GetAni`, the PZA/PZF accessors, and
   `XlsPCAction` consumers.
3. Establish action row mapping, direction selection, frame duration/cursor
   behavior, per-layer offsets, flags, and attack completion rules.
4. Test all 4 PZA and 19 PZF files and real idle/walk/attack sequences.
5. Emit a deterministic layer-frame snapshot structure suitable for FFI.
6. Record unresolved equipment-class or effect semantics without guessing.

**Acceptance:** a Rust test advances a synchronized head/armor/hand/weapon action
through multiple frames and directions using retail data; no layer is pinned to
frame zero by the model.

**Handoff unlocks:** Z3-09.

## Task Z3-04 — Recover portal and collision semantics

**Suggested model:** inexpensive search/reasoning model.

**Goal:** finish the evidence needed for collision, triggers, and map-to-map
transitions.

**Owns:**

- `native-port/src/map_navigation.rs`
- `native-port/tests/map_navigation.rs`
- `native-port/diagnostics/re/navigation-*`

**Must not edit:** `lib.rs`, renderer, UIKit, or existing map rendering.

**Plan:**

1. Trace `CMvMap` collision/attribute accessors and record-array consumers.
2. Preserve tile index, high-byte attribute, layer, and object records as
   separate concepts.
3. Prove the player footprint and blocking-mask behavior on representative field
   and room maps.
4. Identify portal trigger shape, destination map ID, destination coordinate,
   facing, and spawn behavior from code or cross-map data correlation.
5. Add deterministic movement and portal tests using real maps 001, 014, 015,
   150, and 156.
6. If destinations remain unproven, return an explicit `UnknownPortalReason`
   with the smallest missing evidence rather than inventing a mapping.

**Acceptance:** collision tests agree with evidence and at least one retail
portal round trip is proven. If no portal can be proven, the task is partial and
must not unlock transition integration.

**Handoff unlocks:** Z3-08.

## Task Z3-05 — Finish typed-table field recovery

**Suggested model:** cheapest model; this is primarily mechanical once evidence
addresses are supplied.

**Goal:** reduce unknown gameplay fields enough to implement stats, items,
skills, NPCs, drops, maps, and shops without guessed column meanings.

**Owns:**

- `native-port/dev-scripts/gen_tables.py`
- `native-port/dev-scripts/table_layouts.json`
- `native-port/dev-scripts/str_layouts.json`
- Generated `native-port/src/tables.rs`
- `native-port/tests/tables.rs`
- `native-port/diagnostics/re/table-fields-*`

**Plan:**

1. Count remaining `unknown_N` fields by table and prioritize `XlsPCNew`,
   `XlsPCStatUp`, `XlsItem`, `XlsSkill`, `XlsChar`, `XlsBoss`, `XlsNPC`,
   `XlsDropItem`, `XlsMap`, `XlsMix`, and `XlsSetItem`.
2. Search named loaders/accessors and trace exact offsets.
3. Rename only fields backed by binary addresses; retain all other names.
4. Regenerate rather than hand-edit repetitive table code.
5. Add retail spot checks and a generated-file-cleanliness check.

**Acceptance:** a field-evidence ledger maps every new name to an address and
offset; generation is reproducible; native tests remain green. Completion does
not require eliminating legitimately unknown columns.

**Handoff unlocks:** Z3-11 through Z3-14.

## Task Z3-06 — Recover script side effects and host contracts

**Suggested model:** fast general model.

**Goal:** turn the fully parsed opcode stream into a precise host API rather than
a timed event demonstration.

**Owns:**

- `native-port/src/script.rs`
- `native-port/tests/script.rs`
- `native-port/SCRIPT-VM.md`
- `native-port/diagnostics/script-opcode-report.md`
- New `native-port/diagnostics/re/script-host-*`

**Must not edit:** `lib.rs`, header, UIKit, quests, or gameplay state.

**Plan:**

1. Start from the existing complete opcode inventory; do not redo format
   discovery.
2. Trace side effects for actor movement, map changes, flags, branches, quest
   state, dialogue blocking, choices, fades, waits, sound, and spawning.
3. Split decoded operands from semantic host commands.
4. Make waits and blocking operations resumable and deterministic.
5. Preserve unsupported effects as typed events with raw operands.
6. Test representative map, quest, call, and common scripts plus a branching
   synthetic fixture.

**Acceptance:** a deterministic host transcript proves branching, blocking,
dialogue, movement, flag mutation, quest mutation, and audio requests where
supported. Every opcode remains parseable and no event is silently discarded.

**Handoff unlocks:** Z3-10 and Z3-13.

## Task Z3-07 — Build the native engine spine

**Suggested model:** strongest affordable coding model. Run alone.

**Goal:** replace the demo `NativeGameState` architecture with an extensible,
deterministic engine boundary while preserving current visible behavior.

**Owns:**

- New `native-port/src/engine.rs` and engine tests
- `native-port/src/lib.rs`
- `native-port/include/zenonia3_native_core.h`
- FFI contract tests

**Must not edit:** UIKit rendering beyond compilation-required signature changes.

**Plan:**

1. Export the accepted foundation modules and eliminate duplicate public parser
   ownership without breaking existing callers.
2. Define `NativeEngine` with explicit screen, clock, input, world, player,
   entity, script, event, and persistence-facing state.
3. Use stable IDs/handles across FFI; never expose Rust-owned references.
4. Separate immutable asset/catalog data from mutable session state.
5. Define commands into the engine and snapshots/events out of it.
6. Keep tick deterministic and bounded; no UIKit or wall-clock dependencies in
   Rust.
7. Preserve existing title/menu/new-game/movement/save FFI until downstream tasks
   migrate it.

**Acceptance:** old behavior passes, new engine contract tests cover creation,
input, deterministic ticks, events, invalid handles, and teardown, and the C
header is usable from Objective-C without Rust layout assumptions.

**Handoff unlocks:** Z3-08 through Z3-13.

## Task Z3-08 — Integrate maps, collision, portals, and world transitions

**Suggested model:** fast coding model.

**Goal:** make movement obey retail maps and transition between proven portals.

**Owns:**

- New `native-port/src/world.rs` and tests
- Engine map-related types and FFI functions assigned by Z3-07
- Map-loading portions of UIKit only after the Rust contract is green

**Dependencies:** Z3-01 where MPL is relevant, Z3-04, Z3-07.

**Plan:** load maps through typed assets, construct collision footprints, apply
movement through navigation, emit collision and portal events, load the target
map, position the player at the proven spawn, and expose camera/world bounds.
Keep rendering selection separate from collision semantics.

**Acceptance:** an automated real-asset scenario crosses at least one proven
portal and returns, blocked movement cannot penetrate walls, and a Simulator
capture demonstrates the same behavior with touch input.

## Task Z3-09 — Integrate animation and the native scene renderer

**Suggested model:** fast model with UIKit/Core Animation experience.

**Goal:** replace hardcoded sprite frames and flat image composition with a
snapshot-driven scene.

**Owns:**

- Engine animation snapshot integration
- Sprite/scene portions of `native-ios/NativeViewController.m`, or new focused
  renderer classes added under `native-ios/`
- Animation-related FFI

**Dependencies:** Z3-02 for particles where available, Z3-03, Z3-07, Z3-08.

**Plan:** consume one synchronized action cursor, select all equipment layers,
apply proven offsets/facing, Y-sort actors and objects between map layers, render
effects/particles, and bind camera placement to world snapshots. Preserve nearest-
neighbor pixel presentation.

**Acceptance:** idle, movement in every proven direction, and attack show aligned
multi-frame layers; at least one NPC/enemy placeholder driven by engine data is
Y-sorted correctly; golden captures have documented references and diffs.

## Task Z3-10 — Integrate scripts and cutscenes

**Suggested model:** fast general coding model.

**Goal:** execute scripts against the engine instead of rotating demonstration
dialogue on timers.

**Owns:**

- New `native-port/src/script_host.rs` and tests
- Engine script events/commands
- Dialogue/cutscene portions of UIKit

**Dependencies:** Z3-06 through Z3-09.

**Plan:** implement host operations for dialogue, waits, actor motion, fades,
camera, flags, choices, quest hooks, map requests, spawning, and audio events.
Input must dismiss/advance only when the VM is blocked on the corresponding
operation. Remove internal event counters from normal player-facing UI.

**Acceptance:** retail New Game intro and one map/NPC dialogue execute from script
state, pause at the right player interactions, mutate verified flags, and resume
after relaunch when appropriate.

## Task Z3-11 — Integrate entities and combat

**Suggested model:** strong inexpensive coding model.

**Goal:** implement the first complete combat loop from retail data.

**Owns:**

- `native-port/src/combat.rs`
- New `native-port/src/entities.rs`
- Combat/entity tests
- Engine combat events assigned by Z3-07

**Dependencies:** Z3-05, Z3-07 through Z3-09.

**Plan:** load character definitions, spawn entities, implement action states,
targeting, AI movement, hit windows, hitboxes, damage, SP/HP, knockback, death,
and deterministic drops/XP using proven formulas. Keep randomness seedable.

**Acceptance:** a real-table test and Simulator scenario show enemy spawn,
approach, player attack, damage, death, reward event, and player damage/death.
Every formula cites evidence or remains explicitly provisional and gated.

## Task Z3-12 — Integrate items, inventory, and equipment

**Suggested model:** cheapest general coding model.

**Goal:** turn the inventory foundation into persistent player-facing behavior.

**Owns:**

- `native-port/src/inventory.rs`
- New equipment/item-use module and tests
- Inventory/equipment engine commands and snapshots

**Dependencies:** Z3-05, Z3-07, Z3-11.

**Plan:** implement slots, stacks, capacity, acquisition/removal, equipment slots,
requirements, derived stats, consumables, and drop pickup from real tables.
Preserve unknown item effects as unavailable rather than fabricating them.

**Acceptance:** a deterministic test picks up a retail item, stacks it, equips or
uses it, changes proven stats, persists it, and restores it without loss.

## Task Z3-13 — Integrate quests, NPCs, dialogue, and shops

**Suggested model:** fast general coding model.

**Goal:** make the first complete town-to-quest-to-reward loop.

**Owns:**

- `native-port/src/quests.rs`
- New NPC/shop modules and tests
- Related engine commands, snapshots, and script-host adapters

**Dependencies:** Z3-05 through Z3-12.

**Plan:** spawn NPCs from map/table evidence, establish interaction distance and
facing, run dialogue/scripts, accept quests, update conditions from combat/item
events, transition ready/completed states, deliver proven rewards, and implement
buy/sell behavior with verified price rules.

**Acceptance:** one retail quest can be accepted from an NPC, progressed through
real gameplay, returned, rewarded, and observed as completed after relaunch. One
shop supports a verified buy and sell transaction.

## Task Z3-14 — Integrate skills, projectiles, status effects, and progression

**Suggested model:** stronger fast model.

**Goal:** complete the player combat/progression systems required beyond basic
attacks.

**Owns:**

- New focused skill, projectile, status, and player-progression modules/tests
- Related engine state and events

**Dependencies:** Z3-02, Z3-05, Z3-11 through Z3-13.

**Plan:** recover and implement skill costs/cooldowns, targeting, projectile
motion/collision, status lifetimes, level/XP/stat growth, skill acquisition, and
effect rendering requests. Keep RNG deterministic and formulas evidence-labelled.

**Acceptance:** at least one melee skill and one projectile skill execute from
retail definitions, spend resources, apply proven damage/status behavior, award
XP, level the player, and survive save/restore.

## Task Z3-15 — Add native audio

**Suggested model:** cheap model with AVFoundation experience.

**Goal:** implement music and sound without placing audio policy in Rust.

**Owns:**

- New focused audio controller under `native-ios/`
- Audio event consumption from the established engine contract
- Audio tests that do not require speakers

**Dependencies:** Z3-07 and audio events from Z3-10/Z3-14.

**Plan:** inventory MP3/CAF uses, map engine sound/music events to bundled assets,
support looping/crossfade/stop/volume, handle interruptions/backgrounding, and
prevent duplicate playback after scene changes.

**Acceptance:** boot/title/gameplay music transitions and representative UI,
attack, dialogue, and quest sounds are observed; background/foreground does not
double-play or leak players.

## Task Z3-16 — Complete player-facing UI and menus

**Suggested model:** fast UIKit model.

**Goal:** replace debug/demo presentation with the usable retail game flow.

**Owns:**

- Menu/HUD/controller code under `native-ios/`
- UI assets and engine UI command bindings

**Dependencies:** Z3-09 through Z3-15.

**Plan:** implement title/Continue/New Game, save-slot presentation, HUD, pause,
inventory, equipment, skills, quests, shops, dialogue choices, settings, game
over, and appropriate touch hit regions. Use retail assets and preserve the
480x320 logical coordinate system across device aspect ratios.

**Acceptance:** every implemented gameplay system is reachable through touch UI;
no normal screen displays automation flags, parser counters, or debug labels;
screen-by-screen Simulator captures are attached.

## Task Z3-17 — Replace the demo save with versioned game persistence

**Suggested model:** cheap careful coding model.

**Goal:** persist the complete native engine safely and support Continue.

**Owns:**

- New save module and migration tests
- Engine persistence API
- iOS atomic file/key management

**Dependencies:** state schemas from Z3-08 through Z3-16.

**Plan:** define a versioned format containing world/map/spawn, player stats,
inventory/equipment, skills, quests, flags, entities that require persistence,
settings, and script/cutscene checkpoints. Use atomic writes, checksums, backup,
corruption handling, and explicit migrations. Investigate original-save import
separately and do not claim compatibility without fixtures.

**Acceptance:** save/relaunch/Continue restores every implemented subsystem;
truncation, corruption, older schema, and interrupted-write tests pass. The
20-byte demo format is migrated or rejected explicitly.

## Task Z3-18 — Run the parity and completeness campaign

**Suggested model:** cheapest model for automation plus a stronger reviewer for
visual discrepancies.

**Goal:** find integration failures across the whole playable flow and prevent
isolated green tests from being mistaken for completion.

**Owns:**

- New `native-port/acceptance/` fixtures, scripts, manifests, and reports
- No gameplay fixes; route defects back to the owning task

**Dependencies:** Z3-08 through Z3-17.

**Plan:** create deterministic scripted sequences and compare the compatibility
runtime with the native runtime for boot, menu, intro, tutorial, field movement,
collision, portal, combat, loot, inventory/equipment, skill, NPC, quest, shop,
audio state, save, relaunch, and Continue. Capture source/runtime/build/device
identity with every artifact.

**Acceptance:** one continuous sequence passes without automation-only shortcuts;
all discrepancies are either fixed by their owner or recorded with provenance and
severity. Build, install, launch, interaction, visual, audio, and persistence
proof are separate checklist items.

## Task Z3-19 — Physical-device and release acceptance

**Suggested model:** careful agent with Xcode/device experience; not the first
place to save model cost.

**Goal:** prove the native build on the exact authorized physical device without
confusing Simulator or compatibility-host evidence with delivery.

**Owns:** release configuration, device-only fixes, and final evidence report.

**Dependencies:** Z3-18 must be green. Requires explicit authorization for the
named phone and whether install should launch.

**Plan:** enumerate the device and OS, verify signing, build the `Zenonia3Native`
scheme, install, optionally launch according to instruction, exercise controls,
audio, lifecycle, saves, and sustained gameplay, then record exact identifiers.
Retain the portable/phone-safe execution path; Simulator JIT evidence is not
physical-device evidence.

**Acceptance:** signed build, install, launch if authorized, visible gameplay,
input, audio, background/foreground, save/Continue, and a sustained-play smoke
test all pass on the exact named phone.

## Recommended cheap-agent waves

### Wave 1: six parallel foundations

Assign Z3-01 through Z3-06 independently after Z3-00. These tasks are deliberately
isolated. Review each handoff before accepting it; a parser that merely accepts
all inputs without proving byte boundaries is not complete.

### Wave 2: one integration owner

Run Z3-07 alone. This is the architectural choke point. Using multiple agents on
`lib.rs`, the C header, and engine types simultaneously will cost more in merge
repair than it saves.

### Wave 3: vertical systems

Start Z3-08, then Z3-09 and Z3-10. Begin Z3-11 and Z3-12 once engine/world types
stabilize. Start Z3-13 after script, combat, and inventory events exist. Run
Z3-14 after those contracts settle.

### Wave 4: product shell

Z3-15 and focused portions of Z3-16 may overlap. Z3-17 should finalize only after
all persisted state types exist.

### Wave 5: acceptance

Z3-18 owns integrated Simulator/parity proof. Z3-19 owns physical-device proof.
Neither task should quietly repair gameplay; route failures back to the owning
system so regression tests live in the correct layer.

## Copy-paste assignment template

Use this short instruction when delegating a task:

> Execute task `Z3-XX` from
> `/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern/native-port/DELEGATION-PLAN.md`.
> Follow the delegation contract exactly. You are not alone in the checkout;
> preserve all existing dirty/untracked work and do not edit outside the task's
> ownership boundary. Do not stop at a report when the task requires code, tests,
> or runtime evidence. If semantics are unproven, preserve the unknown and return
> a focused evidence artifact instead of guessing. Complete the stated handoff.

## Coordinator acceptance checklist

Before merging or starting a dependent task, verify:

- The agent stayed within owned files.
- `git diff --check` passes for its patch.
- Native-core format and tests pass.
- Tests use retail assets where required, not synthetic-only fixtures.
- Every semantic claim has an address, layout, data correlation, or runtime diff.
- Unknown behavior remains explicit and lossless.
- New Rust is exported only by the integration owner.
- New FFI has invalid-input, sizing, ownership, and teardown tests.
- A build is not described as install, launch, interaction, or visual proof.
- Simulator evidence is not described as physical-device evidence.
- The downstream task's prerequisites are actually satisfied.

## What to revisit after the first playable vertical slice

The engine/FFI boundary, renderer technology, save compatibility target, and
degree of exact behavioral parity should be reassessed after the first complete
town/quest/combat/save loop. Until then, favor deterministic, evidence-backed
behavior and narrow interfaces over premature optimization or a wholesale UIKit
to Metal rewrite.

## Handoff log

### 2026-08-27 - Z3-07 native engine spine, success

- Evidence: cargo check clean; cargo fmt --check clean; cargo test passes 140
  tests including 18 new engine contract tests; all 15 z3_native_engine_*
  symbols present in the built static library; Xcode-beta Zenonia3Native scheme
  build succeeded; app installed and launched on Simulator
  43F5CCB5-8DC3-46C1-8CCF-EE8CEC9274F5 (PID 64785) with live gameplay, HUD,
  player animation, and advancing script dialogue.
- Implemented: new native-port/src/engine.rs with NativeEngine (deterministic
  ms tick with 100 ms clamp, command boundary EngineCommand/EngineCommandFfi,
  event queue EngineEvent/EngineEventRecord with 1024-entry bound,
  generation-checked EntityStore bounded at 256, versioned Z3NE save/restore,
  retail map loading through MapNavigationMap with collision-stepped movement,
  script loading/advancing); exported map_navigation and animation_player from
  lib.rs per the plan; 15 FFI entry points; C header additions
  z3_native_engine_snapshot_t, z3_native_engine_event_t, and 13 functions.
- Files changed: native-port/src/engine.rs (new), native-port/tests/engine.rs
  (new), native-port/src/lib.rs (module exports, imports, FFI),
  native-port/include/zenonia3_native_core.h (engine declarations),
  native-port/DELEGATION-PLAN.md (this log),
  native-port/diagnostics/engine-z3-07-title-proof.png and
  native-port/diagnostics/engine-z3-07-dialogue-advance-proof.png (runtime
  captures). map_navigation.rs and script.rs derives were left unchanged;
  EngineError compares error variants by display string instead of requiring
  foreign derives.
- Preserved: existing z3_native_game_* FFI behavior untouched; UIKit view
  controller unchanged and still compiling against the updated header; the
  whole native-port/ directory remains intentionally untracked shared work.
- Behavior parity: engine mirrors NativeGameState movement/bounds/attack timing
  (90 px/s, 12 px margin, 600 ms attack) and adds map-collision stepping,
  motion/direction events, animation cursors, entity handles, script
  advancement, and versioned saves.
- Open work for Z3-08: portal transition encoding remains unproven
  (UnknownPortalReason), so map-to-map transitions still need evidence before
  wiring; engine map spawn placement is not yet driven by retail portal data.
- Next: Z3-08 world integration can start against the new NativeEngine
  contract; UIKit migration from z3_native_game_* to z3_native_engine_* is
  deferred to the Z3-09/Z3-10 renderer and cutscene tasks so this handoff does
  not change visible behavior.

### 2026-08-27 portal survey (Z3-04 continuation), partial by design

- Added `native-port/src/bin/portal_survey.rs` and evidence note
  `native-port/diagnostics/re/navigation-attribute-semantics-20260827.md`.
- Proved the ARMv7 attribute predicate family: WATER `0x46d90`, LADDER
  `0x46da8`, KNOCKBOUND `0x46dc4`, ICE `0x46ddc`, OCCUPY `0x46df4`
  (`0x40` OR bit7), UPSTAIR_BRIDGE `0x46e04`, UPSTAIR_DOOR `0x88adc`
  (`0x20` and not bit2), MOVABLE `0x46e1c`, MOVABLE_BRIDGE `0x46e58`,
  MOVABLE_DOOR `0x46e9c`, MOVABLE_UPSTAIR `0x691cc`, FOOT `0x97354`.
  Existing Rust `occupied_attribute`, `ice_attribute`, and door/bridge
  predicates are equivalent to the recovered helpers; no runtime change.
- Corpus survey: 219 maps parse; 17,127 cells carry the `0x20` stair/door
  family across 49 maps; only 14 of those maps have any
  `script/map/%03d_%03d` event file and every such file starts with
  `set_sequence`/`wait`. Map records and map scripts do not encode
  portal destinations.
- `CMvMap::IsUsePortalMap` (`0x6ec58`) gates portal use by XlsMap role in
  `{0x3, 0x4, 0x5}` and returns a bool with no destination.
- Conclusion: the destination table lives outside map data and map scripts;
  remaining candidates are `XlsWorldMap` columns (all still unknown_N), the
  world-map node linkage near `0x8cc50`, or a player interaction path outside
  exported `CMvMap` symbols. Nothing reached proof, so `UnknownPortalReason`
  handling stays and no guessed mapping shipped.
- Suite state: `cargo fmt --check` clean, 140/140 native-core tests pass.
  Z3-04 remains partial; Z3-08 portal wiring stays blocked on destination
  evidence.

### 2026-08-27 - Z3-08 first slice: engine wired into UIKit, success

- The engine spine built earlier existed but nothing called it. This change
  makes `NativeEngine` an actual participant in the running app.
- UIKit now creates/destroys `z3_native_engine`, loads the current retail map
  layout into it via `z3_native_engine_load_map`, forwards pan/attack/input as
  engine commands, ticks it in milliseconds each frame, and drains its event
  queue.
- Rendering reads the engine snapshot: when a retail map is loaded the player
  position comes from collision-stepped engine movement, and the sprite frame
  comes from `motion_frame` instead of a fixed 0.12 s timer.
- The legacy `z3_native_game_*` path is retained as the fallback when a map
  layout is unavailable, so no visible behavior regressed.
- New tests (142 total, was 140):
  `retail_map_collision_changes_movement_versus_open_world` proves map 001
  collision stops the player earlier than an open world and never leaves the
  footprint; `walking_advances_animation_frames_from_retail_counts` proves the
  walk cursor advances through multiple frames bounded by the retail row.
- Evidence: `cargo fmt --check` clean, 142/142 native-core tests pass,
  Xcode-beta `Zenonia3Native` build succeeded, installed and launched on
  Simulator `43F5CCB5-8DC3-46C1-8CCF-EE8CEC9274F5` (PID 78864) with boot,
  intro, dialogue, and gameplay rendering verified by screenshot.
- Still open: portal transitions (Z3-04 destination encoding unproven), so
  map-to-map movement is not yet wired; equipment layers still share one
  action cursor; combat/inventory/quests remain foundations.

### 2026-08-27 - Spawn placement fix (player was floating in scenery)

- Symptom: the player rendered mid-air over sky/mountain scenery instead of
  standing on ground.
- Root cause 1: the demo spawn (240,160) is a hardcoded guess. On map 001 the
  walkable region is a small island spanning cell rows 13-27 only; rows 0-12
  are fully blocked background scenery, so (240,160) sits in blocked terrain.
  Verified with the new `map_probe` and `spawn_preview` tools, which print the
  occupancy grid and per-row traversable counts from the retail footprint.
- Fix: `NativeEngine` now snaps the player to the nearest traversable cell
  centre that satisfies the 12 px collision radius, both on `load_map` and on
  `StartNewGame` (UIKit issues StartNewGame after the map load, which
  previously reset the position back to the hardcoded default).
- Root cause 2: the Xcode cargo build phase silently failed because
  `xcrun --show-sdk-path --sdk iphonesimulator` needs `DEVELOPER_DIR`; the
  simulator static library was stale by 90+ minutes, so app runs kept using
  old Rust code even though `cargo test` was green. Rebuild the ios-sim
  target explicitly with `DEVELOPER_DIR` set when verifying runtime behavior.
- Evidence: engine now reports spawn (424,312) = cell (26,19) for map 001,
  inside the walkable band; Simulator screenshot shows the character standing
  on the grass plateau with correct cliff edges instead of floating.
- New test `loading_a_retail_map_spawns_the_player_on_walkable_ground` covers
  maps 001/014/015/150/156: spawn must be occupiable and must not raise a
  collision event on the first tick. 143/143 native-core tests pass.
- Still unproven: this is a nearest-walkable heuristic, not the retail spawn.
  The authentic start position likely comes from the same unresolved table as
  portal destinations (Z3-04), so this remains labelled a placement heuristic.

### 2026-08-27 - Authentic retail spawn recovered from map scripts

- The nearest-walkable heuristic is superseded. The real starting position is
  encoded in the retail map event scripts, not in map records or XlsMap.
- Evidence: `script/map/001_001.zt1` decodes to 14 commands ending with
  `select_actor(1)` then `move_actor(34, 17, 2)` and `set_actor_visible(1)`.
  Actor 1 is the player. This pattern holds across 20 maps / 24 placements,
  with facing values constrained to 0..3 (four cardinal directions).
- Implemented `ScriptProgram::actor_placements()` and `player_spawn()` in
  `script.rs` (opcode 27 select_actor, opcode 31 move_actor), plus
  `NativeEngine::set_scripted_spawn` / `load_map_script_spawn`. A scripted
  spawn is authoritative and survives `StartNewGame`; the nearest-walkable
  snap remains only as the fallback for maps without a placement command.
- Spawn cell (34,17) has attribute 0x00 (unblocked). Note the 12 px collision
  radius is stricter than retail: the circle clips a diagonal blocked cell at
  (35,16), so spawn validation checks the cell attribute rather than full
  radius clearance. The retail footprint radius is still unproven.
- Build phase now embeds all 63 `script/map/*.zt1` files as
  `script_map_NNN_MMM.zt1`; UIKit picks the lowest-numbered event script for
  the current map and applies its player placement.
- New tests: `map_script_supplies_the_authentic_retail_spawn` (asserts exact
  cell 34,17), `scripted_spawn_survives_start_new_game_and_beats_the_heuristic`,
  and `every_retail_map_script_spawn_is_in_bounds_and_walkable` (corpus-wide,
  >=20 maps). 146/146 native-core tests pass.
- Runtime proof: Simulator screenshot shows the player standing at the retail
  start point on the plateau, east of the heuristic position.

### 2026-08-27 - Map objects and characters decode and render, partial

- Proved the map record semantics: 19-byte records are scenery placements and
  20-byte records are character placements. Across the full retail corpus
  (219 maps): 11,720/11,720 r19 sprite ids (100.0%) resolve to real
  `obj/NNN.pzx` sheets, 11,682 in bounds; 1,354 r20 records with 100/100
  distinct ids inside `XlsChar` range (119 XlsNPC rows is coincidental range
  overlap, not the join). Spot checks: id 17 = Temple Lobster, 22 = Mountain
  Murloc, 25 = Demon, 141 = Brique.
- Implemented `MapRecord::sprite_id/variant/cell/world_position`,
  `MapNavigationMap::scenery_objects()` and `character_placements()` returning
  typed `MapPlacement` records, exposed via
  `z3_native_map_placement_count/at` FFI with a C struct.
- UIKit renders scenery placements as sprite views anchored bottom-center with
  zPosition = world y (Y-sorting against the player). Object sheets and all 63
  `script/map/*.zt1` files are now embedded by the build phase.
- Runtime: screenshot shows scarecrows, monsters, pots, and structures placed
  at retail coordinates around the authentic spawn; char 141 (Brique) sits at
  the spawn cell (34,17) as the intro cutscene NPC.
- Known rendering gap: `variant` indexes a frame of a differently-sized frame
  set (obj 53 has 27 frames from 11x16 to 44x47), and some variants render as
  fragments/black boxes because per-frame anchor/alignment metadata has not
  been decoded. Placement coordinates are correct; frame anchoring is the
  next RE target (likely the MPL companion files or PZX frame tables).
- Tests: `retail_map_placements_resolve_to_real_sprites_and_characters`
  (corpus-wide), `map_001_places_known_scenery_and_characters`. 148/148
  native-core tests pass, fmt clean.

### 2026-08-28 - Placement anchors decoded, objects render at retail spots

- The 19-byte record bytes 6/7 are per-instance pixel offsets applied at draw
  time (not variant-derived): collected map 001 sprite 53 instances show
  byte6/byte7 varying freely across identical variants, e.g. variant 5
  instances carry (2,7), (4,3), (9,11).
- Implemented: `MapRecord::anchor()`, `MapPlacement.anchor`, FFI struct fields
  `anchor_x/anchor_y`, and UIKit now applies the Y offset when drawing
  (bottom-center anchor + record offset). Degenerate <=1 px frames are hidden.
- Verified the sprite decoder is not the source of black boxes: probe of
  obj 53 frames 0/5/12/21 decodes 316-1492 opaque pixels each with sane
  alpha; dark/black-looking props are dark-palette frames (tents/grills),
  not decode failures. Remaining visual oddities are wide multi-tile frames
  whose exact retail anchor convention needs the MPL files decoded.
- 148/148 native-core tests pass, fmt clean. Simulator screenshot shows
  scarecrows, mushroom creatures, pots, signs, fences, and huts placed at
  retail coordinates around the authentic spawn.

### 2026-08-28 - Retail HUD implemented from user-supplied reference

- User provided a retail screenshot showing the true HUD: portrait + red HP /
  blue MP gauges top-left, minimap below, SKILL/STATS buttons right edge,
  quickslot bar bottom-center, ornate D-pad + attack buttons.
- Asset identification: player portrait = `face/000.pzx` frame 0 (74x109,
  6 expression frames); quickslot bar = `ui_quickslot_bg.png` (480x25);
  skill/stats buttons reuse `ui_custom_skill` / `ui_change`; gauge bars are
  drawn programmatically (no gauge sprite found in com/MainUI, GameUI,
  ComUI, Popup, UITime sheets - surveyed all via a new contact-sheet tool
  `sheet_contact_sheet` that renders PZX frames to PNG).
- Implemented HUD layer: portrait (aspect-fit, framed, corner radius) + HP/MP
  bars + quickslot strip + skill/stats buttons, all zPosition 800+ so they
  sit above map and placements. Dialogue panel moved to zPosition 900/901 -
  fixes dialogue rendering under map objects.
- Build phase now embeds all 10 `face/NNN.pzx` portrait sheets and 15 more
  ui PNGs (quickslot, change, custom_skill, dpad directions, click states,
  close_button, grade).
- 148/148 tests pass, fmt clean, BUILD SUCCEEDED, Simulator screenshot shows
  portrait + gauges + buttons in place. Pending: minimap, quickslot icons,
  button tap handlers, and MainUI frame-index table from the binary.
