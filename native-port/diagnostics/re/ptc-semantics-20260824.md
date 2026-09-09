# PTC semantics

Recovered 2026-08-24 from the ARMv7 slice (native-port/diagnostics/re/z3-armv7.thin), the real ptc/ corpus, and the particle manager symbols.

## File shape

The 56 ptc/ files are fixed-length records: files 000..043 are 51 bytes and files 044..055 are 52 bytes. No magic or per-file header was observed.

| Offset | Type | Leading evidence |
| --- | --- | --- |
| 0..2 | u16 | particle lifecycle / type base fields |
| 2..4 | u16 | timing or amount field |
| 4..8 | u32 | Q16-style velocity/scale value |
| 8..12 | u32 | Q16-style velocity/scale value |
| 12..16 | u32 | Q16-style velocity/scale value |
| 16..18 | u16 | count or interval |
| 18..20 | u16 | Q16 fraction (e.g. 0.5, 0.25) |
| 20..44 | 6 x u32 | transform/color/lifetime fields |
| 44..46 | u16 | direction or mode |
| 46..48 | u16 | width or spread |
| 48..50 | u16 | height or spread |
| 50..52 | u8 x 2 | flags (52-byte files append one byte) |

Q16 values were identified by repeated 0x3333 (0.2), 0x9a19 (0.15), 0x1f05 (0.03), and 0x8f02 (0.014) patterns across files, consistent with fixed-point decay/growth values rather than raw integers.

## Proven symbols

- CGsParticleMgrEx constructor/destructor at 0x3b508 / 0x3b900 shows a particle manager with a vector of particle records.
- CMvMapObjectCollection::GetCollectionParticleType at 0x717d4 resolves a type id through the map object collection and passes it to the particle loader.
- The resource path helper contains ptc/%03d, so the file index is the particle type id.

## Unknowns

- The exact semantics of each u16/u32 field are still unproven from binary accessors. No field is renamed with a specific gameplay meaning.
- The extra byte in 52-byte files (044..055) is retained raw; its role is unknown.

## Implementation

native-port/src/ptc.rs parses fixed-length records, exposes raw bytes, u16/u32/q16 accessors, and a field list. native-port/tests/ptc.rs asserts the 56-file corpus, the 44+12 short/extended split, representative Q16 values, and malformed-length rejection.
