# Map-frame correlation — 2026-08-23

## Result

The visible spray is not explained by a shifted cell offset, a high-byte frame
decode, a frame-range filter, or a tail/object visibility flag. The map loader
has a variable-length layout: a 24-byte six-word header, `meta_count * 10`
bytes of metadata, then one variable-length section per stored layer. Each
section is an 8-byte pair of record counts, `width * height` little-endian
`u16` cells, `19 * count19` bytes, and `20 * count20` bytes. The cell low byte
selects the PZX frame; the high byte is an attribute.

This exact section walk reaches EOF for maps 014, 015, 150, 156, 205, and 206.
The old fixed offset 36 is inside metadata on maps with `meta_count > 0` and
four bytes into the first section header on maps with `meta_count == 0`; offset
24 is the section header only for `meta_count == 0` and is before metadata on
the other maps. Both fixed interpretations are therefore rejected by binary
structure, independent of rendering appearance.

The target-looking tiles are real selected cells in the correct arrays. A
defensible interim draw rule is: parse the variable sections, draw low-byte
nonzero cells in section order (0, 1, 2), and keep high-byte attributes out of
the frame index. L0-only is useful and safe as a diagnostic/isolation mode, but
it is not a complete semantic fix: maps 014/015 put the target-looking frames
in L0, while maps 150/156 put legitimate symmetric indoor overlays in L1 and
their room underlay in L2.

The executable diagnostic is
[`map-frame-correlation-20260823.py`](map-frame-correlation-20260823.py).
Its machine-readable output is
[`map-frame-correlation-summary.json`](../../../build/native/room-diffs/frame-correlation/map-frame-correlation-summary.json)
and the per-cell evidence is in
[`map-frame-correlation-target-cells.csv`](../../../build/native/room-diffs/frame-correlation/map-frame-correlation-target-cells.csv).

## Loader and binary evidence

The ARMv7 map constructor at `0x6f020` copies 20 bytes from the temporary
header into the map object at `this + 4`, then copies the sixth word at
temporary `+0x14` into `this + 0x2c`. It uses that word as a count and copies
`count * 10` metadata bytes from temporary `+0x18`. This is the 24-byte header
plus metadata rule (`z3-armv7.asm:186944-187015`). The section parser at
`0x6ed24` copies an 8-byte count header, copies the cell array at two bytes per
cell, then walks 19-byte and 20-byte record arrays (`z3-armv7.asm:186604-186628`,
`186629-186667`, and `186668-186704`).

The resulting offsets and complete section walks are:

| map | dimensions | tileset | meta | expanded bytes | section `(header, cell, end; count19,count20)` |
| ---: | ---: | ---: | ---: | ---: | --- |
| 014 | 49×36 | 003 | 7 | 13,146 | L0 `(94,102,3915;15,0)`, L1 `(3915,3923,9344;87,12)`, L2 `(9344,9352,13146;14,0)` |
| 015 | 43×46 | 003 | 8 | 14,271 | L0 `(104,112,4258;10,0)`, L1 `(4258,4266,10041;81,14)`, L2 `(10041,10049,14271;14,0)` |
| 150 | 30×22 | 100 | 1 | 4,837 | L0 `(34,42,1400;2,0)`, L1 `(1400,1408,3319;29,2)`, L2 `(3319,3327,4837;10,0)` |
| 156 | 30×25 | 100 | 1 | 6,387 | L0 `(34,42,1884;18,0)`, L1 `(1884,1892,4689;63,5)`, L2 `(4689,4697,6387;10,0)` |
| 205 | 43×46 | 030 | 0 | 7,952 | L0 `(24,32,3988;0,0)`, L1 `(3988,3996,7952;0,0)` |
| 206 | 49×36 | 030 | 0 | 7,096 | L0 `(24,32,3560;0,0)`, L1 `(3560,3568,7096;0,0)` |

`CMvMap::GetAttrib` computes the row-major cell address and returns byte
`+1` (`z3-armv7.asm:102459-102487`). `CMvLayerData::AddAttrib` and
`DelAttrib` modify that same byte (`z3-armv7.asm:118825-118843`), and the
bridge/door attribute helpers test bits `0x20`, `0x04`, and `0x01`
(`z3-armv7.asm:118760-118820`). This is collision/movement metadata, not a
tile flip or another frame byte.

## Exact target-looking cells

The selected PZX frames are visibly bullseye/marker-like in resource 003
(frames 26 and 36; see
[`map-frame-correlation-tileset003-all.png`](../../../build/native/room-diffs/frame-correlation/map-frame-correlation-tileset003-all.png))
and blue/brown eye-orb-like in resource 100 (frame 182; see
[`map-frame-correlation-tileset100-selected.png`](../../../build/native/room-diffs/frame-correlation/map-frame-correlation-tileset100-selected.png)).
All coordinates below are `(x,y)` in the decoded cell array; the listed `u16`
is exactly the source value.

| map | layer | frame / attribute / u16 | exact cells |
| ---: | ---: | --- | --- |
| 014 | 0 | 26 / 0 / `0x001a` | `(26,6)`, `(20,8)`, `(25,8)`, `(25,9)`, `(29,10)`, `(33,12)`, `(35,15)`, `(35,18)`, `(36,20)`, `(37,22)`, `(37,23)`, `(38,25)`, `(39,29)`, `(39,30)`, `(39,31)`, `(39,32)`, `(39,33)` |
| 014 | 0 | 36 / 1 / `0x0124` | `(30,0)`, `(18,1)`, `(26,1)`, `(34,4)`, `(9,33)`, `(5,35)`, `(17,35)` |
| 015 | 0 | 26 / 0 / `0x001a` | `(18,9)`, `(18,10)`, `(18,11)`, `(17,13)`, `(17,14)`, `(8,19)`, `(9,21)`, `(11,30)`, `(11,31)`, `(12,33)`, `(11,35)`, `(11,36)`, `(12,38)`, `(12,39)`, `(12,40)`, `(12,41)` |
| 150 | 1 | 182 / 0 / `0x00b6` | `(19,10)`, `(21,10)`, `(19,11)`, `(21,11)` |
| 156 | 1 | 182 / 0 / `0x00b6` | `(13,12)`, `(15,12)`, `(13,13)`, `(15,13)` |

The marker-looking count is 24 cells on map 014, 16 on map 015, and 4 each on
maps 150 and 156. In 014/015 they are in the dense L0 terrain and form short
routes/stacks alongside ordinary frames 22/24/35. In 150/156 the frame-182
cells are two separated 2×2 sets with matching coordinates and zero-valued
left/right neighbors, which is structured room content rather than a random
decode scatter. Their source cells are not present in any 19/20-byte record.

## Layer and record correlation

Correct-layout nonzero/zero counts (low-byte zero means an empty visual cell)
are:

| map | L0 | L1 | L2 |
| ---: | ---: | ---: | ---: |
| 014 | 1641 / 123 | 247 / 1517 | 0 / 1764 |
| 015 | 1594 / 384 | 166 / 1812 | 0 / 1978 |
| 150 | 264 / 396 | 33 / 627 | 402 / 258 |
| 156 | 261 / 489 | 36 / 714 | 503 / 247 |

The selected exact renders are available as
[`map-frame-correlation-map-014-exact-all-skip.png`](../../../build/native/room-diffs/frame-correlation/map-frame-correlation-map-014-exact-all-skip.png),
[`map-frame-correlation-map-015-exact-all-skip.png`](../../../build/native/room-diffs/frame-correlation/map-frame-correlation-map-015-exact-all-skip.png),
[`map-frame-correlation-map-150-exact-all-skip.png`](../../../build/native/room-diffs/frame-correlation/map-frame-correlation-map-150-exact-all-skip.png),
and [`map-frame-correlation-map-156-exact-all-skip.png`](../../../build/native/room-diffs/frame-correlation/map-frame-correlation-map-156-exact-all-skip.png).
They show coherent L0 outdoor terrain, sparse L1 additions, and zero L2 for
014/015. For 150/156, L2 supplies the dense maroon/brick room underlay (frame
187 is a representative frame) and L1 supplies the four frame-182 cells. L1
of map 156 also has 24 frame-187 perimeter cells, so even an indoor
frame-specific L1 drop would remove legitimate room trim. The old contact sheet
[`contact.png`](../../../build/native/room-diffs/layer-mask-crops/contact.png)
is consistent with this: outdoor bullseyes are already in L0, while indoor
upper sections add structured room pieces.

The record arrays are consumed by the section loader immediately after the
cell array. Their counts are substantial on L1 (014: 87×19 + 12×20; 015:
81×19 + 14×20; 150: 29×19 + 2×20; 156: 63×19 + 5×20). The parser's record
allocation loops use each record's first u16 as its resource selector; those
selectors contain no target frame 26/36/182. A few equal byte pairs occur at
later packed coordinate/attribute fields, so raw-byte absence is not being
claimed. The records may drive separate objects, but they do not supply the
target cell sprites or provide an evidenced visibility gate for them.

## Falsifiable hypothesis tests

| candidate rule | verdict | evidence |
| --- | --- | --- |
| Start cells at offset 36 | Rejected | It lands in metadata when `meta_count > 0` and four bytes into the first 8-byte section header when `meta_count == 0`; it cannot complete the loader’s count/cell/record walk. |
| Start cells at offset 24 for every map | Rejected | It is before metadata when `meta_count > 0` (maps 014/015/150/156) and ignores `meta_count * 10`; the first cells are 102/112/42/42, not 32. |
| High byte is frame, low byte is attribute | Rejected | Runtime accessor returns byte `+1` as attrib; target cells decode to ordinary low frames 26/36/182 and attrs 0/1. |
| Target frames are a reserved contiguous range | Rejected | Their IDs span 26/36 in PZX 003 and 182 in PZX 100; each has ordinary neighboring frame usage and valid frame-table range. |
| Attribute bits request flips | Rejected | Target cells have only attrs 0 and 1; runtime attribute helpers use collision bits, with no flip transform. |
| Object/tail records gate target-cell drawing | Rejected as the cell-sprite source | The loader uses record first-u16 resource selectors; target frames 26/36/182 are absent there. Later packed fields can coincidentally equal those values, so the exact object semantics remain unknown. |
| Drop all L1/L2 | Not semantically proven | It suppresses indoor frame-182/L2 pieces, but also removes the structured room underlay; outdoor marker cells remain because they are L0. |

## Recommended rule and remaining unknowns

Use the exact variable section walk above. For visual output, decode each
cell as `frame = u16 & 0xff`, `attr = u16 >> 8`, skip low-byte zero on visual
sections, and draw nonzero sections in stored order 0 → 1 → 2. This removes
the blue frame-0 flood and the offset-induced fragments while preserving the
indoor L2 room and L1 structure. L0-only can remain an explicit diagnostic
mode while live integration is stabilized; no evidence supports promoting it
to the final renderer rule.

What remains unknown is the semantic name of each 19/20-byte record class and
whether the outdoor frame-26/frame-36 cells are intended gameplay fixtures,
editor markers, or another map decoration. A frame-specific removal filter is
therefore not evidence-backed: it would remove genuine cells from the source,
and no shared map/layer/attribute predicate separates them from neighboring
terrain. Resolving that distinction requires original runtime screenshots or
code/data that consumes the records; the current binary evidence does not
justify a production filter.
