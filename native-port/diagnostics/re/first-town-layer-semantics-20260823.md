# First-town layer semantics

Date: 2026-08-23

The standalone renderer is `native-port/diagnostics/render_room_layers.py`. It was run against the real guest payload with:

```text
python3 native-port/diagnostics/render_room_layers.py
```

The metric record is `build/native/room-diffs/forensics/metrics.json`. The contact sheets are `rooms-contact-sheet.png`, `backgrounds-contact-sheet.png`, `composites-contact-sheet.png`, and `underpaint-contact-sheet.png` in that directory. The live screenshots used as visual targets were `build/native/room-diffs/live-map015-town.png`, `live-map150-house.png`, and `live-map156-shop.png`.

## Direct asset evidence

The expanded layout header is nine little-endian u32 words. The first six are version, section count, width, height, tileset/resource ID, and section spacing. The selected layouts are:

| map | role from XlsMap | dimensions | sections | PZX resource | background ID | footer | tail bytes | layer low-byte-zero cells |
| --- | --- | ---: | ---: | ---: | ---: | --- | ---: | --- |
| 014 | Town of Delfoy Entrance | 49x36 | 3 | 003 | 206 | `08010001` | 12812 | 129 / 1690 / 1472 |
| 015 | Town of Delfoy | 43x46 | 3 | 003 | 205 | `4b014c01` | 13973 | 373 / 1779 / 1719 |
| 150 | Chief of Delfoy's House | 30x22 | 3 | 100 | 0 | `00010001` | 4617 | 396 / 619 / 569 |
| 156 | Delfoy Shop | 30x25 | 3 | 100 | 0 | `00010001` | 6387 | 489 / 665 / 571 |
| 205 | Misty Woods Floor | 43x46 | 2 | 030 | 0 | `00000000` | 7740 | 1667 / 1900 |
| 206 | Misty Woods Floor | 49x36 | 2 | 030 | 0 | `00000000` | 6860 | 1494 / 1687 |

XlsMap rows 14 and 15 identify background IDs 206 and 205. Their bottom-layer and sort-layer fields are both 1. Rows 150 and 156 identify no background and have those fields at 0. Rows 205 and 206 are two-section background layouts, not three-section room layouts.

PZX frame 0 is a fully opaque blue tile in resource 003 (`24,145,246`) and 030 (`0,145,246`), and a fully opaque maroon tile in resource 100 (`106,40,82`). The decoded PZX sets contain 255, 181, and 250 frames respectively. Every low-byte frame selected by these six layouts is in range; the renderer observed zero invalid frame cells.

SHA-256 values:

| asset | SHA-256 |
| --- | --- |
| `map/014.zt1` | `36b95b3b5607bce57a4eef889a500de4ba337f0d75d4dd375b0c16aa1c951459` |
| `map/015.zt1` | `3ba7367715160863bb5a71bddc04fef4fc8086fe95da8df1dc910c7c2a264532` |
| `map/150.zt1` | `16b37b5c6374491b409fadcdf1b8ab67c0e4557b255ffb1f03f6ee24e502748e` |
| `map/156.zt1` | `8d7c91a22874a2bed9585ca160470616a6102d69607a65929bbf23be085a4b26` |
| `map/205.zt1` | `b20ac6d63d3834c6aa7de72a4fda5310109271d504fe05906b9f5b4915de21b6` |
| `map/206.zt1` | `8ce936aae4153093810a31f829099016d847f671b5e30af413cab39199aa06c7` |
| `map/003.pzx` | `1d1bdc82eccd8ecc27c2edeedd97a8073615a8ba9335cd9babd467247ccb1c4a` |
| `map/030.pzx` | `75a7d87cd810914ae4182f2879800aefab322f059e2f32e5cbc8efaf3f8bb634` |
| `map/100.pzx` | `dba7ff97f1e1212220470031f36fe2e1d68329bf71f365e104cb60ba19ccc829` |

## Layer-zero sentinel result

The renderer was run with low-byte-zero either drawn as PZX frame 0 or skipped on every selected section. A draw/skip difference is therefore a direct measurement of the frame-0 flood, not a change to the source map.

| map | l0 draw: frame-0 / blue / maroon / opaque | l0 skip: frame-0 / blue / maroon / opaque / transparent |
| --- | --- | --- |
| 014 | 33024 (7.31%) / 46085 (10.21%) / 0 / 93.22% | 0 / 13061 (2.89%) / 0 / 85.91% / 14.09% |
| 015 | 95488 (18.86%) / 100961 (19.94%) / 0 / 97.55% | 0 / 5473 (1.08%) / 0 / 78.70% / 21.30% |
| 150 | 101376 (60.00%) / 0 / 41390 (24.50%) / 93.92% | 0 / 0 / 998 (0.59%) / 33.92% / 66.08% |
| 156 | 125184 (65.20%) / 5280 (2.75%) / 50932 (26.53%) / 98.34% | 0 / 5280 (2.75%) / 1054 (0.55%) / 33.14% / 66.86% |

The exact draw/skip changed pixels for l0 are 33024 (7.31%), 95488 (18.86%), 101376 (60.00%), and 125184 (65.20%) for maps 014, 015, 150, and 156. Frame 0 is opaque in all three resources, so drawing low byte zero cannot represent an empty cell. The high byte is not the frame index: ARMv7 `CMvMap::GetAttrib` at `z3-armv7.asm:102459` computes the map-cell address, doubles the cell index, then returns the byte at offset `+1`. The low byte is the tile/frame selector and the high byte is an attribute byte.

## Which upper section sprays tiles

All upper-layer tests used low-byte-zero skipped. Changed pixels are compared against l0 alone:

| map | l0 -> l0+1 | l0 -> l0+2 | l0+1 -> l0+1+2 | l0+2 -> l0+1+2 |
| --- | ---: | ---: | ---: | ---: |
| 014 | 15261 (3.38%) | 56423 (12.49%) | 56423 (12.49%) | 15261 (3.38%) |
| 015 | 35133 (6.94%) | 49592 (9.79%) | 49337 (9.74%) | 30358 (6.00%) |
| 150 | 9558 (5.66%) | 19505 (11.54%) | 19396 (11.48%) | 8715 (5.16%) |
| 156 | 18863 (9.82%) | 39906 (20.78%) | 39906 (20.78%) | 16348 (8.51%) |

Layer 2 is the larger contributor to isolated tiles in the live indoor captures: approximately 2.0x layer 1 on map 150 and 2.1x on map 156. It is also larger on map 015. This establishes a rendering rule, not an unrecovered semantic name: low-byte zero must be skipped on layers 1 and 2, and layer 2 must not be blindly treated as an ordinary opaque base layer. The binary evidence proves three stored sections for 014/015/150/156, but does not yet prove whether each upper section is a normal tile plane, object/overlay plane, or a sort-specific role.

## Background underpaint test

The requested candidate policy was tested separately: background layer 0 draws PZX frame 0 under every cell, then nonzero layer-0 cells replace it; layer 1 contributes only nonzero cells. This is not the same as the ordinary `draw` variant, which only draws frame 0 in cells whose map value is zero.

| composition | current l0-skip transparent/black pixels | background-layer-0-underpaint transparent/black pixels | changed pixels |
| --- | ---: | ---: | ---: |
| room 014 + background 206 | 48147 (10.66%) | 0 (0%) | 48147 (10.66%) |
| room 015 + background 205 | 46663 (9.22%) | 0 (0%) | 46663 (9.22%) |

The underpaint background outputs are fully opaque and blue-classified at 100%. The resulting composites retain the room tiles and replace the black holes with the blue background texture. This is the evidence-backed background candidate for the core renderer; the exact camera/scroll treatment still belongs to integration. ARMv7 has direct accessors for XlsMap table 8 fields: `GetBackgroundMapID` at `z3-armv7.asm:186150` reads field 3, `GetBackgroundMapScrollTypeBottomLayer` at `:186133` reads field 4, and `GetBackgroundMapScrollTypeSortLayer` at `:186116` reads field 5.

For indoor maps, the separate nonzero-only frame-0-under-selected test leaves the outside transparent by construction. It changes map 150 from 33.92% opaque to 40.00% opaque and map 156 from 33.14% to 34.80% opaque. It does not resolve the indoor black outside and is not a replacement for the l0-skip base rule.

## Black holes and checkerboard floor

The large black rectangular holes in `composite-room-015-background-205-l0-skip.png` are mostly empty map cells, not invalid frame indices. For example, room cell `(37,37)` is `0x0100`: low byte 0, high attribute 1. At the same cell, background 205 layer 0 and layer 1 are both `0x0000`. With low-zero skipped, no source pixel owns the 16x16 cell, so it is transparent and displays black in the RGBA viewer. The large map-015 zero-cell components include a 201-cell component spanning `(7,0)` through `(37,8)` and a 97-cell component spanning `(15,37)` through `(37,45)`. The background-underpaint test fills these same locations with resource-030 frame-0 blue.

There are also smaller transparent pieces from valid nonzero PZX frames. Room cell `(10,6)` is `0x0177`, selecting resource-003 frame 119; that frame is 48/256 opaque and 208/256 palette-zero transparent. Frame 130/133 are 126/256 opaque, and frame 151 is 53/256 opaque. These are valid alpha-bearing tile frames, not evidence of an index transform. The composite's 46663 transparent pixels split into 35328 pixels from room low-zero/background-empty cells and 11335 pixels from nonzero room-frame alpha holes.

The indoor map-150 checkerboard is likewise sourced by real tile frames. Its l0 matrix alternates low-byte frames 8 and 9 (`0x0008`, `0x0009`) across the floor. Resource-100 frame 8 is 256/256 opaque; frame 9 is 96/256 opaque with 160 palette-zero transparent pixels. The black squares in `room-150-l0-skip.png` are frame-9 transparent pixels exposing the no-background indoor surface. The nonzero-only frame-0-under-selected variant replaces those holes with the maroon frame-0 underpaint; it does not indicate a bad frame-index transform. The raw high bytes on representative cells (`0x0108`, `0x0008`, `0x0009`) remain attributes while the low bytes select frames 8/9.

## Recovered rule and unknowns

The smallest recovered rule for the core renderer is:

1. For maps 014, 015, 150, and 156, decode low byte as the PZX frame index and skip low-byte-zero on layer 0, layer 1, and layer 2. Do not use the high byte as the frame index.
2. For maps 205 and 206, use layer 0 as a blue frame-0 underpaint candidate, then draw nonzero layer-0 cells and nonzero layer-1 cells. This removes the measured outdoor black holes without the all-zero blue flood of ordinary frame-0 drawing.
3. Keep map 150/156 outside transparent unless runtime evidence assigns an indoor underpaint. If frame-0-under-selected is explored, restrict it to nonzero l0 cells; it only fills PZX alpha holes and does not fill empty cells.
4. Do not blindly merge room layer 1 and layer 2 into the base. Layer 2 has the larger isolated-tile footprint in 015/150/156, but its exact sort/object role remains unknown from the recovered payload.

`GetMPLFilePath` (`z3-armv7.asm:122248`) and `GetPZXFilePath` (`:122285`) are distinct resource accessors. The PZX frame table accessor at `:202908` indexes a resource type and then frame index. The selected renders used the real map headers and PZX payloads directly; no `.mpl` remap was assumed, and no `.mpl` evidence currently establishes a different frame transform.

The native Rust files, tests, iOS project, combat, quests, and tables were not modified for this pass. Integration still needs the core renderer owner to apply the background-underpaint candidate, preserve layer ordering/scroll fields, and recover the runtime meaning of the upper sections before enabling all three sections in gameplay.
