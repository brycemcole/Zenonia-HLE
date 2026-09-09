# Native snapshot validation

2026-09-09, macOS, source snapshot from the active preservation checkout.

`cargo test -p zenonia3_native_core --no-fail-fast` compiled and ran with private
local payload/package, original ARMv7 slice and benchmark-save fixtures available.

**537 passed, 7 failed, 1 ignored. Exit 101.** Ignored tests are not passes.
Warnings remain. This is a collaboration baseline, not a release candidate.

## Failures to resolve

- `high_quality_miss_still_emits_fx_without_receive_modifier_draws`
- `live_first_contact_uses_shared_rng_and_high_quality_fx_before_recovery`
- `larger_death_footprint_uses_arrangement_discrepancy_and_finalizes`
- `destination_animation_reload_survives_corpses_and_travel_rebuilds`
- `lethal_contact_queues_once_and_finishes_bounded_death_movement`
- `c_script_vm_skip_mirrors_label_jump_and_skip_ability_gate`
- `skip_clears_pending_branch_state_so_execution_does_not_loop_back`

Five failures belong to `engine`; two belong to `script`. Keep these as acceptance
blockers rather than changing expected values without original-behavior evidence.

## Publication repair

The imported script tests did not compile: `ScriptBranchState` was not imported
and two calls used nonexistent `operands()` instead of the existing `args()` API.
This snapshot fixes only those test API references. Production gameplay source
was copied unchanged. The active preservation checkout was not modified.

`cargo check -p zenonia3_native_core --lib` passed with 13 existing warnings.
The generated SVG was rendered and visually inspected for clipping and legibility.

## Positive evidence

- MPL lossless corpus: 214/214 files; PTC lossless corpus: 56/56 files.
- Core, animation, combat unit tests, navigation, rendering, format, table and
  other integration suites ran; see failures above for the incomplete gates.
- Original executable identity is recorded in
  `native-port/diagnostics/re/binary.sha256`.

## Limits

A clean public checkout can compile the core but cannot run retail-data tests
without contributor-supplied fixtures. No fresh iOS build, signing, installation,
launch, visual inspection of the game, audio test or playthrough was performed
for this source-publication task. Historical runtime captures do not validate
this snapshot. HLE runtime edits and pending worker candidate patches are outside
this native snapshot.
