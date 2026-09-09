# MPL corpus and loader evidence, 2026-09-07

## Corpus
- 214 .mpl files under build/evidence/guest-package/Payload/zenonia3.app.
- Families: pc 89, char 72, obj 32, map 10, dynamic 9, com 2.
- Tag/count pairs observed: (0x230,10) x11, (0x330,14) x21, (0x430,18) x158, (0x530,22) x1, (0x630,26) x14, (0x730,30) x9.
- Formula holds on all 214 files: count == ((tag >> 8) & 0xf) * 4 + 2.
- Total bytes 70521; header bytes 8664; payload bytes 61857.
- Payload parity: 183 even-length, 31 odd-length. Odd list includes map/001.mpl (987), map/002.mpl, map/003.mpl, map/004.mpl, map/007.mpl, map/020.mpl, map/030.mpl, map/040.mpl, map/090.mpl, plus char/obj files enumerated by mpl_payload_parity_matches_corpus.
- 125 files have a same-stem .pzx sibling (char/com/dynamic/map/obj); all 89 pc files have no same-stem .pzx sibling.

## Spot checks
- map/001.mpl: len 1019, tag 0x330, count 14, payload 987.
- map/008.mpl: len 1616, tag 0x630, count 26, payload 1560.
- char/001.mpl: len 334, tag 0x430, count 18, payload 294.
- obj/022.mpl: len 1899, tag 0x730, count 30, payload 1835.
- com/StatusEffect.mpl: len 2852, tag 0x630, count 26, payload 2796.
- obj/019.mpl: len 40, tag 0x230, count 10, payload 16.

## Binary evidence
- CGsPzxResourceMgr::GetMPLFilePath at 0x48e28 is a filename helper: it branches on [r0+8], loads path pieces, and calls sprintf-style helper 0xd7888. Same shape as GetPZXFilePath at 0x48e74.
- Path strings: %s%03d.mpl, %s%s/%d/%03d.mpl, %s%s.mpl (0x158524/0x158570/0x1585cc/0x1585d8), obj/%03d.mpl (0x158d58), map/%03d.mpl (0x158de4).
- RTTI strings 6CGxMPL and 12CGxMPLParser at 0x159b24/0x159b2c.
- No CGxMPL constructor/accessor/consumer address is established in this pass. Prior note claims for 0xba384/0xba5c8/0xba678 as the MPL parser/loader/GetColor are not confirmed: in the current nm + targeted disassembly, 0xba384-0xba6a8 decode inside CGxPZxMgr::LoadFrameAll/LoadAniAll wrappers, and the 0xba678 window shown is bounds-check + [base+index*2+6] inside that PZx region, not an isolated CGxMPL symbol.

## Precise unknown
- Missing: the actual CGxMPL/CGxMPLParser loader entry point, its field layout beyond tag/count/payload split, the consumer that reads palette bytes, and the meaning of header words and any odd trailing byte.
- Implemented only: bounds-checked tag/count/payload split, lossless raw retention, palette u16 view plus explicit odd-trailing-byte accessors. No consumer rule, no rendering change.
