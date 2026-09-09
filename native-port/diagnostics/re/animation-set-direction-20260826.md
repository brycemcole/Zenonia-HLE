# CMvObject animation-set and direction-code semantics

Recovered 2026-08-26 from the ARMv7 slice
(`native-port/diagnostics/re/z3-armv7.thin`) with llvm-objdump Thumb
disassembly. This is the first proven link between the object direction field
and the PZX image rows, and it supersedes part of the "unresolved" section of
`animation-direction-20260824.md`.

## Functions

| Address | Role |
| ---: | --- |
| `0x3d4dc` | `CMvObject::GetAni` — returns `[[obj+0xc] + 8] + [obj+0x10] * 4` (current frame slot in the animation table at `+0xc`, indexed by `+0x10`) |
| `0x3d508` | direction-code decoder — maps `[obj+0x18]` ∈ `0xbf..=0xc7` to index `0..=8` (`code - 0xbf`); every other value maps to `0` via the `0xbf` fallthrough |
| `0x3d574` | layer resolution — computes PZX rows from `[obj+0x724] + dir_index * 6` and iterates 6 layers |
| `0x3d6d8` | second layer-resolution entry — same formula, loops layers `2,1,0`, then calls into the `0x3d684` loop (`0..6`) |
| `0x3d8ec` | `SetAniType(obj, value)` — stores `value` to `[obj+0x724]` |
| `0x3d90c` | timed-state tick — when `[obj+0x724] == 2` and `[obj+0x17a] != 0`, decrements the u16 timer at `[obj+0x728]` (default `0x28` = 40); on expiry calls `SetAniType(obj, -1)` |
| `0x3db00` | constructor tail — sets `[obj+0x72a] = 0` and `[obj+0x724] = -1` |
| `0xba514` | PZX frame accessor — bounds-checks `image_index < u16[mgr+0xc]` and `row < u16[mgr+0xa]`, computes `data = [mgr] + 0xa + u16[mgr+0xc] + u16[mgr+8] * row + u16[[mgr+4] + image_index*2]`; on violation sets status `0x100` at `[mgr+0x10]` and returns 0 |

## Proven model

1. Each object carries a 9-way direction code at `[obj+0x18]`. Valid codes are
   the contiguous range `0xbf..=0xc7`; the decoder at `0x3d508` converts them
   to `0..=8`. The compass meaning of each code is NOT yet proven.
2. Each object carries an animation-set base at `[obj+0x724]`
   (`-1` = none, `2` = a timed state with a 40-tick u16 timer at
   `[obj+0x728]`, expiring back to `-1`).
3. PZX image rows are addressed as `base + dir_index * 6 + layer` with
   `layer ∈ 0..6`. The 6-layer iteration at `0x3d574`/`0x3d6d8` matches the
   6 stacked equipment layers (body, armor, hand, weapon, ...) observed in the
   renderer. This is the mechanism the current frame-0 pinning patch stands in
   for.
4. The PZX accessor `0xba514` is the same accessor already used by the map
   renderer, and its failure status value is `0x100` — the same constant as
   the unresolved terrain attribute flag in `ROADMAP.md` Phase 2. A failed
   frame lookup returning `0x100` is one candidate explanation for terrain
   cells rendering with attribute `0x0100`; not yet confirmed.

## Follow-up trace (same session)

- `CMvObject::DoChangeActionLoad(int, EnumDir)` at `0x3d270` is a base-class
  stub (`bx lr`); subclasses carry the real implementation.
- `CMvBattleObject::GetAttackDir` at `0x3d354` returns an `EnumDir` stored at
  `[obj+0x180]` — a second direction field alongside `[obj+0x18]`.
- The function at `0x3dd88` special-cases direction code `0xbf` (index 0):
  a 6-iteration layer loop reads per-layer offsets from two tables
  (`[tbl + i*8]`, `[tbl + (2i+1)*4]`), writes `[obj+0x6f8] = -1`, sets
  `[obj+0x720]` to `2` or `3` depending on a counter vs `2`, and calls the
  vtable `+0x50` method per layer. Direction `0xbf` therefore has distinct
  first-class behavior, consistent with it being a default/idle-facing code.
- The dispatcher around `0x3df00` switches on raw direction codes (`0xc3`,
  `0xc4`, ...): code `0xc4` combined with `[obj+0x138] != 0` triggers a
  special action through the `0x3d944` path (the same region that owns the
  `[obj+0x724]` timed state). Direction codes are thus also behavior keys,
  not just animation indices.
- `CMvCharacter::IsSafeZone(EnumDir)` at `0x97378` ignores its `EnumDir`
  argument entirely, so it yields no mapping information.

## Not yet proven

- The compass orientation of direction codes `0xbf..=0xc7`. The write side
  (joystick/movement input → `[obj+0x18]`) is inlined and not yet located;
  candidate search spaces are the `CMvMap`/`CMvGame` movement procs and
  `CMvPlayer::DoUpdateEachClass`.
- Where `[obj+0x180]` (attack dir) is written and how it relates to
  `[obj+0x18]`.
- The full set of valid `[obj+0x724]` values and their per-class bases.

## Implementation

`native-port/src/animation_player.rs` exposes
`direction_index_for_code` and the `ANIMATION_SET_*` constants with the exact
decoder semantics (out-of-range codes return `None`; the binary's fallthrough
to index `0` for the `0xbf` compare chain is represented by `0xbf` itself
mapping to `0`). Tests in `native-port/tests/animation_player.rs` assert the
full code range and rejection behavior.
