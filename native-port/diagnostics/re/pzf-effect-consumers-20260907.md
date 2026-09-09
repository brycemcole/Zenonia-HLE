# PZF sprite effect and payload consumers

Recovered from `native-port/diagnostics/re/z3-armv7.thin`; supporting disassembly is in `native-port/diagnostics/re/z3-armv7.asm`. All addresses are Capstone Thumb virtual addresses. File offset is VA minus `0x1000`.

## Consumers and object layout

* `CGxPZxEffectExFrame::Draw` is at `0xcd10c` and uses helper `0xcc48c`.
* `CGxPZxEffectExFrame::DrawFast` is at `0xcd12c` and uses helper `0xcc9c0`.
* `CGxPZxEffectExFrameBB::Draw` and `DrawFast`, at `0xcd904` and `0xcd8e4`, reuse the same two helpers.

The runtime piece is a 24-byte record:

| offset | type | meaning |
|---:|---:|---|
| `0x00` | pointer | external image object |
| `0x04` | `i16` | `dx` |
| `0x06` | `i16` | `dy` |
| `0x08` | pointer | effect list |
| `0x0c` | `u8` | effect count |
| `0x10` | `u8` | payload opcode |
| `0x14` | `u32` | payload argument |

`DrawFast` invokes image virtual `+0x10` at `x+dx,y+dy`. It ignores the effect list, payload opcode, payload argument, and effect-origin transformations. Normal `Draw` invokes image virtual `+0xc` after helper `0xcc48c` evaluates those fields.

## Flip, anchor, and origin

The formulas below come from helper `0xcc48c`. Matching frame-rectangle calculations occur near `0xcc010` and `0xcc0a4`. `x,y` are the frame destination, and `width,height` are the image dimensions read by the consumer.

Mode `0x11` selects using the low bits of its argument:

| selector | destination | image draw mode |
|---:|---|---:|
| 0 | `(x-dx-width, y+dy)` | `0x11` |
| 1 | `(x+dx, y-dy-height)` | `1` |
| 2 | `(x-dx-width, y-dy-height)` | `2` |

Mode `0x14` packs count in the high half and orientation in the low half. The high half must be nonzero. With `N` as the high half:

| orientation | destination |
|---:|---|
| 0 | `(x-N*(width+dx), y+N*dy)` |
| 1 | `(x+N*dx, y-N*(height+dy))` |
| 2 | `(x-N*(width+dx), y-N*(height+dy))` |

All three use image draw mode `0x14`.

Mode `0x15` receives a pointer; its selector byte is at pointer offset `+2`:

| selector | destination | image draw mode |
|---:|---|---:|
| 0 | `(x-dx-width, y+dy)` | `0x15` |
| 1 | `(x+dx, y-dy-height)` | `1` |
| 2 | `(x-dx-width, y-dy-height)` | `6` |

Mode `0x10` scales `dx,dy`. Positive scale `>=2` multiplies both offsets. Negative scale calls the unsymbolized helper near `0x1422f0` with `-scale`. Values `-1,0,1` fall through to the ordinary payload path. The helper's arithmetic identity is not symbol-proven beyond this consumer use.

These formulas establish the consumer-boundary anchor and flip contract. They do not establish raster-level behavior of the resulting image draw mode.

## Payload dispatch

The normal dispatcher at `0xcc914` accepts payload opcodes `101..116` and `127`. Its indexed table literal is at VA `0xcc9bc`, value `0x000a60e0`; Thumb PC arithmetic gives table base `0x172a1c`, file offset `0x171a1c`, indexed by `opcode-101`.

| opcode | image mode | payload passed |
|---:|---:|---|
| 101 | 1 | unchanged |
| 102 | 1 | unchanged |
| 103 | 2 | unchanged |
| 104 | 3 | unchanged |
| 105 | 6 | unchanged |
| 106 | 7 | unchanged |
| 107 | 8 | unchanged |
| 108 | 9 | unchanged |
| 109 | 10 | unchanged |
| 110 | 11 | unchanged |
| 111 | 12 | unchanged |
| 112 | 13 | unchanged |
| 113..116 | 19 | `opcode-113`, i.e. 0..3 |
| 117..126 | 0 | fallback |
| 127 | 4 | unchanged |

Unless the table replaces it, the `u32` at piece `+0x14` is passed unchanged. The normal destination is `x+dx,y+dy`.

Separate scanners near `0xcc164`, `0xcc1a0`, `0xcc1c8`, and `0xcc204` recognize opcodes `117..126` and return `opcode-0x74`, producing `1..10`. No direct call xref was recovered for those scanners. This scanner behavior is distinct from normal draw dispatch, where `117` falls back to mode `0`.

## Effect 3/4 consumer evidence

Classifier `0xcc408` inspects the effect list and returns:

* `1` when every present effect is in its normal class;
* `2` when every present effect is opcode 3, 4, or 5;
* `0` for mixed classes or neither class.

Callers at `0xc5276`, `0xc5356`, `0xcf596`, and `0xd0b82` branch on return value `1` to an alternate path calling `0xc80c8`. Returns `2` and `0` continue the standard or vtable path. This proves class selection and control flow only. The gameplay meaning of effect 3/4 is not recovered, and opcode 5 is not assigned a name here.

## Corpus observations

The corrected 24-byte layout parses every PZF file in the available corpus exactly: 19 files, 4,739 frames, 9,200 pieces, and 7,697 effect entries.

Corpus effect opcodes are only 3 and 4 among the special set: effect 3 occurs 3,814 times, effect 4 occurs 709 times, and effect 5 does not occur. Payload opcodes present in the corpus are `102,103,105,106,110,111,112,117`; `101,104,107..109,113..116,127` are absent.

| opcode | occurrences | consumer image mode |
|---:|---:|---:|
| 102 | 32 | 1 |
| 103 | 40 | 2 |
| 105 | 758 | 6 |
| 106 | 16 | 7 |
| 110 | 230 | 11 |
| 111 | 646 | 12 |
| 112 | 888 | 13 |
| 117 | 564 | 0 fallback |

This is 3,174 requested occurrences total, of which 2,610 take the indexed payload-table path when fallback opcode 117 is excluded.

Observed payload values at the consumer boundary:

* 102: only `8`.
* 103: `150` 24 times and `250` 16 times.
* 105 and 106: only `0`.
* 110: mostly `65535`, plus `16481`.
* 111: eight distinct values; common values include `1055`, `63488`, `64520`, `627`, `13535`, `594`, and `65504`.
* 112: 22 distinct values; common values include `1343`, `927`, `17695`, `1055`, `467`, `503`, `65535`, `2047`, and `21855`.
* 117: no payload consumed by normal draw.

## Limits

The recovered image-mode values are consumer-boundary arguments. Their raster-level meanings are not established; common dispatch starts near `0xc0a78`, but blend, rotation, color, and similar names must not be inferred. Payload meanings are likewise unproven. Effect 3/4 gameplay semantics and the helper near `0x1422f0` remain unknown.

## Water composite virtual dispatch (2026-09-08)

Resolved the previously ambiguous virtual +0x10 call at 0x4118a and 0x411a6. Constructor 0xcd00c sets the frame vptr to 0x17ae54 (PC 0xcd01c + literal 0xade30 + 8). LC_DYSYMTAB external relocation at 0x17ae64 binds CGxPZxEffectExFrame::Draw; adjacent 0x17ae68 binds DrawFast. Raw zero pointers here require resolving the external relocations, not scanning for literal function addresses. Thus the water calls use cd10c -> cc48c, preserving PZF payload effects.

Both calls use drawOP=0 and the same ground anchor. First strength=0, second strength=3, last argument=0 in both. r4 is zero because 0x411ae masks actor flag bit 0 and only the zero result enters the draw path. The second call is not a mirror or offset selector. At cc914..cc97c, when drawOP=0 and a recognized payload exists, the piece payload replaces the caller strength; consequently water pieces with opcode102 use their authored mode1 payload in both passes. Pieces without payload fall through cc984 and still pass caller strength (0 versus 3) to bitmap mode0. Do not conflate caller strength 3 with drawOP3, the subtractive shadow operation. Bitmap mode0 handling and water eligibility/clock integration remain to verify before runtime parity claims.

Actor water eligibility follow-up: external relocation0x178b70 binds CMvNPC::AmIFlyNpc, establishing vptr base0x178b30. Slot+0x1c4 is0x178cf4, value0x86cc1. Getter86cc0 calls table9/column2 using actor+0x18 when row=-1. AmIFlyNpc8756c compares that value with3. This resolves the NPC flying predicate to table9 column2; do not reuse the separate XlsChar type6 shadow gate as a flying test. Mob inheritance and runtime flag+1c0 still need separate verification before actor ripple integration.

Mob flying predicate closure: known mob vtable addresspoint0x178794 has external relocation0x1787d4 (slot+0x40) binding CMvObject::AmIFlyNpc, whose implementation3d248 returns0. Therefore the NPC table9 column2 predicate must only apply to NPC actors, not mobs. Actor ripple integration now distinguishes these classes.
