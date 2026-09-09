> Historical planning document. For current status and portable contributor instructions, see [the public roadmap](../docs/NATIVE-ROADMAP.md).

# Zenonia 3: Deconstruct the ARMv7 App, Rebuild Natively (No HLE)

Goal: retire the touchHLE/emulation path entirely and ship a native iOS build that
reads the original assets directly and reimplements the game logic.

This roadmap is written against measured facts from this checkout, not estimates.
Everything in "Ground truth" was verified on 2026-08-21/22.

## Reproducible native build (2026-09-07)

From the repository root, generate the independent native target:

```sh
xcodegen generate --spec native-ios/native-project.yaml
DEVELOPER_DIR=/Applications/Xcode-beta.app/Contents/Developer xcodebuild -project native-ios/Zenonia3Native.xcodeproj -scheme Zenonia3Native -configuration Release -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' -derivedDataPath build/native/reproducible CODE_SIGNING_ALLOWED=NO build
```

For a device compile, use `-sdk iphoneos -destination 'generic/platform=iOS'`
and a separate derived-data directory. Both builds have been verified unsigned;
this does not establish signing, installation, or phone gameplay. The project
requires the existing local `ios-launcher/Zenonia3.z3pkg`, Rust iOS targets,
Xcode and XcodeGen. It invokes Cargo on every build so changes to any native
module are checked. Bundle identity remains `com.bryce.zenonia3native`;
physical delivery must match the intended installed app and preserve its saves.

The older ground-truth counts and format descriptions below are historical.
Current PZA/PZF layout evidence is in `diagnostics/re/pzf-indexed-layout-20260907.md`.
Current verification and remaining acceptance gates are in
`diagnostics/baseline/20260907/VERIFICATION.md`.

---

## Ground truth (measured)

Original payload: `build/evidence/guest-package/Payload/zenonia3.app`, 25 MB, 1739 files.

| Format | Count | Status |
| --- | --- | --- |
| `.zt1` (zlib container: GXL tables, GST strings) | 708 | decoder done |
| `.pzx` (tile/sprite atlas, RLE + RGB565 palette) | 338 | decoder done |
| `.mpl` (per-asset companion, purpose unknown) | 214 | NOT decoded |
| `.png` | 193 | native |
| `.pzd` (indexed sprite frames) | 108 | decoder done |
| `.mp3` / `.caf` | 76 | native playback |
| `.ptc` | 56 | NOT decoded |
| `.pzf` (action -> image index table) | 19 | header decoded |
| `.pza` (action -> frame index, 33 records) | 4 | header decoded |

Binary: 821 exported text symbols. Logic concentrates in a small class set:
`CMvCharacter` 59, `CMvMap` 48, `CMvPlayer` 31, `CMvObject` 27, `CMvItem` 20,
`CMvFairy` 15, `CMvGame` 14, `CMvQuest` 12, `CMvSkill` 9. The rest is
container/singleton boilerplate (`CGsArray` 118, `CGsSingleton` 108).

Design data is fully machine-readable today via the existing GXL parser:
`XlsItem` 1000 records x 47 B, `XlsMap` 256 x 49 B, `XlsSkill` 207 x 97 B,
`XlsPCAction` 64 x 16 B, plus 25 more tables and 25 `Str*` string tables.

Current port: 2095 lines Rust + 717 lines Obj-C, 22 FFI entry points, 18 tests.

**Read this honestly:** asset decoding is largely solved; game logic is barely
started. The port today is a renderer and a movement box, not a game.

---

## Phase 0 — Lock the evidence base (prerequisite)

The disassembly artifacts used for prior findings lived in `/tmp` and were lost
between sessions. That must not happen again.

- Commit `nm` + full Thumb disassembly under `native-port/diagnostics/re/`.
- Record a SHA-256 of the original binary and of each parsed asset used in tests.
- Add a `make re-artifacts` style script so any session can regenerate identically.

Exit: a fresh checkout can reproduce every RE claim without network or /tmp.

## Phase 1 — Finish the container formats

Three formats remain undecoded, and one of them is blocking correct terrain.

1. `.mpl` (214 files). Leading suspect for the unresolved `0x100` terrain flag.
   Known: `map/001.mpl` header reads 816/14/349/684, is not zlib, and is NOT a
   tile map. Decode via `CGsPzxResourceMgr::GetMPLFilePath` (0x48e28) call sites.
2. `.pza` (4 files). Header confirmed: `PZA\x01`, 33 records, u32 offset table,
   zlib payload. `CGxPZA::GetFrameIndex` (0xc74c4) reads a u16 from a table at
   `+0x14` bounds-checked against `+0x18`. This is the action->frame lookup.
3. `.pzf` (19 files) and `.ptc` (56 files). PZF header is decoded; finish the
   variable-length frame records. PTC is untouched.

Exit: every byte of all 1739 files is either parsed or explicitly classified as
unused, with a per-format round-trip test.

## Phase 2 — Resolve the two open rendering defects

Both are currently visible on screen and neither is a guess.

- Terrain flood: 987 of 1376 cells in `map_001` are `0x0100`. Verified via
  `CMvMap::GetAttrib` (0x3d1bc) that low byte = tile index, high byte = attribute.
  Ruled out by rendering: full u16, value-1, value-256, low-else-high. Resolve
  through `.mpl` or `GetCommonPzxFramePtr` (0x78a14).
- Sprite animation: armor/hand/weapon are pinned to frame 0 as a symptom patch.
  Replace with real PZA/PZF-driven action selection once Phase 1.2 lands.

Exit: a golden-image test renders `map_001` and the player, diffed against a
reference capture, with tile-0 share below 20 percent.

## Phase 3 — Lift the data model

Turn the 29 `Xls*` tables and 25 `Str*` tables into typed Rust structs with
field names recovered from binary accessor offsets. This is mechanical and
parallelizable, and it is where the game actually lives: items, drops, skills,
quests, NPCs, maps, PC stat curves.

Exit: every table is typed, indexed, and covered by a test asserting record
counts against the real files.

## Phase 4 — Reimplement game systems

Port logic class by class, smallest dependency first. Suggested order:

1. `CMvMap` — collision, attributes, portals, screen positioning.
2. `CMvObject` / `CMvCharacter` — entity base, action state machine, animation.
3. `CMvPlayer` — stats, movement, input.
4. `CMvItem` + inventory/equipment.
5. `CMvSkill`, `CMvQuest`, `CMvFairy`, shop/menu systems.

Rule: each class ships with tests derived from the real tables, and no system is
marked done on compilation alone.

## Phase 5 — Native shell and parity

Replace the placeholder UIKit view controller with a real renderer (Metal or
SpriteKit), wire audio, saves, and input, then run side-by-side parity captures
against the legacy runtime for a fixed scripted sequence.

Exit: the HLE path can be deleted without losing behavior.

---

## Sequencing note

Phases 1 and 3 are independent and can run in parallel. Phase 2 depends on 1.
Phase 4 depends on 3. Phase 5 depends on everything.

## Non-goals

- No redistribution of copyrighted assets. Tests read from the local recovered
  payload only.
- No speculative rewrites. Every behavioral change cites a binary address, a byte
  layout, or a rendered diff.
