# Gameplay script integration gap

Current source audit: NativeEngine::advance_script only increments LoadedScript.pc every ENGINE_SCRIPT_STEP_MS and emits ScriptStepped/ScriptFinished. It does not evaluate instructions or apply effects. NativeViewController has no calls to the script-player runtime or engine load_script; startScriptDialogue runs only with --demo-dialogue and uses a lexical timeline. Neither path proves triggered gameplay dialogue.

The reusable runtime is script::ScriptPlayer. advance_with_state evaluates conditional commands through ScriptBranchState and retains host_events. advance_with_quests fills quest flags1..139 but starts other context flags unknown. Gameplay must preserve map/player/settings flags when refreshing quest state; unknown branch context must not be filled with arbitrary zeroes. ScriptPause Text/Wait must stop gameplay-script consumption until dialogue acknowledgement or the original wait condition is satisfied. consume_host_events supports selective acknowledgement after effects are applied. C APIs already expose advance_with_flags and event consumption.

Required integration is an owned gameplay script session, selected by original map/quest trigger dispatch, with quest progression and full context, explicit text acknowledgement/wait handling, actor effects and save persistence. Do not activate the lexical map spawn scan as a substitute for conditional execution, or wire the demo dialogue list as a quest scheduler. Existing saves and unfinished host events must survive scene changes without replaying already consumed effects.

Parent owns this runtime integration investigation. Fermat independently traces player initial stats; Ohm independently inventories original UI and dialogue presentation. Their last bounded wait returned no terminal status; preserve those live handles.

Parent implementation update: combat.rs now extends XlsPCNew with base_stats and base_stat_growth, using original columns4..7 and8..11. Growth for divisor>1 is floor(to/divisor)-floor(from/divisor), otherwise level delta; invalid class/attribute/zero or reversed levels returnNone. This represents positive gameplay-level transitions only. The generated tables.rs accessor remains unchanged. tests/combat.rs verifies real four-class rows, odd/even threshold rounding, batched versus incremental growth and invalid inputs. Initial compile caught private table access after moving the extension outside the generated module; fixed using table(). All7 combat tests then passed /tmp/z3-level-growth-tests.log. This is reusable original level-growth code, not yet persisted engine levels, XP thresholds, HP/SP caps or UI digits. No save/device changes.

## Opcode51 classification conflict verified

Parent directly decoded509c8..50a74 after the UI inventory returned. Current script.rs spec labels opcode51 set_script_flag/Branch. Original handler resolves two string operands (argument payloads command+8 -> +4 and+10), then calls55274 with name/body. It waits for input and active-dialogue dismissal before returning continuation. Saved named-dialogue-handler-20260907.asm independently confirms the inventory. Do not implement opcode51 as a state flag mutation. Runtime handling needs named-speaker storage and fallback-string semantics, with a dialogue pause rather than the current unknown-branch stop. Changing only its spec to Dialogue would currently route it into actor_state and silently skip the pause, so that partial change was deliberately not applied.

XP trace: retained AddExp symbol97934 reads decoded accumulated XP at player+ccc, adds unsigned input, stores encoded sum, then calls95b74 with flag0 unless92f74 gate is true. Numeric thresholds and rollover/level cap await95b74 trace. This is not evidence for a guessed XP curve.

## XP threshold implemented

Parent verified8f048: level argument-1 selects current byte4cf; numeric levels<=0 become1 and>=99 become98. Callsafc3c(level,2), directly verified integer square. Signed multiply-high by0x88888889, add numerator, arithmetic shift4 gives division30 for the positive range; return level*(200+20*floor(level²/30)). combat::player_experience_threshold accepts explicit numeric levels, not the original-1 current-player sentinel. Negative explicit inputs clamp1. Eight combat tests pass /tmp/z3-xp-curve-tests.log, including fixed points and every level1..98 compared against original multiply-high instructions. No engine save change.

95b74 uses unsigned BLS after comparing accumulatedXP and threshold: equality does not level up. Greater-than subtracts threshold, calls95978(+1,0), restores remainder and loops subject to alive/UI and level<=98 gates. This full state transition and effects remain unintegrated; threshold alone does not implement leveling. Saved player-xp-threshold-20260907.asm and player-xp-rollover-20260907.asm.

## XP rollover arithmetic

combat::player_experience_rollover now implements the isolated95b74 arithmetic for an already accumulated unsigned XP value: strictly greater-than threshold, subtract, increment, repeat until<=threshold orlevel99. Rejects invalid levels outside1..99. Preserves remainder at cap. It deliberately does not award XP, apply alive/UI gates, recalculate stats or emit level effects; callers must apply these original state transitions. All9 combat tests passed /tmp/z3-xp-rollover-tests.log, including exact boundaries200/201 and600/601, cap preservation, and a multi-level total with leftover123. No app install or save mutations in this change.

## Class resource conversion implemented

Fermat completed numeric cap tracing in player-starting-stats-20260907.md. Parent checked92c02/92c08 coefficient fetch/multiply directly and added combat::class_resource_base(class, aggregate_attributes, stat_up). It computes XlsPCStatUp rowsclass*10+6/+7 dot products using32-bit wrapping arithmetic; invalid class/missing fields returnNone. It excludes skill contributions and secondary flat/percent banks by design, accepting already aggregated primary attributes. Tests use actual PCNew/PCStatUp assets to verify four starting base pairs600/112,336/128,312/234,480/300 plus changed attributes and invalidclass. All10 combat tests pass /tmp/z3-resource-base-tests.log. No saved state changed; this does not yet connect caps to NativeEngine or UIKit.

## Resource modifier arithmetic implemented

Parent directly verified3f6f0 and a9d8c. Added stat_percent_adjust and resource_stat_total in combat.rs for HP/SP-style resource totals (not stat6's special virtual-base subtraction). Preserves signed truncation, low32-bit wrapping multiply/add, optional secondary banks and original minimum-unit result. The overflow productzero case with nonzero inputs returns+1 when minimum-unit is enabled, matching a9dc8. All11 combat tests passed /tmp/z3-stat-modifiers-tests.log; explicit cases include negative percentages, one-percent minimum, zero inputs, overflow and both bank-inclusion modes. Source equipment/title/skill modifier collection and live engine/HUD wiring remain outstanding. No save or phone changes.

## Item modifier decoding

inventory::ItemInstance now exposes four ItemStatModifier records from original28-byte item records, offsets12/13/14 stride4, preserving signedstat/bank/value fields and empty-slot sentinels. No serialization mutation or eligibility assumptions. Parent checked8e66c primary/secondary partition and stat36 expansion independently; applying those modifiers remains the next integration step. All12 combat tests passed /tmp/z3-item-modifier-tests.log, including modifier slot ordering, negative values, sentinel and raw-byte preservation.

## Modifier-to-resource composition

class_resources_with_modifiers now combines decoded stat modifiers with resource derivation: IDs0..3 and36 aggregate primary banks; primary totals feed class_resource_base; IDs20/21 aggregate secondary resource banks. Empty stat-1 is ignored; invalidbank or unknownstat outside0..36 returnsNone. Other valid stat IDs do not affect these two resources directly. This function accepts caller-selected modifiers, not inventory slots; equipment eligibility, skill-derived conversion contributions and HP special mode remain caller work. All13 combat tests passed /tmp/z3-equipment-resource-tests.log, including all-primary bonus, primarypercentage, resourceflat/percentage, negativeSPpercentage, ordering independence and no-modifier baseline. No engine/save/UI changes yet.

## Equipped-item lookup

Parent directly inspected8ee8c: player inventory equipment slots are signed32 indices atmanager+2a10 with4-byte stride; non--1 resolves manager+10+28*index. Added ItemInventory::equipped_item accepting explicit10-slot indices, safely rejecting empty/invalid slots without touching bag records. This is lookup only, not eligibility or save decoding. All14 combat tests passed /tmp/z3-equipment-lookup-tests.log, covering equipment position versus inventory index, sentinel, out-of-range, empty target and unrelated bag preservation. Equipment index persistence and applying original broken-item/type gates remain outstanding.

## Equipment bonus eligibility connected

Parent resolved8ff3c literal to non-lazy pointer1755e8; otool -Iv identifies CMvItem::IsBroken. Direct6183c matches existing is_broken (definition durability>0 and currentdurability0). ItemInventory::equipped_modifiers now collects four records only from selected equipment slots with nonzero itembyte4 and nonbroken definitions, mirroring8ff34..8ff44. Empty/-1 skipped; invalid indices/missing definitions returnNone. All15 combat tests passed /tmp/z3-equipment-eligibility-tests.log, including intact, broken, byte4zero and invalidindex cases. Caller must still supply persisted equipment indices and combine modifiers with skills/title state; no engine/save changes.

## Stat integration regression verification

Full native-core cargo test passed218 tests /tmp/z3-stats-core-regression.log after modifier/eligibility changes. Added a separate integration test chaining original-format ItemInstance -> selected equipment -> eligible modifiers -> primary attribute conversion -> resource totals. A synthetic+2 attribute2 weapon raises SwordKnight baseHP600 to720; breaking it or unequipping restores600 while SP112 is unchanged. The targeted new test passed /tmp/z3-equipment-resource-integration.log (1 passed,15 filtered); it was added after the full run compiled, so total coverage is218 plus1 separately. Existing unrelated unused_mut warning in portal_survey.rs remains. This verifies connected core arithmetic, not visible gameplay, actual equipped save state or complete combat.

## Named dialogue implementation dispatched; page input verified

Parent resolved both negative-reference fallback pointers in opcode51 to1668b0, an empty C string. Ohm now owns script.rs and tests/script.rs to implement explicit-name dialogue pauses while preserving C ABI and existing changes. No duplicate parent edits to those files until completion.

Parent independently decoded55220..55270, saved dialogue-page-input-20260907.asm. Input first compares full reveal count from545fc to block+18; if incomplete, sets reveal count and returns0 without advancing. Otherwise increments page+1c only if less than pagecount+20, returning0. At final page, ordinary dialogue calls551b0 and returns1; choice-mode byte+24 requireskey16 to dismiss, keys14/15 set selection+28 to0/1. Renderer pagination must preserve this reveal/advance/dismiss distinction. UI is still unconnected; no automatic-timer substitution is justified.

## World text must not block dialogue

Parent independently verified4e498..4e4e4 after UI inventory: opcode76 takes firsttwo operands as x/y, shifts eachleft4, passes textreference and remaining operands to8c5e8 with extra mode2, then returns continuation or commandnext immediately. Current ScriptCursor opcode76 sets speaker=operand0 and yieldsText, conflicting with original behavior. This affects130 shipped occurrences. Ohm's existing script.rs ownership extended to correct world-text events without dialogue pause; parent will review together with named-dialogue patch. Exact extra operand semantics remain tentative, so preserve all values and avoid invented duration units. Saved world-text-dispatch-20260907.asm. No phone/audio operations.

## Save-load atomicity fix

NativeEngine v1 loader previously accepted nonfinite/nonpositive world dimensions and retained current dimensions while applying the rest of the save. It now rejects those values before any state mutation and assigns valid dimensions directly. tests/engine.rs verifies both dimension fields with NaN, infinities, zero and negative values, recomputed valid checksum, unchanged full serialized state on rejection and valid-save acceptance. All35 engine tests passed /tmp/z3-save-dimensions-tests.log. Actual simulator saves were not modified. Progression persistence schema remains unimplemented; this closes a concrete existing loader defect before expansion.

## Accepted dialogue semantics and native bridge

Parent independently passed all30 script tests after Ohm's opcode51/76 changes. Named dialogue now yields with separate name/body references and negative empty-string fallbacks; world text remains a queued nonblocking Data event with original operands. Added C name_copy and event_text_copy accessors without changing the event struct ABI. Tests cover bounded speaker copies, queued world-text content after End, and consumed-event lookup. All30 script tests passed again after these additions.

Native dialogue panel now uses original outer rectangle (2,257,477,63) and border RGB225/201/165; removed placeholder corner radius and moved body origin to(10,279). This is partial geometry restoration, not complete font, portrait, asset-effect or pagination parity. Generic arm64 Release Simulator build passed at /tmp/z3-dialogue-bridge-build.log. Installed and launched existing Continue on exact Preservation Simulator43F5CCB5-8DC3-46C1-8CCF-EE8CEC9274F5, process6456. No native audio calls found; no phone operations or save reset. Screenshot /tmp/z3-dialogue-bridge-runtime.png.

Follow-up assignments to Fermat and Ohm both stopped with refresh-token-already-used authentication errors. Neither completed the new trigger/helper or native dialogue runtime integration assignment. Parent retains ownership. Native UIKit still uses lexical --demo-dialogue playback; live triggers, page input, level progression, Fairy, Zen Store and full UI remain required.

## Persistent dialogue integration and corrected scheduler commands

UIKit now owns a persistent ScriptPlayer for --demo-dialogue, uses the state-aware advance API, displays named speakers, reveals two characters per render, wraps into three-line pages and handles tap reveal/page/resume. Removed lexical event scan and2.5second automatic dismissal. Unknown branch state stops safely: advance_with_flags(NULL,0) means unknown flags, not zero flags; valid145-byte arrays retain previous behavior. The first-map test verifies held branch PC and resume with supplied quest states.

Direct original handler inspection corrected six classifications:10 at4e2a0 writes script+30(skip allowed) and continues;26 at4e2d0 calls objc_msgSend with100 and continues;42 at4e5d8 resolves current actor and stores manager+14 then continues;45 at4e8f0 stores world+128;46 at4f3f0 clamps input0..1440 and stores world+4;73 at4efc0 stores the low16 bits at world+40/+42. These are queued State commands, not waits. Field labels for45/73 are deliberately structural.50 at4e2f4 is the actual counter wait: signed operand comparison against shared counter, increment and hold until reached, then reset counter and continue. Existing synthetic wait fixtures now use50; added immediate-handler regression. Actual effects of these State commands still need host consumption.

Native wait counter currently counts display-update callbacks, preserving raw update counts but not proving original scheduler frequency. Font uses system10 until original font rendering is restored. Portrait, frame strips/effects, actor name lookup, floating-worldtext presentation and page arrow remain missing. Retains host events without falsely acknowledging unimplemented effects. Actual map/quest-trigger dispatch remains unconnected; preview remains explicitly flagged and does not apply demo script NPC moves to the saved current map.

Validation: final full native-core run passed226 tests, including31 script tests (/tmp/z3-live-dialogue-tests.log). Earlier full run failed one obsolete assertion expecting opcode10 to produce a Branch event; replaced with explicit skip-State assertion based on4e2a0. Generic Release Simulator build passed /tmp/z3-live-dialogue-build.log. Installed on exact Preservation Simulator and launched existing Continue with --demo-dialogue, process44488. Parent viewed /tmp/z3-live-dialogue.png: original script010_002 dialogue362 visibly displays in the lower frame, pending input instead of timing out. This preview is not a correct first-map quest trigger. CUA does not expose Simulator in available apps; actual touch reveal/page/end-to-end validation was not performed. No phone/audio operations.

## Live room entry connection (2026-09-08)

NativeViewController now creates its persistent script player from the current map entry script during ordinary gameplay. NEW GAME selects variant002 with missing-file fallback001; CONTINUE selects001. This replaces the previous demo-only runner and the spawn helper's arbitrary scan through every map script. After each advance, verified NPC movement31 and visibility36 host events are consumed by the loaded engine; unsupported events stay queued. The explicit010_002 dialogue demo remains isolated from the saved map's NPC state.

Quest flags remain unknown in this UIKit path. Quest-dependent branches therefore stop without fabricated progression. This does not yet provide persisted quest states, first-visit tracking across room transitions, map-start quest priority, player script movement, interaction dispatch, or complete story playback. Existing save payloads are unchanged.

Validation:74 engine/script/quest tests passed in /tmp/z3-room-entry-tests.log. Simulator Release build passed in /tmp/z3-room-entry-build.log, installed on43F5CCB5-8DC3-46C1-8CCF-EE8CEC9274F5, launched with --auto-menu --auto-continue as PID54202. Screenshot /tmp/z3-room-entry-preview.png confirms gameplay and HUD rendering; current-room quest NPC remains absent. No physical-device delivery or touch/gameplay parity claim.

## First quest live-playback dependency audit (2026-09-08)

Decoded all179 instructions of retail quest/001_S.zt1. The opening selects player0, sets visibility1 and teleports to(11,29,facing1), then sets actors1..8 hidden and places actors1..5. Instructions33..35 issue three sequential opcode32 player targets(17,29),(17,24),(25,24) before the first text at42 (dialogue84). Actor1 becomes visible at60 then walks to(23,25) at61. Actors2..5 become visible at94/96/98/100; group movement68 and synchronization37/69 follow. The ending reveals2..7, shows player0, teleports player to(25,24,facing2), hidesactor1 and restores screen effects.

This explains next-room NPC dependence on quest playback: merely loading NPC placements or showing the quest offer skips actor staging. Current engine bridge handles only NPC31/36, not player0, target movement32, action30/34, group68/69, camera43/44, or fades20..22. Those must be implemented and synchronized before claiming original first-quest playback. No shared-script call is present in this particular179-command script; bundling shared calls alone cannot fix it. Current script runner emits opcode32 movement events without a movement completion pause, so sequential walking is the next execution gap to trace.

## Target movement yield (2026-09-08)

Dispatch table opcode32 ->4eddd (Thumb4eddc).4edfa/4ee08 reads actor cell bytes2a/2b;4ee14 resolves direction viaaa0bc. If actor179 is nonzero,4ee20 returns current instruction pointer r8 through4ee98. Otherwise target check3fc54 and virtual movement+78 begin/continue movement; absent actor or arrival follows4ee50 to continuation/next. This is blocking target walking, not an inline destination overwrite.

ScriptPause now includes Movement, C kind5, carrying actor and x/y. Opcode32 emits its movement event and yields before the following command. The embedding caller must only advance after completion; unlike the retail repeated-PC polling implementation, the native cursor records continuation after yielding. Timed waits remain kind2. Offline run/report keeps consuming pauses as before. First-quest regression verifies allthree player destinations yield separately before its first timed wait.34 script and11 quest tests pass /tmp/z3-movement-pause-tests.log. Native actor walking/completion acknowledgement is not yet connected and no updated Simulator install was made in this pass.

## Scripted cardinal direction (2026-09-08)

aa0bc returns-1 only when both cell deltas arezero; otherwise compares signed wrapping absolute deltas. Larger x selects direction1/3 by sign, larger y0/2. Equal magnitudes callbba0c(100), add1 and compare against opcode32 threshold50. bba0c updates shared32-bit state with state*214013+2531011, extracts high15bits, then remainder100. scripted_move_direction reproduces this with explicit mutable RNG state and consumes no randomness off ties.14 navigation tests pass /tmp/z3-script-direction-tests.log. RNG ownership/persistence and live walking remain unconnected.

Correction:3fc54 is a blocking/collision query involving map and actor occupancy, not simply an arrival test. Arrival is direction resolver returning-1 from zero deltas; blocked target can also terminate32 through4ee3a. Do not equate blocked and reached in native state.

## Player placement host integration (2026-09-08)

Opcode31 handler4e34c resolves current actor and calls virtual+184 with x/y,zero;4e37a signed-compares facing to-1 and only invokes4d648 for nonnegative facing. Native engine apply_actor_script_event now handles selector0 opcode31 through existing player placement, retaining direction for negative facing; other selectors delegate to existing NPC implementation. UIKit consumes this broader actor bridge. Original NPC-only ABI remains restricted. Unsupported player visibility/target walking events remain unconsumed. Existing cell-center conversion is reused, not newly proven by this handler alone.36 engine tests pass /tmp/z3-player-placement-tests.log, checking player/NPC separation and facing sentinel.

## Player visibility host integration (2026-09-08)

Original5073e..50744 compares operand exactly1, producing visibility0/1 before actor virtual+6c at507a8. Native player selector0 opcode36 now updates transient player_visible; UIKit hides/reveals head, armor, hand, weapon and effect parent layers together after frame assembly. New Game restores visibilitytrue. NPC-only bridge remains unchanged. This handles visible state only, not actor state/occupancy resets or special class4 effect branch. Visibility is transient and not added to legacy saves; complete in-scene save restoration still requires script-session persistence.37 engine tests pass /tmp/z3-player-visibility-tests.log; Simulator build passes /tmp/z3-player-visibility-build.log. No live scene visibility demonstration or new install in this pass.

## Input during script pauses (2026-09-08)

UIKit now releases held movement/attack touches on text, timed-wait or movement pauses. Touch movement, attack entry (including automation), and manual save are blocked for these three pauses. Text taps retain page/reveal/resume behavior. This prevents manual input overwriting upcoming scripted walking; exact global opcode9 input-enable semantics remain to integrate. Background-save/script-cursor persistence is still incomplete.

A new Claude worker01a07fd3-f565-70b1-a0d6-d86e1a7569fd was attempted for original walking timing and immediately returned refresh-token-already-used authentication error. No worker findings or edits were produced. Current spawn model catalog has Claude but no requested GLM/Muse entries. Parent work continued directly.

## Live scripted player walking baseline (2026-09-08)

Player selector0 opcode32 now starts an engine-owned walk with35ms elapsed-time updates and8px movement (recovered unmodified class tier6). A cardinal16px waypoint holds direction across the two halfsteps; direction selection uses recovered tie RNG with transient seed0. Engine prioritizes this walk over manual player movement. Status0=none,1=running,2=reached,3=blocked. Existing map.step/radius12 collision model is used and collision is not reported as arrival. UIKit resumes movement pause5 only for player actor0 with terminal2/3; NPC pauses cannot reuse a previous player result. New Game, successful map load and scripted teleport cancel pending walking.

38 engine and34 script tests pass /tmp/z3-scripted-walk-tests.log. New regression verifies34ms no movement,35ms first8px, six-cell travel in12 updates, no overshoot, no target replacement while walking and new-game reset. This baseline still lacks NPC walking, speed modifiers, exact original occupancy/radius, original RNG session seed/persistence, and in-scene save restoration. Current scene dispatch still does not trigger quest001_S naturally.

## Scripted walk blocked-path verification (2026-09-08)

Added retail map001 regression targeting off-island cell0,0 from the actual loaded spawn. It proves the existing native collision path terminates status3 rather than arrival2, preserves the stopped position on further ticks, and clears movement status on loading map002. Targeted test passes /tmp/z3-walk-collision-tests.log. This verifies native blocked-path lifecycle, not original collision-shape parity or physical responsiveness.

## Scripted NPC walking integration (2026-09-08)

Engine walking now tracks actor selector, recovered table tier and pattern phase. NPC opcode32 requires a valid loaded XlsNPC tier for its table_id; no player-speed fallback. UIKit loads the bundled table when preparing an engine and resumes a movement pause only if its actor matches the completed walk. The same cardinal-waypoint runner changes NPC position/direction while keeping player position unchanged, and advances per-tier pattern values each35ms. Player baseline still uses tier6. Missing actor/table/tier refuses to consume the command.

40 engine tests pass /tmp/z3-npc-walk-tests.log. New retail-map regression finds a clear lane and verifies Regret's movement increments5,6,5, actor identity, no player movement, and completion. Current runner is sequential (one active opcode32); group68/69, NPC animation playback, special actor movement rules, exact occupancy shapes, speed modifiers and in-scene save/session persistence remain incomplete.
