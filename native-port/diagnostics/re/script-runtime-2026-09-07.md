# Script runtime execution contract (2026-09-07)

Scope: workstream owns native-port/src/script.rs, native-port/tests/script.rs,
and this note only. engine/lib.rs, UIKit, and the C header remain with the
parent integration owner.

## Original binary evidence (z3-armv7)

| Address | Symbol | Body |
| ---: | --- | --- |
| 0x50fa0 | CMvScript::Prepare | movs r0,#1; bx lr |
| 0x50fa4 | CMvScript::Release | movs r0,#1; bx lr |
| 0x50fa8 | CMvScript::Process(sScript*) | ldr r0,[r1,#0x10]; bx lr |
| 0x50fac | CMvGameScript::Release | movs r0,#1; bx lr |
| 0x5b85c | CMvGameScriptMgr::IsSkipAble | iterates mgr+0xc entries from mgr+0x8 array; returns (script+0x30 != 0) |
| 0x9d528 | sScript::~sScript | owns decoded command buffer |
| 0x1586e8/0x158700/0x15871c/0x158730 | cstrings | script/call/%03d.zt1, script/map/%03d_%03d.zt1, script/com/%03d.zt1, script/quest/%03d_%c.zt1 |

Process returns the sScript field at +0x10; IsSkipAble reads a per-script
flag at +0x30. Neither is an opcode dispatcher, and no opcode switch exists in
the local artifacts. Opcode names remain grammar-derived host-facing labels.
Execution semantics implemented here are limited to: the decoded command
stream shape, dialogue-reference invariants, pause/pacing classes, and explicit
preservation of every non-end command's opcode, operands, and word offset. No
world or combat rules are asserted.

## Smallest critical execution gap closed

The previous interpreter silently dropped every State- and Data-semantic
command (set_sequence 9, resume 6, select_actor 27, set_actor_visible 36,
quest_command 18, quest_event 54, route family 38/39/43, etc.) and emitted
nothing for wait_for_sync 42. The new contract:

- Every executed command reaches the host exactly once before end; nothing is
  silently dropped.
- Pause classes for event-driven hosts: Text (29, 76) and Wait (26, 42, 45,
  46, 50, 73; 42 pauses with ticks 0). Run ends on opcode 0 or stream
  exhaustion; BranchAction::Stop pauses with pc held on the branch.
- Wait tick values stay raw; no unit conversion is claimed.
- New event kinds: End=0, State=7, Data=8, Unknown=9 (1..6 unchanged for
  existing consumers). ScriptEvent now carries opcode, operands, word_offset.

## API for parent integration

Rust:

- ScriptPlayer::from_bytes(script, dialogue) / new(program, dialogue)
- ScriptPlayer::next_pause(&mut host, max_steps) -> ScriptPause
  (Text(event) | Wait(event) | End | BranchStop); resume by calling again
- ScriptPlayer::run / program_counter / word_offset / pause
- ScriptInterpreter::next_pause for borrowed program/dialogue
- ScriptHost callbacks now receive &ScriptInstruction; state()/data() added

C (declared in script.rs; header wiring is parent-side):

- z3_native_script_player_create(script, script_len, dialogue, dialogue_len) -> *mut ScriptPlayer
- z3_native_script_player_advance(player, *NativeScriptEventInfo) -> u32
  pause kind (1 Text, 2 Wait, 3 End, 0 null/error)
- z3_native_script_player_text_length / _text_copy / _program_counter / _destroy

Parent can replace the 2.5 s gameplay dialogue timer: create a player at scene
entry, present on Text pauses (advance on tap, IsSkipAble-style), schedule
resumes on Wait pauses, hide the panel on End.

## Tested corpus facts

- 377 real scripts (63 map, 272 quest, 29 call, 13 com), 30,407 commands, 58
  distinct opcodes, zero unknown: unchanged and passing.
- New no-silent-drop test runs every script through the host; every opcode on
  the executable prefix (before the first end) reaches the host.
- map/010_002.zt1 pause sequence equals the sequential instruction walk:
  dialogue indices and raw wait ticks match exactly; C player test resolves
  dialogue 362 as "Where is the Chief?!NArgh! ...".
- tests/script.rs: 9/9 pass (native-port, cargo test --test script).

## Parent test correction (not applied - parent-owned)

lib.rs intro_script_vm_advances_the_real_map_script_stream (map/001_001.zt1)
asserts events.len() == 5 at lib.rs:3260 and now sees 8. Executed prefix:
op9 set_sequence(State, NEW), op22 fade(Fade), op2 branch(Branch), op11
set_sequence_mode(Branch), op6 resume(State, NEW), op2 branch(Branch), op11
set_sequence_mode(Branch), op6 resume(State, NEW), op0 end. The three new
State events are the previously dropped commands; the stream itself is
unchanged. Suggested correction: expect 8 events, or assert the kind multiset
(Fade x1, Branch x4, State x3) which is stronger than the count alone.

## Original dispatcher recovered (supersedes missing-dispatcher statement)

CMvGameScript vtable at17787c has Prepare4d9b9, Release external50fac, inherited Process external50fa8, and additional dispatch4e1d5. Dispatch4e1d4 indexes the opcode at script+0 into an eight-byte member-function-pointer table at21baf8. Its static file bytes are zero because constructor4d9ec initializes the table at4dac6..4df14. Recovered82 handlers and zero adjustment words in script-dispatch-table-20260907.tsv; matching bounded disassembly in .asm. Both PC-relative dispatcher table references resolve21baf8 independently.

Opcode36 resolves50718 and calls actor virtual6c with equal visibility arguments at507a8..507b2, then virtual80 and additional state/effect work. Opcode65 resolves4e39c and calls selected actor virtual50 with three decoded operand values and additional flags. Do not implement either as a guessed generic state setter; inspect full handler and operand decoding first. This establishes concrete handler addresses, not complete script execution semantics.

### Label lookup and conditional scheduler

Opcode11 handler4eb38 scans script head at self+8 for first opcode9 whose runtime operand value matches, clears self+38/+3c and returns matched node+10 (its successor); missing label returns null. Added ScriptProgram::label_successor with first-match, missing-label and real first-map tests. Map001_001 label1 successor index10 selects an actor; linear execution stops at an earlier opcode0 and cannot reach this setup. Resolver is not yet connected to runtime branch policy because conditions and runtime argument evaluation still require recovery.

Conditional helper4d4c0 invokes dispatcher in skip mode for false bodies, toggles at opcode5 and exits at6. For true bodies it classifies operations using a byte jump table4d502; some execute immediately, others install continuation pointers self+38/+3c. This is a scheduler, not an ordinary one-instruction branch. Avoid replacing all conditional handlers with a naive jump. Twelve script tests pass /tmp/z3-label-tests.log.

The interpreter now accepts BranchAction::JumpLabel and resolves the first matching label successor, ending at null/missing labels as original4eb38. A custom host regression executes first-map opcode11 jumps and reaches selector1 beyond the earlier end marker. All13 script tests pass /tmp/z3-label-branch-tests.log. RecordingHost remains intentionally linear; production conditional policy and UIKit integration remain outstanding. Initial test compile failed because the custom host lacked five required callbacks; supplied them and reran successfully.

C player advance now zeroes output metadata before every result, including End/error/null player. Previously an output struct reused after a text pause retained stale dialogue metadata on End. Regression covers End with seeded prior text and null-player failure. All14 script tests pass /tmp/z3-script-ffi-tests.log. No simulator deployment for this bridge-only change yet; it does not establish NPC gameplay parity.

### Actor selector correction (Claude Hume, parent verified handlers)

Raw selector0 is player; nonzero is category-relative NPC selector (4fe40..4fe6c), not a kind3 value remap. Loader9d41c copies two input words into12-byte operands at9d4c2/9d4ce; value remains at+4. Handler500fc reads value directly. Corrected PLAYER_ACTOR_ID from1 to0. First-map001_001 placement(34,17) belongs to NPC selector1, not player. Replaced incorrect authentic-spawn test with no-player-override regression; all31 engine tests pass /tmp/z3-actor-zero-tests.log. Actual first-map player starting point still requires recovery; fallback remains heuristic, existing saves unchanged. NPC metadata bridge added separately, pending renderer consumption.

Label termination correction: JumpLabel to missing label or final marker now emits End, matching original null successor. Previously run reported incomplete on these exhausted targets even though next_pause reported End. Regression tests both cases and repeat advance;15 script tests pass /tmp/z3-label-end-tests.log. Full suite before this small correction passed /tmp/z3-placement-state-full.log.

QuestProgression now exposes140 quest state bytes for eventual Prepare mirror integration. Regression verifies quest1 completed=3 and quest2 ready=2, then completed=3, without mixing the preceding day/night header. Five quest tests pass /tmp/z3-quest-script-state-tests.log. This snapshot is not yet consumed by script scheduler. Current QuestProgression retains completed quests in its nine slots; original independent state array/slot reclamation needs recovery before claiming unlimited progression.
