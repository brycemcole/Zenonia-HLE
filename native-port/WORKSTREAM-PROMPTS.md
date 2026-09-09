> Historical planning document. For current status and portable contributor instructions, see [the public roadmap](../docs/NATIVE-ROADMAP.md).

# Workstream prompts — native Zenonia 3 (no HLE)

Target: play the whole game natively, including the title/new-game menu flow and
cutscenes. Each prompt below is self-contained. Send each to its own conversation.

## Shared preamble (paste at the top of every prompt)

> Work only in `/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern`.
> Read any applicable AGENTS.md and run `git status` first. The checkout has
> substantial dirty and untracked work: preserve it exactly. Do not reset,
> checkout, clean, delete, overwrite, or broadly reformat existing work.
>
> Original app: `build/evidence/guest-package/Payload/zenonia3.app` (25 MB, 1739 files).
> ARMv7 symbols: `native-port/diagnostics/re/z3-armv7.nm`. Regenerate full
> disassembly with:
> `DEVELOPER_DIR=/Applications/Xcode-beta.app/Contents/Developer xcrun llvm-otool -arch armv7 -tV <binary> > native-port/diagnostics/re/z3-armv7.asm`
> Do not leave RE artifacts in /tmp; a prior session lost them that way.
>
> Rules: evidence over speculation. Every behavioral change must cite a binary
> address, a byte layout, or a rendered image diff. Do not claim success from
> compilation alone. Build with
> `DEVELOPER_DIR=/Applications/Xcode-beta.app/Contents/Developer`.
> Verify on Simulator `43F5CCB5-8DC3-46C1-8CCF-EE8CEC9274F5`. The native app
> bundle ID is `com.bryce.zenonia3native` — note that `com.bryce.zenonia3modern`
> is a different app on that Simulator and renders black. Do not install to a
> physical device.
> Finish by reporting: root cause, files changed, tests run, visual evidence,
> unresolved items.

---

## Prompt A — Decode `.mpl` and fix terrain tile selection

> Goal: resolve why `map_001` terrain renders as one repeated tile, and fix it.
>
> Verified facts, do not re-derive:
> - `map_001.zt1` expands to a 36-byte header (version=1, sections=3, w=43, h=32)
>   followed by 3 sections of u16 LE cells, then a 1147-byte zero tail.
> - `CMvMap::GetAttrib` at 0x3d1bc computes `(width*y + x)*2` then `ldrb [r0,#1]`.
>   So the LOW byte is the tile index and the HIGH byte is the attribute.
> - `map_001.pzx` has exactly 255 valid 16x16 frames; tiles decode correctly
>   (see `native-port/diagnostics/candidates/map001-pzx-contact-sheet.png`).
> - 987 of 1376 terrain cells equal 0x0100, which selects frame 0, a blank cream
>   tile that floods the screen.
> - Already ruled out by rendering: full u16 index, value-1, value-256, and
>   "low byte else high byte". Do not retry these.
> - An occupancy dump proves the layout is real level design (open ground plus a
>   diagonal wall), so only the index/flag meaning is wrong.
>
> Primary lead: the 214 `.mpl` files, one per map, which the port never loads.
> `map/001.mpl` is 1019 bytes, is NOT zlib, and its header reads
> u16 816, 14, 0, 349, 0, 684. Find its consumer via
> `CGsPzxResourceMgr::GetMPLFilePath` at 0x48e28. Secondary lead:
> `GetCommonPzxFramePtr` at 0x78a14.
>
> Process: document the `.mpl` byte layout; find the code that reads the 0x100
> bit; implement the smallest decoder/renderer correction; add a parser test
> using the real local file.
>
> Done when: `map_001` renders coherent terrain matching the occupancy dump, the
> share of cells drawing frame 0 is below 20 percent, a regression test asserts
> that threshold, `cargo test` passes, and you attach before/after Simulator
> screenshots.

---

## Prompt B — Decode `.pza`/`.pzf` and drive real character animation

> Goal: make the player's body and weapon animate from the original animation
> tables instead of hardcoded frames.
>
> Verified facts:
> - `native-ios/NativeViewController.m` currently pins armor, hand, and weapon to
>   frame 0 (a symptom patch that stopped the torso vanishing). Replace it.
> - `pc/000.pza`–`003.pza`: header is `PZA\x01`, byte 4 = class id, u32 declared
>   length at 5, u32 record count at 11 (=33), then 33 u32 offsets, then a zlib
>   payload. The payload is NOT a single zlib stream from a fixed offset; find the
>   correct framing.
> - `CGxPZA::GetFrameIndex` at 0xc74c4 bounds-checks an index against `[this+0x18]`
>   and reads a u16 from the table at `[this+0x14]`. Its error string is
>   "CGxPZA::GetFrameIndex( %d(%d) ) - Buffer index number overflow!".
> - `.pzf` (19 files): `PZF\x01`, byte 4 class id, u32 payload length at 5, u32
>   frame count at 11, then frame_count u32 offsets relative to the end of the
>   offset table. Record i spans offsets[i]..offsets[i+1]; the last ends at the
>   declared length. Each record starts with a 9-byte header then u16 image indices.
> - `data/XlsPCAction.zt1` parses today with the existing GXL parser: 64 records
>   of 16 bytes. This is very likely the action definition table.
> - `CMvObject::GetPzxFrame` at 0x3d294 and `CMvObject::GetAni` at 0x3d4dc show a
>   current action id indexing an animation array, which yields a frame table.
>
> Process: finish the PZA decoder, map action id -> frame sequence, cross-check
> against XlsPCAction, then drive head/armor/hand/weapon from one shared action
> state so the layers stay in sync.
>
> Done when: idle, walk, and attack animations play with all body parts present
> and aligned, decoder tests cover all 4 PZA and 19 PZF files, `cargo test`
> passes, and you attach a Simulator capture sequence showing motion.

---

## Prompt C — Decode the script VM (cutscenes and dialogue)

> Goal: build a decoder and interpreter for the game's script format so cutscenes,
> NPC dialogue, and the intro can run.
>
> Verified facts:
> - 379 script files: `script/map/` 63, `script/quest/` 272, `script/call/` 29,
>   `script/com/` 13, plus `script/output_dlg.dlg` (211489 bytes) and
>   `script/output_dlg.zt1` (79131 bytes).
> - Each script `.zt1` expands to a u32 LE stream. The first u32 is a count
>   (e.g. `script/map/010_002.zt1` = 84, `script/com/022.zt1` = 16), followed by
>   fixed-width u32 records. Treat it as an opcode/operand stream.
> - `output_dlg.dlg` begins with a u32 count (0x0deb = 3563) followed by a u32
>   offset table — a dialogue string index.
> - Interpreter symbols: `CMvScript::Process(sScript*)` at 0x50fa8,
>   `CMvScript::Prepare` 0x50fa0, `CMvScript::Release` 0x50fa4,
>   `CMvGameScriptMgr::IsSkipAble` 0x5b85c, `CMvTalkBoxEffect::DoLoad` 0x48df8.
> - String tables already parse: `data/StrTalk0-2.zt1`, `StrQuest*`, `StrPopup`.
>
> Process: recover the opcode set from `CMvScript::Process`, document each opcode
> and its operand count, decode `output_dlg`, then implement an interpreter with a
> host interface (show text, move actor, wait, fade, play sound, branch).
>
> Done when: the opcode table is documented with binary addresses, all 379 scripts
> parse without unknown opcodes (or unknowns are explicitly listed with counts),
> dialogue text resolves to readable strings, tests cover a representative script
> from each subdirectory, and you attach a Simulator capture of one cutscene
> playing with text.

---

## Prompt D — Title, new game, and menu state machine

> Goal: replace the placeholder title/menu screens with the real flow, so "new
> game" starts the game the way the original does.
>
> Verified facts:
> - The game uses three state managers: `CGsStateManagerI13CMvTitleState`,
>   `CGsStateManagerI12CMvMenuState`, `CGsStateManagerI12CMvGameState`, each with
>   `Run`, `Pop`, and per-state `Update`, `Draw`, `KeyProc`, `InitKeymap`,
>   `OnKeyPress`, `OnKeyRelease`.
> - Menu art: `menu/Title.pzx`, `logo.pzx` (30 frames), `TeamLogo.pzx` (1 frame),
>   `opening.pzx`, `certi.pzx`, `ZeroGrade.pzx`.
> - IMPORTANT: `menu/Title.pzx`, `opening.pzx`, and `certi.pzx` currently FAIL the
>   existing PZX decoder. Their headers differ (e.g. Title declares 0x987 and
>   0x82). Decoding these is part of this task.
> - `native-ios/NativeViewController.m` currently fakes the flow with a splash
>   timer and hardcoded rects.
>
> Process: decode the failing PZX variants first, then model the real state
> machine and transitions (boot logos -> title -> menu -> new game -> gameplay),
> including the save-slot behavior the original presents.
>
> Done when: all `menu/*.pzx` decode, the boot-to-gameplay sequence runs natively
> with real art, new game and continue both work, `cargo test` passes, and you
> attach Simulator captures of each screen in the sequence.

---

## Prompt E — Type the design tables

> Goal: turn the game's data tables into typed, tested Rust structures. This is
> the foundation for combat, items, quests, and NPCs.
>
> Verified facts:
> - 29 `Xls*` tables and 25 `Str*` tables in `data/`, all decoding today with the
>   existing GXL/GST parsers in `native-port/src/lib.rs`.
> - Confirmed shapes: `XlsItem` 1000 records x 47 B, `XlsMap` 256 x 49 B,
>   `XlsSkill` 207 x 97 B, `XlsPCAction` 64 x 16 B.
> - Others include XlsChar, XlsNPC, XlsBoss, XlsDropItem, XlsQUEST, XlsProjectile,
>   XlsSetItem, XlsPCStatUp, XlsWorldMap, XlsMix, XlsParticle.
> - Recover field meanings from binary accessors, e.g. `CMvTitleMgr::LoadSubType`,
>   `LoadItemQulity`, `LoadCompleteValue`, `LoadConditionType`, `LoadRewordItemTID`
>   — these read specific field offsets and name them.
>
> Process: for each table, derive field offsets from accessor call sites, define a
> typed struct, and assert record counts against the real files. Prefer generating
> repetitive code over hand-writing 29 near-identical parsers.
>
> Done when: every `Xls*` and `Str*` table has a typed accessor, each has a test
> asserting its record count and at least one spot-checked field against the real
> file, unnamed fields are explicitly marked unknown, and `cargo test` passes.

---

## Suggested order

A, B, C, E can run in parallel. D depends on nothing but overlaps C for the intro
cutscene, so start D after C's opcode table exists. Gameplay systems (combat,
inventory, quests) come after E and are not yet scoped here.
