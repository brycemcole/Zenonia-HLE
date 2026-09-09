# MPL semantics

Recovered 2026-08-24 from the ARMv7 slice (native-port/diagnostics/re/z3-armv7.thin), the real map/001.mpl corpus, and the per-asset path strings.

## Structure

Every .mpl file is a small binary with this layout, verified on all 214 local files:

| Offset | Type | Meaning |
| --- | --- | --- |
| 0..2 | u16 LE | Container tag (0x0230, 0x0330, 0x0430, 0x0530, 0x0630, 0x0730 observed) |
| 2..4 | u16 LE | Header word count |
| 4 .. 4+count*2 | u16 LE x count | Header words |
| 4+count*2 .. | RGB565 bytes | Remaining payload |

0x30 is a fixed low byte. The high nibble of the tag is a variant indicator and the header word count is ((tag >> 8) & 0xf) * 4 + 2. For map/001.mpl this is tag 0x0330, count 14, header 32 bytes, payload 987 bytes.

## Proven field semantics

From the ARMv7 Thumb disassembly:

- CGsPzxResourceMgr::GetMPLFilePath at 0x48e28 builds a path via 0xd7888 (a sprintf-style format helper). It is the file-name helper, not the format parser.
- 0xba384 is the palette/ramp table parser used by the resource manager. It reads a u16 row count, stride, and column count, validates a size formula, then fills a u16 color buffer.
- 0xba678 is CGxMPL::GetColor(index): it bounds-checks the index against a u16 count at [self+4], then reads base + index*2 + 6 as a u16 color.
- 0xba5c8 is the MPL resource loader wrapper; it takes data and total length, rejects length <= 6, and stores the data pointer and status.

This supports the palette/color mapping role for .mpl: each file is a per-asset 16-bit RGB palette with gradient/ramp metadata. It does NOT supply tile indices or a floor map; the existing map ZT1+PZX renderer remains the source of tile selection.

## Unknowns

- Exact meaning of every header word beyond the first three gradient-stop pairs is not yet proven. The parser preserves all bytes losslessly; no field is renamed without an address.
- The precise relationship between the header word count and the palette entry count in every file remains unproven. The current Rust API exposes palette_bytes() and palette_entries() at the header boundary, but does not claim a consumer rule for them.

## Implementation

native-port/src/mpl.rs parses all 214 files bounds-checked and retains every byte. native-port/tests/mpl.rs asserts the 214-file corpus, the tag/count formula, representative RGB565 entries, and malformed-input rejection.
