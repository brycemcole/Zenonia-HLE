# Map opcode-27 selector resolution (2026-09-07)

Read-only. Binary plus full shipped-corpus proof. No source files modified.

## Answer

Selector 1 in `map/001_001.zt1` is **graphics 101, character table row 3, tile
(38,17), height 0** - the first 20-byte record in file order. It is **not**
graphics 141.

The index is **one-based over all 20-byte records in the section walk**, not
zero-based, and not restricted to category-1 NPCs. Zero is reserved for the
player by the `cbnz` at `0x4fe44`, which is exactly why the actor space starts
at 1.

## Correction to prior phrasing

Both quest-2 branches in `map/001_001.zt1` target the same label. Instructions
2 and 5 are `op2 (3,2),(3,1)` and `op2 (3,2),(3,2)`, and both are followed by
`op11 (3,1)` at word offsets 21 and 33. My earlier "different path" wording was
wrong; the accepted and ready states converge on label 1.

## Resolver arithmetic (0x4d5d4)

```
0x4d5d6  cmp.w  r1, #0x3e8      ; >= 1000 passes through unchanged
0x4d5e8  ldr    r3, [pc, #0x20] ; GOT 0x175134 -> game root
0x4d5f4  ldr.w  r3, [r3, #0x214]
0x4d5f8  ldr    r3, [r3, #0x1c] ; category array base
0x4d5fa  add    r3, ip          ; ip = 0x1c * category
0x4d5fc  add.w  ip, ip, #0x1c   ; stride 0x1c
0x4d600  ldr    r3, [r3, #8]    ; count at +8
0x4d602  adds   r0, r0, r3      ; accumulate
0x4d604  cmp    lr, r2          ; loop while category < r2
0x4d608  adds   r0, r0, r1      ; + within-category index
```

So the resolved value is `sum(counts of categories below r2) + r1`, a flattened
index across category lists. `0x4fe40` then tags it `(index << 16) | 0xff03`.
This container is distinct from the per-map object lists at `+0x6c`/`+0x70`
with stride `0x10` used by `0x88b4c` and `0x8a83c`; the strides (`0x1c` vs
`0x10`) and count offsets (`+8` vs `+0x70`) do not match, so the two must not be
conflated.

`0x8a7b4` dispatches on the low signed byte of its packed argument: 0 routes to
the singleton actor at `[[global]+8]`, 2 routes through the `>= 0x3e8` handle
path, and the default falls to `0x88b4c`, which scans a category list comparing
`ldrsh [r4,#6]` against the requested id.

## Corpus proof (decisive)

Parsed all shipped maps with the documented layout: header 24 bytes, metadata
`count * 10`, then per layer an 8-byte header (19-byte count, 20-byte count),
`width * height * 2` cell bytes, the 19-byte records, then the 20-byte records.
Category is the u32 at record bytes 6..9; graphics id is bytes 0..1; table row
is bytes 14..15.

58 map scripts have both a parsed map and at least one opcode-27:

| Hypothesis | Violations |
| --- | ---: |
| 1-based over all 20-byte records | **0** |
| 0-based over all 20-byte records | 19 |
| 1-based over category-1 NPCs only | 24 |
| 0-based over category-1 NPCs only | 34 |

Only one hypothesis survives. The 0-based variant fails because 19 scripts
select exactly the record count: `010_002`, `010_004`, `010_005` and `025_001`
all use selector 12 against 12 records, `076_001`/`076_002` use 13 against 13,
`094_002` uses 11 against 11. Under 0-based indexing every one of those reads
past the end. Under 1-based indexing they address the final record exactly, and
the bound is tight - saturation is what a one-based index predicts and a
zero-based index forbids.

The category-1-only variants fail badly: `010_002` selects 12 where the map has
just one category-1 NPC, and `006_002` selects 8 against one. The selector
plainly spans non-NPC records too.

## map/001_001 records in selector order

| Selector | Graphics | Table row | Category | Tile | Height | Hidden |
| ---: | ---: | ---: | ---: | --- | ---: | ---: |
| 1 | 101 | 3 | 1 | 38,17 | 0 | 1 |
| 2 | 141 | 2 | 1 | 34,17 | 20 | 1 |
| 3 | 140 | 4 | 1 | 36,19 | 0 | 1 |
| 4 | 126 | 10 | 1 | 32,21 | 0 | 1 |

This reproduces the four-NPC table in `npc-placement-loading-20260907.md`
exactly, including the height-20 marker on graphics 141, which confirms the walk
order is the same one that note recorded. Graphics 141 is selector **2**.

The intro reveal at instruction 10 (`op27 (3,1)`) therefore targets graphics
101 / row 3 at tile (38,17), and the following `op31 (3,34),(3,17),(3,2)` and
`op36 (2,1)` apply to that actor. All four records carry byte 19 = 1
(initially hidden), consistent with a scripted reveal.

## Static facts vs. unknown live state

Proven statically:

- resolver arithmetic, stride `0x1c`, count at `+8`, handle tag `0xff03`;
- zero reserved for the player at `0x4fe44`;
- record layout and the four map/001 records;
- the four-way hypothesis test over 58 scripts, with a unique survivor;
- selector 1 names graphics 101, selector 2 names graphics 141.

Not determined here:

- the runtime category-count values in the `+0x214` table, which decide the
  flattened handle actually produced; only the within-category ordering is
  proven from the file;
- whether any live path reorders records after load, though the corpus bound
  holding at exactly `count` across 19 independent maps makes reordering that
  preserves cardinality the only possibility consistent with the data;
- the meaning of graphics 101 row 3 as a named character, which needs the
  character table rather than the map.
