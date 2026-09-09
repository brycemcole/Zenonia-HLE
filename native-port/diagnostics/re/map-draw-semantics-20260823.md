# Zenonia 3 map draw semantics (ARMv7 evidence)

Date: 2026-08-23
Binary: `build/evidence/guest-package/Payload/zenonia3.app/zenonia3` (original ARMv7 universal binary)
Analysis image: `native-port/diagnostics/re/z3-armv7.thin` (Thumb text VA `0x30a0`, file offset `0x20a0`)

## Concrete rule

The original foreground map tile path is:

```text
for section in [0, 1, 2]:                 // descriptor offsets 0, 0x1c, 0x38
    for each visible cell (x, y):
        low = cell_u16(x, y) & 0xff
        if low == 0:
            continue
        frame = low - 1                    // one-based map cell value
        if frame >= pzx_frame_count:
            continue
        draw(pzx_frames[frame], x, y, ...)
```

The calls are made in section order 0, then 1, then 2 by `0x6e190`. The tile draw routine does not inspect the cell high byte; the high byte is an attribute used by map/gameplay accessors, not a tile-draw visibility gate. There is no target-marker special case in this path. A cell whose low byte looks target-like selects the corresponding ordinary PZX frame after the `-1` conversion.

This is the rule for the three-section foreground map object passed through the caller below. The loader supports any section count. In particular, maps 205/206 have two sections, so a generic renderer must use the loaded section count and must not unconditionally address descriptor `+0x38` for those objects. The separate background compositor/placement path is not proven by the `0x6e190` call site; its table-driven placement metadata is recorded below.

## Map file loader: header, metadata, and cell pointer

The path builder/reader at `0x6eec8` formats `map/%03d.zt1` (literal at VA `0x158dd4`) and calls the resource read/decode helper at `0xa9ff8`. Its `sub sp,#0x24` is stack scratch for the path and output size; it is not a 36-byte map header.

The map object loader begins at `0x6f020`:

```asm
0x6f060  bl   0x6eec8                 ; expanded .zt1 base
0x6f066  str  r0,[sp,#0x24]
0x6f068  ldr  r1,[sp,#0x24]
0x6f06a  adds r0,r2,#4
0x6f06c  movs r2,#0x14
0x6f06e  blx  _memcpy                  ; expanded[0..19] -> map+4..+0x17
0x6f076  ldr  r2,[r3,#0x10]             ; map height
0x6f078  ldr  r3,[r3,#0xc]              ; map width
0x6f07a  add.w r0,r1,#0x2c              ; map+0x2c destination
0x6f07e  mul  r3,r3,r2                  ; width*height
0x6f084  add.w r1,r2,#0x14              ; expanded+20
0x6f088  movs r2,#4
0x6f08c  blx  _memcpy                  ; expanded[20] (h5) -> map+0x2c
0x6f092  ldr  r3,[r1,#0x2c]             ; h5
0x6f094  cbnz r3,0x6f09c
0x6f096  movs r2,#0x18                 ; first block offset if h5 == 0
0x6f09a  b    0x6f0d0
0x6f09c  lsls r0,r3,#1
0x6f0a0  lsls r3,r3,#3
0x6f0a4  adds r0,r0,r3                  ; h5*10
0x6f0a8  bl   0xd7838                   ; malloc(h5*10)
0x6f0b6  str  r0,[r1,#0x28]             ; metadata pointer
0x6f0ba  add.w r1,r3,#0x18              ; expanded+24
0x6f0be  blx  _memcpy                  ; expanded[24..24+10*h5)
0x6f0c6..0x6f0ce                         ; next offset = 24 + 10*h5
```

Thus the expanded header is six little-endian `u32` values at offsets 0, 4, 8, 12, 16, and 20. The sixth (`h5`) is followed by `h5` records of 10 bytes each. The first section header begins at `expanded + 24 + 10*h5`, and its first cell begins eight bytes later. The first cell is therefore:

```text
expanded + 24 + 10*h5 + 8
```

There is no universal `expanded+36` cell pointer. When `h5=0`, the first section header is at offset 24 and its first cell is at offset 32; offset 36 is already four bytes into that cell array. When `h5>0`, offset 36 is still inside the 10-byte metadata records. The exact two-section backgrounds 205/206 therefore confirm a 32-byte first-cell offset, not 36.

The section descriptor constructor at `0x6f0d0` allocates `4 + 28*section_count` bytes, stores the count in vector word 0, and constructs every descriptor with the `CMvLayerData` constructor at `0x69410`. The loop is explicit: `0x6f120` initializes the descriptor index, `0x6f126` calls the constructor, `0x6f130` advances the descriptor pointer by `0x1c`, and `0x6f13a..0x6f13e` tests the decremented section count and branches back to `0x6f120`. No loader instruction drops section 2. The section parser is called at `0x6f1b4`, then `0x6f1bc` increments the section index and `0x6f1be` advances the descriptor pointer by the same `0x1c` stride until the loaded section count is exhausted.

The per-section parser at `0x6ed24` receives the block offset as its incoming stack argument:

```asm
0x6ed2e  cmp  r3,#0
0x6ed30  mov  r6,r0                    ; descriptor
0x6ed32  mov  r4,r2                    ; width*height
0x6ed34  mov  r8,r3                    ; expanded base
0x6ed36  ldr  r5,[sp,#0x24]            ; block offset
0x6ed3e  lsls r4,r4,#1                 ; cell bytes
0x6ed40  add.w r1,r3,r5                ; expanded + block offset
0x6ed44  movs r2,#8
0x6ed46  adds r0,#4
0x6ed48  blx  _memcpy                  ; section header -> descriptor+4
0x6ed4c  mov  r0,r4
0x6ed4e  bl   0xd7838                   ; malloc(width*height*2)
0x6ed52  adds r5,#8
0x6ed54  add.w r1,r8,r5                ; expanded + block offset + 8
0x6ed58  mov  r2,r4
0x6ed5c  str  r0,[r6,#0xc]             ; descriptor cell pointer
0x6ed5e  blx  _memcpy                  ; copy all u16 cells
```

The section header is eight bytes; the cell array is `width*height` little-endian `u16`s. Later in the same parser, the two record streams are copied with strides 19 and 20 bytes. The next block offset is therefore:

```text
old_offset + 8 + width*height*2 + count19*19 + count20*20
```

The accessor identified as `CMvMap::GetAttrib` at `0x3d1bc` confirms the cell layout and distinguishes gameplay attributes from tile selection:

```asm
0x3d1e0  ldr.w r0,[r4,#0x214]           ; map data
0x3d1e4  lsls r2,r5,#2
0x3d1e6  lsls r3,r5,#5
0x3d1e8  subs r3,r3,r2                  ; section * 28
0x3d1ea  ldr  r1,[r0,#0x1c]             ; descriptor vector
0x3d1ec  ldr  r0,[r0,#0xc]              ; map width
0x3d1f0  mla  r0,r0,r6,r8               ; width*y+x
0x3d1f4  ldr  r1,[r3,#0xc]              ; descriptor cell pointer
0x3d1f6  lsls r0,r0,#1
0x3d1f8  adds r0,r1,r0
0x3d1fa  ldrb r0,[r0,#1]                 ; u16 high byte only
```

That routine returns the high byte for collision/attribute logic. It is not called by the tile draw loop below, and the tile draw loop has no high-byte load.

## Original tile draw loop and frame selection

The unnamed `CMvLayerData` tile draw routine starts at `0x6944c`. The relevant inner loop is:

```asm
0x69498  cmn.w r6,#0x10
0x6949c  ble   0x694ea
0x694a4  ldrb.w r8,[r3]                 ; camera/tile offset byte
0x694aa  ldr  r2,[sp,#0x20]
0x694ac  ldr.w r3,[r2,#0x214]            ; map owner -> map data
0x694b0  ldr  r2,[r3,#0xc]              ; width
0x694b2  cmp  r2,r1
0x694b4  ble  0x694de                 ; coordinate clipping
0x694b6  ldr  r3,[r3,#0x10]              ; height
0x694b8  cmp  fp,r3
0x694ba  bge  0x694de                 ; coordinate clipping
0x694be  mla  r3,fp,r2,r1               ; width*y+x
0x694c2  ldr  r1,[sp,#0x10]              ; descriptor
0x694c4  ldr  r2,[r1,#0xc]              ; descriptor cell pointer
0x694c6  ldrb.w r3,[r2,r3,lsl#1]         ; u16 LOW byte
0x694ca  subs r3,#1                    ; one-based -> PZX index
0x694cc  uxtb r2,r3
0x694ce  cmp  r2,#0xff
0x694d0  beq  0x694de                 ; original low byte was zero
0x694d2  ldr  r1,[sp,#0xc]              ; PZX/resource table
0x694d4  ldr  r3,[r1,#8]
0x694d6  cbz  r3,0x694de
0x694d8  ldr  r1,[r3,#0xc]               ; frame count
0x694da  cmp  r2,r1
0x694dc  blt  0x6950a                 ; index < frame count
0x694de  adds r4,#0x10                 ; next x/column
0x694e0  adds r5,#1
0x694e2  cmp  r4,sl
0x694e4  add.w r1,r5,r8
0x694e8  blt  0x694aa
...
0x6950a  ldr  r3,[r3,#8]                ; PZX frame pointer array
0x6950c  mov  r1,r4                     ; draw x
0x6950e  ldr.w r0,[r3,r2,lsl#2]          ; direct frame[index]
...
0x6952c  mov  r2,r6                     ; draw y
0x6952e  blx  ip                         ; frame virtual Draw
```

The only cell byte read in this path is `ldrb [cell,#0]`. `0x694ca` subtracts one and `0x694d0` rejects the wrapped `0xff` value, so low byte 0 is the empty/sentinel cell. The transformed index is checked against the PZX count before the direct pointer-array load. No attribute/high-byte test is present between the cell load and the draw call.

The independent `GetPzxAniPtr` implementation at `0xa8284` agrees that frame lookup is a direct array index, not a second tile-ID transform:

```asm
0xa828e  ldr.w r3,[r3,r0,lsl#2]          ; resource type
0xa8292  ldr  r0,[r3,#0x10]
0xa8294  lsls r3,r1,#2
0xa8296  lsls r1,r1,#4
0xa8298  subs r1,r1,r3                  ; 12*resource index
0xa829a  adds r1,r0
0xa829c  ldr  r1,[r1,#4]
0xa829e  ldr  r1,[r1,#8]
0xa82a0  ldr  r0,[r1,#0x10]
0xa82a2  cbz  r0,0xa82aa
0xa82a4  ldr  r0,[r0,#8]
0xa82a6  ldr.w r0,[r0,r2,lsl#2]          ; direct frame index r2
```

Therefore “target-like” PZX frames around a low-byte index are not selected by a target predicate. They appear because map cells are one-based IDs and the original path indexes `low-1`; a renderer that indexes the low byte directly shifts every nonzero cell to the next frame and treats low zero incorrectly. The high attribute byte cannot explain or suppress those tile draws in this original routine.

## Section call order and visibility

The map draw caller at `0x6e190` loads the primary map data from `CMvMap` offset `0x214`. The three calls to `0x6944c` are:

```asm
; layer 0
0x6e2a0  ldr.w r3,[r5,#0x214]
0x6e2aa  ldr  r0,[r3,#0x1c]              ; descriptor vector
0x6e2ac  ldr  r1,[r3,#0x18]              ; PZX/resource table
0x6e2b0  str  r6,[sp]                    ; this+0xf0, 5th arg
0x6e2b2  str  r3,[sp,#4]                 ; draw mode, 6th arg
0x6e2b4  mov  r3,r10
0x6e2b6  bl   0x6944c

; layer 1
0x6e2ba  ldr.w r3,[r5,#0x214]
0x6e2c0  ldr  r0,[r3,#0x1c]
0x6e2c2  ldr  r1,[r3,#0x18]
0x6e2c6  adds r0,#0x1c                   ; descriptor + 28
0x6e2ce  bl   0x6944c

; layer 2
0x6e378  ldr.w r3,[r5,#0x214]
0x6e37e  ldr  r0,[r3,#0x1c]
0x6e380  ldr  r1,[r3,#0x18]
0x6e384  adds r0,#0x38                   ; descriptor + 56
0x6e38c  bl   0x6944c
```

The layer 2 call follows state/effect calls in the same function, so the complete visible ordering is layer 0, layer 1, intervening map/effect state work, then layer 2. It is not a layer-2 cell filter: all three calls use the same low-byte/PZX routine. The branches around `0x6e22a`, `0x6e232`, and `0x6e246` guard an earlier preparation/effect operation and converge before `0x6e2a0`; they do not conditionally remove one of these descriptor calls. No background bottom/sort field is loaded anywhere in this three-call sequence.

The descriptor stride is 28, matching the loader allocation and `GetAttrib` calculation (`section * 28`). The caller therefore proves 0→1→2 for the three-section foreground map path. It does not prove that a two-section background object is sent through this function: such an object has no valid descriptor at `+0x38`, so a generic port must use its loaded section count and a separate background composition path.

## Background map load and table metadata

The primary/background object split is visible in the map setup path around `0x6b4f2`:

```asm
0x6b4f2  uxtb r1,r5
0x6b4f6  bl   0x6b360                  ; resource initialization
0x6b4fa  mov  r1,r8                    ; primary map id
0x6b4fc  ldr  r0,[r4,#0x214]           ; primary map object
0x6b500  bl   0x6f020                  ; load primary .zt1
...
0x6b51c  ldr  r5,[r4,#0x218]           ; background map object
0x6b520  ...                            ; get background map ID
0x6b528  bl   0x6f020                  ; load background .zt1
0x6b52c  bl   0x6a058                  ; apply background dimensions/scroll fields
```

`0x6a058` reads the background object's width/height at `+0xc/+0x10`, halves them, scales by 16, and stores camera/background extents. It does not draw cells.

The table-driven accessors read XlsMap table 8 (lookup helper at `0x69d6c`) with these columns:

```text
0x6e980  column 3 -> GetBackgroundMapID
0x6e95c  column 4 -> GetBackgroundMapScrollTypeBottomLayer
0x6e938  column 5 -> GetBackgroundMapScrollTypeSortLayer
0x6e9a4  column 3, then >0 -> IsExistBackgroundMap
```

For the target maps, table values are: 014/015 use background IDs 206/205 with bottom/sort values 1/1; 150/156 have no background and 0/0. These accessors establish what the fields mean, but no direct call/reference from the `0x6e190` foreground tile sequence was found. The report therefore does not claim that bottom/sort suppresses sections 1 or 2. Those fields belong to placement/compositing of the separately loaded background map.

## Expanded asset checks

The `.zt1` resources were zlib-expanded from `raw[8:]` and parsed using the loader formula above. The section-header offsets below are offsets in expanded data; each cell array starts eight bytes after its section header.

| map | h5 | section count | section-header offsets | first cell offset | section headers `(count19, count20)` |
| --- | ---: | ---: | --- | ---: | --- |
| 014 | 7 | 3 | 94, 3915, 9344 | 102 | (15,0), (87,12), (14,0) |
| 015 | 8 | 3 | 104, 4258, 10041 | 112 | (10,0), (81,14), (14,0) |
| 150 | 1 | 3 | 34, 1400, 3319 | 42 | (2,0), (29,2), (10,0) |
| 156 | 1 | 3 | 34, 1884, 4689 | 42 | (18,0), (63,5), (10,0) |
| 205 | 0 | 2 | 24, 3988 | 32 | (0,0), (0,0) |
| 206 | 0 | 2 | 24, 3560 | 32 | (0,0), (0,0) |

The parsed block ends are 13146 (014), 14271 (015), 4837 (150), 6387 (156), 7952 (205), and 7096 (206), matching the expanded resource lengths. This is direct confirmation that the apparent 36-byte assumption is not the original loader layout.

## Porting implication

The conservative “layer 0 only” fallback can hide the symptom, but it is not the recovered original draw semantics. To restore original foreground behavior, keep sections 0–2 for three-section maps, draw them in the call order above, use `low == 0` as empty, use `low - 1` for the PZX index, reject indices at/above the PZX frame count, and ignore the high byte for tile visibility. For two-section background maps, parse the first cell at `24 + 10*h5 + 8` and compose them through the background path using the table-derived bottom/sort placement metadata; do not manufacture a third descriptor or use offset 36 as a universal cell base.
