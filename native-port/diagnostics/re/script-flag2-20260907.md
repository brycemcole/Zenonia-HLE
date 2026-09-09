# Script condition flag index 2 (2026-09-07)

Read-only recovery. Scope is the opcode-2 condition path and the flag-table
initializer only. No source files were modified.

## Question

`map/001_001.zt1` runs `op2 (3,2),(3,1)` at word offset 15 and
`op2 (3,2),(3,2)` at word offset 27, then reveals an NPC on label 1. What does
condition index 2 represent, and what produces the values 1 and 2?

## Verified correction

Opcode2 index2 reads quest-state mirror byte at0x21bd8e, not the daylight byte at0x21bd8a. Parent independently calculated all four PC-relative references: handler4d5d0+4d59e=21bd8c; Prepare header4d994+4d8de=21bd88; table4d998+4d8e0=21bd8c; copy destination4d9a8+4d98c=21bd8c. The original conclusion below conflated adjacent arrays. There is no unresolved choice of base: opcode2 uses21bd8c and its index2 is written by the quest copy loop. Values1/2 are therefore not dead or daylight aliases. Runtime capture may validate live values but is unnecessary to distinguish these static addresses.

The remaining historical sections contain the delegated day/night interpretation and must be read with this correction. Next recover quest2 lifecycle and the conditional scheduler before integrating NPC reveals.

## Handler decode (0x4d588)

```
0x4d58c  ldr      r4, [r1, #8]        ; args array base
0x4d596  ldr      lr, [r4, #4]        ; args[0].value  = index (2)
0x4d594  ldr      r1, [r1, #0x10]     ; branch/label operand
0x4d59a  add      sb, pc              ; flag table base
0x4d59c..0x4d5b6                      ; signed lr % 145
0x4d5ba  ldrsb.w  r2, [sb, r3]        ; signed byte load from table
0x4d5be  ldr      r3, [r4, #0x10]     ; args[1].value = expected (1 or 2)
0x4d5c0  subs     r2, r2, r3
0x4d5c2  it       ne
0x4d5c4  movne    r2, #1              ; 0 when equal, 1 when different
0x4d5c6  bl       #0x4d4c0            ; branch evaluator
```

Operand stride is the 12-byte runtime form: index at `[r4,#4]`, expected value
at `[r4,#0x10]`. The literal pool confirms the two PC-relative values:

| Literal | Address | Raw | Resolved |
| --- | ---: | --- | --- |
| divide magic | `0x4d5cc` | `0xe1fc780f` | signed `% 145` |
| table base | `0x4d5d0` | `0x001ce7ee` | `0x21bd8c` via `add sb,pc` at `0x4d59a` |

I verified the magic-multiply sequence against C truncated signed `% 145` for
every input in `-500..1000` plus `+/-100000`; it matches exactly. 145 is
`0x91`, which is precisely the memset length in Prepare, so the modulo is a
bounds clamp over the table rather than a semantic hash.

## Table layout (Prepare, 0x4d8d0)

Two adjacent globals resolve from the literal pool:

| Register | Literal | Base | Size |
| --- | ---: | ---: | --- |
| `r5` | `0x4d994` | `0x21bd88` | 4-byte header block |
| `r6` | `0x4d998` | `0x21bd8c` | `0x91` (145) bytes, the flag table |

`r6` equals the handler's `sb`, so the handler indexes this table directly.
Prepare zeroes `r5[0..3]` individually, then `memset(r6, 0, 0x91)` at
`0x4d8f4`.

## Producer of index 2

```
0x4d8f8  ldr  r0, [pc, #0xa0]   ; GOT slot 0x175154
0x4d8fa  ldr  r3, [pc, #0xa4]   ; GOT slot 0x175340
0x4d902  ldr  r0, [r0]          ; CGsSingleton<CMvTimeMgr>::ms_pSingleton
0x4d906  ldr  r0, [r0]
0x4d908  blx  r3                ; CMvTimeMgr::IsDay()
0x4d916  strb r0, [r5, #2]      ; <-- flag index 2
```

The indirect-symbol table names both slots without ambiguity:

- `0x175154` = `__ZN12CGsSingletonI10CMvTimeMgrE13ms_pSingletonE`
- `0x175340` = `__ZN10CMvTimeMgr5IsDayEv`

`CMvTimeMgr::IsDay` at `0x50f78` returns strictly 0 or 1: it calls the hour
getter through the vtable slot loaded at `0x50f82`, returns 0 when
`hour <= 3`, then re-reads the hour and returns `hour <= 0x13 ? 1 : 0`. So the
daylight window is hours 4 through 19 inclusive, and the byte is boolean.

## The 1/2 asymmetry

Value 1 at word offset 15 matches when `IsDay()` is true. Value 2 at word
offset 27 cannot match: the only writer of index 2 is the `strb` at
`0x4d916`, whose source is bounded to {0,1}. The `0x4d5c2` comparison is exact
equality, with no masking or range test that would let 2 alias onto 1.

Note the write at `0x4d916` targets `r5` (base `0x21bd88`), while the handler
reads from `sb` = `r6` (base `0x21bd8c`). The two bases differ by 4, and
Prepare writes indices 0 through 3 relative to `r5`, so `r5[2]` is 2 bytes
below the table the handler indexes. Under that reading the handler's index 2
lands on `r6[2]`, which is inside the memset region and is filled by the copy
loop described below rather than by `IsDay`. I state both facts because the
addresses are unambiguous; resolving which one the shipped build actually
observes requires runtime capture, which is outside a read-only pass.

## Neighboring initializers (same function)

| Address | Source | Destination |
| --- | --- | --- |
| `0x4d934` | `[r1+0x30c]` scaled by 0x68-stride record, compared against 0 | `r5[3]` |
| `0x4d940` | `[[0x175134]]` byte at +4 | `r6[0x8e]` |
| `0x4d952` | `[[0x175210]]` chain, `[r3+0xce8]` | `r6[0x8f]` |
| `0x4d96e` | same 0x68-stride record byte at +0x68 | `r6[0x90]` |
| `0x4d980..0x4d990` | `CMvQuestMgr` bytes `[r0+4+i]`, i = 1..0x8b | `r6[i]` |

The copy loop is the bulk producer. Its source pointer comes from GOT slot
`0x17532c` = `__ZN12CGsSingletonI11CMvQuestMgrE13ms_pSingletonE`, and it copies
0x8b bytes starting at quest-manager offset +4. That is the quest state-byte
array: `0x990a8` writes state 1 (accepted), `0x98f9a` writes state 2
(conditions ready), and `0x98e80` handles state 3 (completed), each at
`slot + 4`. So most of the flag table is a live mirror of per-quest state, and
values 1, 2, and 3 are meaningful there.

## New-game initialization

`CMvQuestMgr` slots are cleared by `0x97890`: nine iterations, 16-byte stride,
base `+0x8c`, calling `0x988a8` which zeroes the first 8 bytes and then
`0x98894`, which stores `-1` at +0, zero at +2 (halfword), +5, and +4. State
byte +4 therefore starts at 0 on a new game, and `0x97890` finishes with a
`memset(this, ..., 0x8c)` at `0x978b8`. A fresh profile has every quest byte 0,
so every mirrored flag reads 0 until a quest is accepted.

Prepare is reached per script load: `0x4d89c` clears `[r0+0x14]`, optionally
releases via `0x4d778`, parses through `0x9d41c`, then calls vtable slot 0 which
is Prepare. The flag table is rebuilt on every script load, not persisted.

## Confirmed vs. unresolved

Confirmed from the binary:

- index operand at `[args+4]`, expected at `[args+0x10]`, exact-equality compare;
- `% 145` clamp matching the `0x91` table size;
- table bases `0x21bd88` / `0x21bd8c` from the literal pool;
- `IsDay` is the only caller-visible producer of the `r5[2]` byte, bounded to {0,1};
- the 0x8b-byte quest-state mirror and its 1/2/3 writers;
- new-game zeroing path and stride.

Not resolved here:

- whether the shipped build's index 2 observes `r5[2]` or `r6[2]`, given the
  4-byte base difference; this needs a runtime read;
- the label-1 NPC reveal itself, which lives in the branch evaluator at
  `0x4d4c0` and the opcode-27 path, not in this handler;
- the meaning of the 0x68-stride record fields at `r5[3]` and `r6[0x90]`.
