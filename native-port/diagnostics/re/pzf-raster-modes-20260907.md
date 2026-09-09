# Raster dispatch investigation

Parent takeover after stopping live agent01a07dd0-569a-7451-a390-a66ffd945db6 at the critical-path handoff. No agent raster findings were delivered before shutdown.

Fresh Capstone Thumb disassembly of z3-armv7.thin at0xc0a78–0xc1560 is preserved in pzf-raster-dispatch-20260907.asm. VA minus0x1000 maps to file offsets.

At0xc0e2e, TBH uses a halfword table starting0xc0e32, with targets base+2*entry. Selected modes resolve through PC-relative globals:

| mode | case VA | pointer slot | on-disk target |
|---:|---:|---:|---:|
|0|0xc0e60|0x21c544|0xc0a71|
|1|0xc0e68|0x21c54c|0xc0a69|
|2|0xc0e70|0x21c554|0xc0a69|
|6|0xc0e9a|0x21c574|0xc0a71|
|7|0xc0eb0|0x21c57c|0xc0a71|
|11|0xc0ed0|0x21c59c|0xc0a69|
|12|0xc0edc|0x21c5a4|0xc0a69|
|13|0xc0ee4|0x21c5ac|0xc0a69|

The handlers at0xc0a68 and0xc0a70 are BX LR stubs. Thus these on-disk pointer values do not identify runtime raster operations. The actual table initialization must be recovered before pixel semantics can be named. Mode6/7 cases do not pass the extra payload on the stack, while modes1/2/11/12/13 do. Other clipping/format branches use separate dispatch tables and also need review.

This is evidence for the next investigation target, not completion of sprite-effect recovery. No raster transform was added based on this switch.

## Handler installation recovered

Setter0xc0820 uses r0=mode,r1=unclipped handler,r2=clipped handler, storing pairs into the globals above. Calls at0x5cb0a–0x5cd1a install the live handlers. Mode6 call0x5cbfa supplies0xbf159/0xbf21d; mode7 call0x5cb64 supplies0xbdca1/0xbdd65 (Thumb pointers). Evidence preserved in pzf-raster-handlers-20260907.asm.

Mode6 pixel loop0xbf1ba–0xbf1fc loads the RGB565 destination and palette source, masks0xf800/0x07e0/0x001f independently, selects the maximum per channel, and stores the combined result. Mode7 loop0xbdd02–0xbdd44 is the corresponding channel minimum. These are channel extrema blends, not geometric transforms. Implemented composite_rgb565 modes6/7 with mixed-channel tests that distinguish component extrema from whole-word extrema. Unsupported modes return None.

Additional installed unclipped/clipped handlers: mode1=0xbd79d/0xbd9c1; mode2=0xbd325/0xbd4fd; mode11=0xbf895/0xbf8fd; mode12=0xbfbc5/0xbfc5d; mode13=0xbf9bd/0xbfa8d. These remain to be decoded. The existing PZF payload map105->6,106->7 now has raster interpretation, but effects3/4 still need their materialization path recovered.

## Payload color operations recovered

Mode11 at0xbf894 loads the low16 payload bits into r4 and writes r4 for each occupied source pixel at0xbf8e4. Transparent RLE skips remain untouched. Mode12 at0xbfc20–0xbfc3c loads the palette source, masks source and payload with0xf7de, shifts each right1 and adds. Destination color is not read. Mode13 at0xbfa1a–0xbfa6c independently adds source/payload R5,G6,B5 channels with saturation31/63/31, then stores. These implement payload110/111/112 via the previously recovered mapping11/12/13.

Implemented composite_rgb565_with_payload for these modes; tests cover low16 truncation, RGB565 half rounding, mixed channels and saturation. They are occupied-pixel primitives only; source transparency must remain handled by the compositor. They are not yet wired into UIKit rendering.

## Corpus alpha payloads

Mode1 payload8 follows0xbd838–0xbd85a: `(source&0xf7de)/2+(destination&0xf7de)/2`. Other1..15 values follow lookup-table arithmetic and remain unsupported; the retail opcode102 corpus uses only8.

Mode2 at0xbd324 handles payload255 with unscaled saturated source+destination. For1..254,0xbd46a–0xbd4dc scales each source channel by payload then arithmetic-shifts8, adds destination and saturates independently. Zero skips drawing. Implemented these nonnegative corpus cases; tests distinguish255 from254 and preserve half-blend bit rounding. Thus all payload-bearing opcode values observed in the PC corpus have a recovered occupied-pixel operation. Effects3/4 materialization and composition order remain unresolved, so UIKit is not yet switched to these primitives.

### Image materialization follow-up

Verified Thumb callers c5250, cf570 and d0b5c: classifier cc408 result 1 routes to raw cached image lookup c80c8. Otherwise piece effects are passed as piece+8 to the resource vtable method +0x28, then cached through manager +0x3c; manager +0x34 first checks for an existing effected bitmap. A sole opcode 101 through 116 also takes the raw path. Thus the remaining effects must be traced through resource image creation before their raster geometry is assigned. Effects 3 and 4 remain unproven; no flip assumption was added.

### Effects 3 and 4 recovered

The effect manager loader c5174 constructs c42ac, whose vtable 17a8e4 slot +28 resolves to c4180, unlike the default wrapper c7bd0 (which ignores effects). Specialized c4180 calls c3f54 for indexed bitmap effects. Dispatch uses opcode-1 for 1..4; 5..100 use slot 4, and 101+ skip this pass. c3f54 explicitly assigns slot +20 to c4304 (opcode 3) and +24 to c4554 (opcode 4). Both are conditionally skipped when the global flag reached by c3fa2 is zero; integration must retain that distinction.

c4304 swaps horizontal pixel pairs per row (c4378..c4394). c4554 swaps matching pixels between row y and height-1-y (c45c4..c45f6). Optional anchor correction is x=-x-width for opcode 3 and y=-y-height for opcode 4 when both anchor pointers are supplied. These are image transforms, not RGB565 compositing modes. The native transform_rgba_piece primitive implements pixel mirrors only, validates dimensions before mutation, and preserves alpha. UIKit integration and original global-flag selection remain pending.

### RGB565 world integration, 2026-09-08

NativeViewController now draws terrain and individual player/object/character pieces into a reusable 480x320 RGB565 canvas through the C bridge. Source RGBA is cached by source UIImage identity; terrain uses mapImage, never the per-frame gameMapView output. Piece commands preserve the recovered opcode-to-mode table and payload, existing pixel flips, PZA/PZF offsets, actor height, camera and stable sibling/depth ordering. One canvas_rgba output call exports each frame; there is no allocating size query first. World output and placement visibility are gated by gameplay screen state. This supersedes earlier statements above that UIKit integration is pending, but does not establish original global flip-flag selection or complete effect parity.

Mode1 payload6 now uses the exact row recorded in diagnostics/runtime/quest-preview/verification.md: `((destination & 0xf7de) >> 1) + ((destination & 0xc718) >> 3) + ((source & 0xe79c) >> 2) + ((source & 0xc718) >> 3)`. It replaces the previous UIKit6/16 approximation. For black source over white, exported RGBA is [148,154,148,255]; transparent source leaves white unchanged. Low-channel input0x0821 in both operands produces zero, distinguishing masked term rounding from a single weighted interpolation.

The animation_player integration test target passed33tests after payload6 implementation. Canvas tests cover black max-blend preservation, all supported operation families, add payload128/254/255, negative and positive clipping with independent flips, extreme coordinates, invalid dimensions/modes without mutation, transparent payload writes and partial-alpha interpolation. The payload6 test compares49source/destination pairs against independent channel divisions. Existing retail-resource tests verify PZF pieces/effects and decoded PZD pixels separately; these are not an end-to-end retail-resource-to-canvas C-bridge test or UIKit framebuffer comparison.

A read-only scan of shipped pc PZF plus obj/char PZX layouts parsed250resources and60551pieces without errors. No piece had multiple raster payload effects or materialization opcodes outside3/4. The wider object/character corpus includes opcode102 amounts1..14, while the compositor currently supports only6/8. It also contains opcode109 (mode10) and113..116 (mode19). Unsupported blits are rejected and logged, not approximated as opaque. Partial alpha remains a documented quantized extension beyond binary-alpha retail assets. No room-darkness overlay or particle/background effect was inferred.

Parent reported successful UIKit build and full core tests, then installation and story-route launch. /tmp/z3-world-canvas-build.log was inspected: its one compiler warning was a mixed CGImageAlphaInfo/CGBitmapInfo bitwise expression. Only an explicit CGBitmapInfo cast was subsequently added to UIKit. That cast has not been rebuilt by this agent. Visual halo removal, full-route behavior and callback timing remain parent verification; callback timing does not measure GPU FPS. Full-frame CPU composition, RGBA allocation/copy and image upload remain performance risks.


### Operation19 / PZF113–116 exact lookup semantics, 2026-09-08

Read-only ARMv7 recovery; documentation append only. Runtime log `/tmp/z3-world-canvas-runtime.log` line211 reports rejected mode19 payload0 immediately after map185 transition (pc374); line244 reports payload1 immediately after map3 transition (pc484). The latter is not direct evidence that the emitting asset belongs to Secret Room/map4. Rejection logging alone does not identify a particular PZF piece.

PZF dispatch `0xcc944` tests operation19; `0xcc94a` replaces the encoded operand with `opcode - 0x71`. Thus113/114/115/116 select subtype0/1/2/3, respectively; these are selectors, not opacity amounts. Installation `0x5cbac` registers raw handler `0xc35e0`; `0x5cbbe` registers indexed unclipped `0xbe980` and clipped `0xbea6c` through setter `0xc0820`. Indexed slots are `0x21c5dc/0x21c5e0`; disk BX-LR stubs are superseded at startup. Initialization call `0x5cd66 -> 0xc165c` allocates4096bytes at global `0x21c610` and generates four1024byte tables.

Let D and S be destination/source channel values in0..31. Table address is `base + subtype*1024 + D*32 + S`. Integer divisions below truncate downward (all operands nonnegative):

| PZF | subtype | Exact channel result |
|---:|---:|---|
|113|0|`min(31, (31*(D+1)) / (32-S))`|
|114|1|`Q = 31 - ((31-D)*(31-S))/31`|
|115|2|`min(31, Q + (S*Q)/31)`, with Q from subtype1|
|116|3|`min(31, (32*min(D,S))/(32-max(D,S)))`|

Generation evidence: subtype0 `0xc1690–0xc16b2`; subtype1 `0xc16bc–0xc16d6`; subtype2 `0xc16da–0xc172a`; subtype3 `0xc172e–0xc177e`; outer D/inner S loops `0xc1782–0xc17ba`. The reciprocal constant at `0xc17d4` is0x84210843; its signed multiply/high-word/add/shift sequence was checked exhaustively against division by31 for0..961. The division call at `0x1422f0` is ARM integer division, reached by BLX. Formula0 is intentionally asymmetric and uses31*(D+1), not32*D; subtype2 is also asymmetric in D/S.

All three pixel handlers extract `(R,G,B) = (pixel>>11, (pixel>>6)&31, pixel&31)` from both source and destination, then pack `(Rout<<11)|(Gout<<6)|Bout`. Green uses only its upper five bits, and output bit5 is zero. Indexed arithmetic is at `0xbe9e4–0xbea48` and `0xbeb3a–0xbeba4`; raw arithmetic is `0xc3602–0xc3668`. Indexed RLE transparent runs advance without writing; the clipped handler additionally tests the clip rectangle before compositing. Raw handler skips the supplied transparent color key at `0xc3604–0xc3608`. An occupied black source is not a transparent pixel.

Minimum correct integration: accept operation19 only for selectors0..3; evaluate the corresponding table/formula using current destination and decoded source RGB565; preserve existing occupancy, clipping, flips and ordering. Do not use generic8bit screen, six-bit-green screen, alpha interpolation, or an opaque fallback. Payload1 is a screen blend with the exact rounding above; table reproduction is sufficient and requires no room-wide overlay or world-state mutation. Reject invalid selectors rather than copying the original indexed handler's unchecked table access. Partial-alpha behavior remains a native extension, not established by these original binary-occupancy handlers.

Discriminating payload1 vectors `(source,destination)->output`: `(0,0)->0`; `(0,0xffff)->0xffdf`; `(0xffff,0)->0xffdf`; `(0x7bef,0x7bef)->0xbdd7`; `(0x0020,0x0020)->0`. Transparent source must instead leave destination unchanged. Recommended implementation verification is all1024 D/S pairs per subtype plus mixed-channel vectors and clipped transparent pixels; formula0/2 need swapped-operand cases. These are recovered static semantics and arithmetic spot checks, not newly run compositor tests or live framebuffer validation. FadeOut16, script20/21 and opcode22 remain with their existing owners.
