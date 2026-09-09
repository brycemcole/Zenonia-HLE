Original tick scheduling and saved-options values are now recovered in original-frame-scheduler-20260907.md; the older no-caller/unknown-period discussion below is superseded.

Runtime tick semantics are now recovered in animation-tick-step-20260907.md. The earlier tentative timing discussion below is superseded; original scheduler cadence remains unresolved.

# PZA entry layout and frame timing (Z3-03 slice)

Correction: the corpus counts and action-row examples below came from an incorrect
container header and are superseded by `pzf-indexed-layout-20260907.md`. The
8-byte entry field-order evidence remains valid. Timing semantics remain unproven.

Recovered 2026-09-07 from `native-port/diagnostics/re/cgx-pza-parse-c76b4.txt`
(retail parser `0xc76b4`) and the retail corpus in
`build/evidence/guest-package/Payload/zenonia3.app/pc`.

## Proven: the 8-byte PZA entry carries a single byte at file offset +2

The retail per-entry read loop at `0xc78c4`..`0xc7958` fills a 12-byte runtime
struct from an 8-byte on-disk record. The read order is established by the
sequence of sized reads through `0xcefe0` and the stores that follow:

| Address | Instruction | Meaning |
| ---: | --- | --- |
| `0xc78e0` | `bl 0xcefe0` with `r1 = 2` | read 2 bytes |
| `0xc78e6`-`0xc78ec` | `ldrb r2,[r0,#1]`, `ldrb r3,[r0]`, `orr r3,r3,r2,lsl #8` | image index (u16) |
| `0xc78fe` | `bl 0xcefe0` with `r1 = 1` | read 1 byte |
| `0xc7908` | `strb r3,[r0,#8]` | byte stored to runtime struct +0x8 |
| `0xc790c` | `bl 0xcefe0` with `r1 = 2` | read 2 bytes |
| `0xc791c` | `strh r3,[r1,#4]` | dx (i16) at struct +0x4 |
| `0xc7920` | `bl 0xcefe0` with `r1 = 2` | read 2 bytes |
| `0xc7932` | `strh r3,[r2,#6]` | dy (i16) at struct +0x6 |
| `0xc7934` | `bl 0xcefe0` with `r1 = 1` | trailing flag byte |
| `0xc794a` | `adds r0,#0xc` | runtime stride 12 bytes |

The loop bound is `ldrb r3,[r1,#0x14]` (`0xc7954`), the u8 entry count the Rust
parser already reads from the first span byte.

**What this proves:** the file layout is u16 at +0, one byte at +2, i16 at +3,
i16 at +5, one byte at +7. Field order in memory differs from file order; only
the read sequence establishes the file layout. This is a layout proof, not a
semantic proof.

## Corpus confirmation of the offset fields

Old alignment (dx starting at +2) versus the recovered alignment, over all 802
entries in the 4 retail `pc/*.pza` files:

| Interpretation | dx range | dy range | byte at +7 |
| --- | --- | --- | --- |
| previous (dx at +2) | -767..2816 | 0..255 | always 0 |
| recovered (dx at +3) | -14..14 | -12..11 | always 0 |

The previous alignment produced offsets such as `dy = -767` and `dx = 2816` for
`003.pza` action 14, impossible for a 320x480 game with sprite frames under
50 px. The recovered alignment keeps `|dx| <= 14` and `|dy| <= 12` across the
whole corpus. The offset fields are therefore proven by layout plus corpus
plausibility.

## TENTATIVE: the +2 byte as a frame hold count

The byte at file +2 is exposed as `PzaEntry::hold_byte()`, deliberately not
named `duration`. **No consumer read of runtime struct +0x8 has been located.**
The interpretation as a per-frame hold count rests only on value distribution:

- corpus values are exactly `{1, 2, 5}` (702x, 96x, 4x) — a small-integer
  repetition count, not a coordinate, id, or bitfield
- the retail walk row (`000.pza` action 6) reads `[2, 1, 1, 1, 2]` and idle reads
  `[2, 2, 2, 2]`: first and last walk frames held twice as long as the middle,
  which is the conventional shape of a walk cycle
- the attack row (action 14) sums to 10 over 10 frames

This is suggestive, not proof. A search of `fn-0x3d574.asm` / `fn-0x3d6d8.asm`
for a `ldrb` at `+0x8` produced one hit at `0x3d77c`, but it lies in a
misdisassembled data region between function bodies and is not a real consumer.
Until a genuine consumer is found, treat the timing meaning as unconfirmed.

An earlier draft of this note claimed `CGsApp::SetFPS` at `0x39e10` confirmed
the byte counted frame ticks. **That claim was wrong and has been removed.**
`SetFPS` computes a `1000 / fps` millisecond period at `[app+0xb4]` and says
nothing about this byte; the two are unrelated pieces of evidence.

## The tick period is unknown and is not defaulted in the API

`SetFPS`'s concrete `fps` argument is not recoverable from current evidence: no
`bl` to `0x39e10` appears in `z3-armv7.asm`, so the call site is an indirect
vtable dispatch or lives outside the slice.

An earlier draft exported `DEFAULT_ANIMATION_TICK_MS = 1000 / 30`. **That guess
has been removed.** `advance_by_milliseconds` now requires the caller to pass a
nonzero `tick_ms` and returns `AnimationError::UnknownTickPeriod` for zero, so
an unproven period cannot silently enter the runtime through a default. A test
asserts the rejection.

## Implemented

`PzaEntry` exposes `hold_byte()`, `flag()`, correctly aligned `dx()`/`dy()`, and
retains `flags()` returning the raw bytes `[+2, +7]` for existing callers.
`PlayerAnimationCursor` accumulates ticks; `advance_action_by_ticks` holds each
frame for its recorded hold byte and reports `frames_advanced` and `wrapped`.
`advance_by_milliseconds` converts elapsed wall-clock time into ticks with a
caller-owned remainder, so playback speed follows elapsed time rather than how
often the renderer calls it.

## Unknown: PZF multi-piece frame layout (relevant to layer composition)

A PZF frame body is not a single image. Each frame begins with a u16 piece count
followed by per-piece records; `armor/000.pzf` frame 0 declares 6 pieces,
`weapon/001.pzf` declares 2, `head/000.pzf` declares 1. A layer's appearance is
assembled from several sub-images with their own offsets, so indexing a layer by
one shared action frame index cannot reproduce it.

A trial record shape of u16 image, i16 dx, i16 dy, u8 flag plus one extra byte
when the flag is nonzero parses exactly 177 of 214 retail frames. Variants keyed
on flag bit 0, or treating `0xff` specially, both did worse (174/214). Because
no rule reached full coverage, **no PZF piece parser was implemented** and the
lossless `PzfFrame::bytes()` storage is unchanged. Failures concentrate in
`armor/000`, `armor/001`, `armor/003`, `head/003`, `side_hand/000`,
`weapon/002`, `weapon/003`, `effect/003`, where a declared count decodes as an
implausible value (4097, 262), indicating a variable stride. Next target is the
PZF frame decoder at `0xc63b8`..`0xc676c`.

## Not addressed by this slice

- Which PZA action row each direction uses; anchors 0/6/14 still stand.
- Per-layer action rows; the single-cursor model remains shared, so independent
  armor/hand/head/weapon indices are still unproven.
- The compass meaning of direction codes `0xbf..=0xc7`.
- No performance measurement of any kind was taken.
