# Indexed animation container correction

Retail v1 PZA/PZF files have magic at 0, format flags at 4, a u16 record count at 5, and count+1 u32 offsets starting at 7. A u32 compressed length follows the offsets, then the zlib payload. First offset is zero; final offset is expanded length. There is no trailing global table in the retail corpus.

The former parser mistook the second offset for the count and began its table at the third offset. It silently omitted most records. Corrected totals: 104 actions in each of four PZA files (4,720 entries), and 4,739 frames in 19 PZF files. Each layer has class frame counts 217/250/280/251; side_hand lacks class003.

PZF frame prefix is a u8 piece count and a packed bounds-count byte. For format high nibble0, bounds occupy 4*highCount + 8*lowCount bytes; for high nibble1, 8*(highCount+lowCount). Other modes are rejected pending implementation. Every retail frame uses mode0 or1.

Each piece contains u16 image, i16 dx, i16 dy and u8 effect count. Each effect has a byte opcode; opcodes101 through116 inclusive and127 have a four-byte payload. The decoder retains all data and rejects truncated or trailing frame bytes. Effect semantics are not inferred from their numeric values.

Binary proof: `pzf-indexed-layout-20260907.asm`, disassembled with Capstone from `z3-armv7.thin`, virtual address mapped by subtracting0x1000. The per-piece loop at0xca830 reads image2 bytes;0xca84a and0xca85c read coordinate2 bytes;0xca86e reads effect count1 byte. At0xca892–0xca8b6 the decoder tests opcode minus0x65 <=0xf or opcode==0x7f, then reads4 bytes. Frame prefix/bounds handling resides at0xca66c and0xca94c. Independent Python decoding consumed all4,739 frames exactly.

The library-facing PZF parser now delegates structural validation to the typed animation parser. Older reports referring to214 frames, nonempty global tables, or a u16 piece count are superseded. Action/direction mapping, anchor interpretation, effect semantics and the timing-byte consumer still need proof; parser completion does not establish gameplay fidelity.

## Character corpus correction

Expanded validation includes119 objects plus112 characters. char123 uses high nibble3. Original ca70c/ca74c reads a second bounds count byte only for mode3. ca970..ca98c treats modes1/2 count as whole byte, mode3 two separate bytes, mode0 packed nibbles. ca992 uses4 bytes per mode2 bound; ca9d6..caa1c uses8 per mode1/3 bound. Updated parser modes0..3 accordingly, correcting the earlier mode1 packed-count assumption. Full native suite passes /tmp/z3-character-full-tests.log, including all231 layouts/image references/default action entries. PZX sections need nearest greater header offset rather than presumed PZD/PZF/PZA order; char106 has PZA before PZF. char004 contains one-byte unused action slots with0xcc, now represented as empty entries instead of rejecting valid preceding actions.

Independent bounds regression exercises nonzero counts for all4 modes, including mode1 count16 (distinguishes whole-byte count from the former packed-nibble interpretation), signed piece origin(-2,3) and mode3 two count bytes. All27 animation tests pass /tmp/z3-bounds-mode-tests.log.
