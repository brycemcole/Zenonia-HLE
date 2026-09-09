# Player action group numbers: original callsite evidence

Recovered 2026-09-07 from the ARMv7 slice
`native-port/diagnostics/re/z3-armv7.thin` (sha in `binary.sha256`) and the
retail data package under
`build/evidence/guest-package/Payload/zenonia3.app`. Continues
`animation-direction-20260907.md`, which established the
`action*4+direction` index form at `0x880f4` but left the action numbers
themselves unknown. Nothing in `src/` was modified.

## Summary of what is now proven

The action number is not a frame-count-derived guess and does not have to be.
The binary exports C++ symbols, and the action number is a primary key into a
shipped retail table, `data/XlsPCAction.zt1`, whose first column stores the
action number itself. That self-identifying column lets the row mapping be
checked rather than assumed.

Proven: the set of table-backed action numbers is exactly
`{2, 6, 7, 8, 9, 10}`, the action field lives at object `+0x40`, action `-1`
is the reset/no-action sentinel, and the previous action is preserved at
`+0x42` on every change so the object can return to it.

Not proven: which of those numbers is idle, which is walk, and which is the
basic sword attack. The naming evidence does not exist in this slice. That
gap is stated explicitly in "What is still unrecovered" and the native
renderer should not be changed off this note alone.

## Method correction: the slice has a symbol table

`z3-armv7.nm` carries 1519 entries, 821 of them `T` text symbols, including
mangled Itanium C++ names such as
`__ZN9CMvObject18DoChangeActionLoadEi7EnumDir` at `0x3d270`. In addition,
`LC_DYSYMTAB` external relocations (`extreloff 2250560`, `nextrel 4705`)
name vtable slots whose file-resident word is zero. Reading those relocations
identifies methods that raw pointer scanning cannot see.

Because inline literal pools desynchronise a linear Thumb sweep (a naive
capstone pass over `__text` stops after 16 instructions), the scan used
`skipdata`, yielding 538175 decoded positions across `__text`
(`0x30a0`..`0x14475e`). Instruction addresses quoted below were each
re-disassembled from their own entry point with `disasm-thumb-range.py` and
are not taken from the skipdata sweep alone.

## The player vtable is CMvPlayer, confirmed by name

The vtable at `0x178f10` is the player's. Relocation records name its slots:

| Slot | VA | Named method |
| --- | ---: | --- |
| `+0x28` | `0x178f38` | `CMvPlayer::IsAlive()` |
| `+0x48` | `0x178f58` | `CMvBattleObject::GetAttackDir()` |
| `+0x54` | `0x178f64` | `CMvObject::DoChangeActionLoad(int, EnumDir)` |
| `+0x64` | `0x178f74` | `CMvPlayer::GetCurrentAniFrameHeight()` |
| `+0xd4` | `0x178fe4` | `CMvPlayer::LoadPatrol(int)` |
| `+0xe8` | `0x178ff8` | `CMvPlayer::IsFinalCombo()` |
| `+0x104` | `0x179014` | `CMvCharacter::DoAIAttack()` |

Slots `+0x4c`, `+0x50`, `+0x74` and `+0x100` hold direct Thumb pointers
(`0x880f5`, `0x93ead`, `0x931f9`, `0x964dd`) and carry no relocation, so
they are player-local overrides with no recoverable name. Slot `+0x100`
overrides `CMvCharacter::DoAttack()`, which is named at the same ordinal in
three sibling vtables (`0x176e54`, `0x1775f0`, `0x178c2c`); this identifies
`0x964dc` as `CMvPlayer::DoAttack()` by ordinal correspondence, not by a
direct symbol.

A second player vtable copy for a secondary base sits at `0x1791bc`
(`DoChangeActionLoad` at `0x1791f0`); it mirrors the same ordinals.

## The action field is object +0x40, with the previous action saved at +0x42

`0x886a4` is the action-change core. At `0x886d6` it loads the current
action as a signed halfword from `[r4,#0x40]` and compares it with the
requested action in `r8`; at `0x886e4` it compares the current direction byte
`[r4,#0x44]` with the requested direction. If both match it sets `sl = 1`,
the "already in this action and direction" flag, which suppresses a restart.

The commit sequence at `0x88724`..`0x8874c` is explicit:

| Address | Instruction | Meaning |
| ---: | --- | --- |
| `0x88724` | `ldrh.w r3,[r4,#0x40]` | read outgoing action |
| `0x8872a` | `strh.w r8,[r4,#0x40]` | store new action |
| `0x88730` | `strh.w r3,[r4,#0x42]` | save outgoing action to +0x42 |
| `0x8873a` | `strb.w r6,[r4,#0x44]` | store new direction |
| `0x88744` | `strbne.w r6,[r4,#0x45]` | conditional facing copy |

`+0x42` is therefore the previous-action slot and is the mechanism by which a
transient action returns to whatever preceded it. The same
save-then-overwrite pair appears independently at `0x8c878`..`0x8c882`,
where the outgoing action is copied to `+0x42` before a stacked action is
written to `+0x40`.

At `0x88784` the function tail-calls vtable slot `+0x54`
(`DoChangeActionLoad`) with the new action in `r1` and direction in `r2`,
which is what actually loads the animation group. This closes the loop to the
`action*4+direction` computation at `0x880f4` documented previously.

### Action -1 is the reset sentinel, not a group

`0x97eac`..`0x97eb0` writes literal `-1` into `[r4,#0x40]`. Six separate
`+0x50` dispatch sites pass `r1 = -1`. In `0x8eef8` the `-1` case
(`0x8ef0a`) zeroes both timers at `+0xc9a` and `+0x4e8` instead of setting
one. `-1` clears the action; it must never be used as a PZA row index.

## Decisive evidence: XlsPCAction row selection at 0x8e4b4

`XlsPCAction` is entry 3 in the table-name array based at `0x177cb8`
(strings at `0x158bfc`). The shipped file
`data/XlsPCAction.zt1` is 371 bytes: an 8-byte header
(`u32` compressed size `371`, `u32` inflated size `1049`) followed by a zlib
stream. Inflated it begins with magic `GXL` plus `0x01`, then `u16` column
count `16`, `u16` row count `15`, and a 25-byte header before 1024 bytes of
body, i.e. 64 rows of 16 bytes.

`0x8e4b4` converts an action number into that table's row index. Read
directly:

| Address | Instruction | Meaning |
| ---: | --- | --- |
| `0x8e4b4` | `cmp.w r1, #-1` | `-1` means "use current" |
| `0x8e4ba` | `ldrsheq.w r1,[r0,#0x40]` | load current action from `+0x40` |
| `0x8e4be` | `cmp r1, #2` then `bgt` | actions `<= 2` collapse to column 0 |
| `0x8e4c2` | `movs r1, #0` | column 0 |
| `0x8e4c6` | `subs r3,r1,#6` / `cmp r3,#4` / `bls` | accept `6..10` |
| `0x8e4cc` | `sub.w r3,r1,#0xb` / `cmp r3,#9` / `movhi r1,#-1` | accept `11..20`, else reject |
| `0x8e4da` | `subs r1, #5` | column = action - 5 |
| `0x8e4dc` | `ldr.w r0,[r0,#0xce8]` | class id from `+0xce8` |
| `0x8e4e0` | `lsls r0,r0,#4` | class * 16 |
| `0x8e4e2` | `add r0,r1` | row = class*16 + column |

So the row index is `class*16 + column`, where column is `0` for actions
`0..2` and `action-5` for actions `6..20`. Actions `3`, `4`, `5` and
`>= 21` have no table row at all.

### The table's first column stores the action number, verifying the mapping

Byte 0 of each row in the inflated body:

| Class | Column 0..5 (byte 0 of row) |
| ---: | --- |
| 0 | `2, 6, 7, --, 9, 10` |
| 1 | `2, 6, 7, 8, 9, 10` |
| 2 | `2, 6, 7, --, 9, 10` |
| 3 | `2, 6, 7, 8, 9, --` |

`--` denotes `0xff`. Column `c` holds action number `c + 5` for `c >= 1`,
and column 0 holds `2`. This is exactly the inverse of the arithmetic at
`0x8e4b4`, computed from an independent artifact (a 2012 data file) against
code. The row mapping is confirmed, not assumed.

It also fixes the meaning of the `<= 2` branch: actions `0`, `1` and `2`
share one table row whose key is `2`. They are three distinct animation
groups that share one set of table parameters, so table identity cannot
separate action 0 from action 1.

Columns 6..13 carry rows with no action key (`0xff` in byte 0) and are
reached only through the `11..20` branch. Class 0 column 1 values are
`3, 2, 6, --, 3, 3, 10, 6, 12, 8, 10, 7, 8, 7`.

### Named getters that read this table

Eleven call sites request table 3. Each passes a fixed column to the accessor
`0xba514`:

| Getter | Table column | Row source |
| ---: | ---: | --- |
| `0x8ebd0` | 0 | via `0x8e8a0`, keyed on `+0xce0` |
| `0x8eba8` | 14 | via `0x8e8a0` |
| `0x8ec30` | 13 | action from `+0x40` directly, no `0x8e4b4` |
| `0x8ec5c` | 7 | via `0x8e4b4` |
| `0x8ed14` | 11 | via `0x8e4b4` |
| `0x8ec98` | caller-supplied | via `0x8e4b4` |
| `0x8ed3c` | caller-supplied | via `0x8e4b4` |

Thin wrappers pin the caller-supplied column: `0x8ecd4` passes `3`,
`0x8ecec` passes `2`, `0x8ed04` passes `1`, `0x8ed70` passes `10`. The
column meanings are not recovered; no string or symbol names them.

## Attack: CMvPlayer::DoAttack at 0x964dc

`0x964dc` is reached through player vtable `+0x100` and overrides
`CMvCharacter::DoAttack()`. Its structure constrains the attack action
without naming it.

The entry guard at `0x964f4`..`0x96510` decrements a signed halfword counter
at `+0xc9a` and, when it reaches zero, calls `0x8eef8` with `r1 = -1`. That
is the attack cooldown expiring and clearing the action. `+0xc9a` is written
only by `0x8eef8` (at `0x8ef30`) and decremented only here.

`0x8eef8` is the combo/cooldown setter:

| Address | Behaviour |
| ---: | --- |
| `0x8ef00` | `str r1,[r5,#0xda0]` records the combo selector |
| `0x8ef06` | `cmp r1,#1` selector 1 path |
| `0x8ef1c` | reads table via `0x8e7c4` (table `0xb`, column 3) |
| `0x8ef2a` | adds `rand(100)` from `0xbba0c` |
| `0x8ef30` | `strh.w r0,[r5,#0xc9a]` sets attack timer |
| `0x8ef36` | selector 0 path, table column 4 via `0x8e794` |
| `0x8ef4a` | `strh.w r0,[r5,#0x4e8]` sets the other timer |
| `0x8ef0a` | selector `-1` zeroes both timers |

`DoAttack` calls `0x8eef8` with selector `1` or `2` at `0x9673a`, with `3`
at `0x96762`, and with `-1` at `0x96794`. The selector is chosen by a
`rand(100)` comparison against `0x32` at `0x96738`. These are combo-branch
selectors written to `+0xda0`, and `+0xda0` is compared against `1`, `2`,
`3` at `0x966fc` and `0x9676c`.

Caution: `+0xda0` (combo selector) and `+0x40` (action) are different
fields, read through different accessors, with overlapping small-integer
ranges. The values `1`, `2`, `3` passed to `0x8eef8` are combo selectors and
are not action group numbers. Do not fold them into the action space.

The actual attack action is committed through vtable `+0x74` (`0x931f8`), not
by an immediate in `DoAttack`: `0x966a4`..`0x966b6` loads `[r3,#0x74]`, sets
`r1 = -1`, `r3 = 1`, and dispatches; `0x966de` and `0x967ca` repeat the same
pattern. Because `r1` is `-1` ("keep current action") at all three sites,
`DoAttack` contains no attack action constant. The number is decided
downstream. This is the single reason the basic sword attack group cannot be
read off this function.

## Special-state action substitution at 0x93eac (player vtable +0x50)

Confirming and extending the earlier note: `0x93eac` rewrites the action
before forwarding.

| Address | Instruction | Meaning |
| ---: | --- | --- |
| `0x93f08` | `cmp r5, #1` | is the requested action `1`? |
| `0x93f0c` | `movne r5, #0x15` (21) | non-1 becomes 21 |
| `0x93f0e` | `moveq r5, #0x16` (22) | action 1 becomes 22 |
| `0x93f3a` | `cmp r5, #1` | second predicate |
| `0x93f3e` | `movne r5, #0x17` (23) | non-1 becomes 23 |
| `0x93f40` | `moveq r5, #0x18` (24) | action 1 becomes 24 |

The `21..24` band is beyond the `0x8e4b4` acceptance range (`<= 20`), so
these substituted actions have no `XlsPCAction` row. They are state-modified
variants of a base action.

The predicate distinguishes action 1 from everything else. The early-accept
filter in `0x931f8` at `0x9323c`..`0x93256` accepts current actions `0`,
`1`, `0x15`, `0x16`, `0x17`, `0x18` and rejects all others. Actions `0` and
`1` are therefore the two ordinary, interruptible states, and only action 1
has a distinct special-state variant. This is consistent with `0` and `1`
being idle and walk in some order, but it does not determine which is which,
because the filter treats them symmetrically and the substitution predicate
only proves that action 1 is distinguished, not what it depicts.

## The movement site at 0x986e6 is suggestive but not conclusive

The strongest positional hint is in `CMvPlayer` around `0x986c8`:

| Address | Instruction |
| ---: | --- |
| `0x986ea` | `movs r1, #1` sets action 1 |
| `0x986f2` | `ldr r5,[r3,#0x50]` player action setter |
| `0x986f8` | `blx r5` |
| `0x986fa` | `ldrh r1,[r4,#0x2e]` read Y |
| `0x98700` | `adds r1,#1` increment Y by one tile |
| `0x98706` | `bl 0x87a00` commit position |

Action `1` is set immediately before a one-tile coordinate change. The same
shape recurs at `0x98164`..`0x9817c`, again action `1` then `[r2,#0x2e]+1`.
`+0x2c` and `+0x2e` are the tile coordinates already established by the
movement helper at `0x881a0`, whose TBB at `0x881e6` adjusts exactly these
fields.

This is adjacency, not proof. Both sites sit behind a guard requiring the
animation resource at `getter->0x10->0x10` to exceed 1, and the surrounding
function also handles ladder and stair traversal (`IS_UPSTAIR_DOOR` is a
named symbol at `0x88adc`, and `0x98716` loads constant `9` and `0x2d` for a
different effect path). A stair-climb animation would produce the same
set-action-then-move-one-tile shape. Treat action 1 as the leading candidate
for walk, not as established.

## What is still unrecovered

- Which action number is idle and which is walk. Actions `0`, `1` and `2`
  share table row `class*16`, are treated symmetrically by the `0x931f8`
  filter, and no string, symbol, or enum in the slice names them. The
  `0x986e6` movement adjacency favours action 1 for walk but does not exclude
  a stair or ladder motion.
- The basic sword attack group number. `DoAttack` at `0x964dc` passes
  `r1 = -1` at all three of its `+0x74` dispatch sites, so it commits no
  action constant. The value is chosen inside `0x931f8` or below.
- Column meanings in `XlsPCAction`. Sixteen columns are read by fixed index;
  none is named. Column 1 is plausibly a frame or duration count given its
  range (`1..18`), but nothing proves it, and per the standing rule in
  `animation-pza-entry-timing-20260907.md` no timing meaning should be
  inferred from value distribution alone.
- Return-to-idle timing. The mechanism is recovered: `+0x42` holds the
  previous action and `+0xc9a` is a countdown that fires `0x8eef8(-1)` at
  zero. But the countdown's initial value comes from table `0xb` columns 3
  and 4 plus `rand(100)`, and the tick period remains unknown, exactly as
  `animation-tick-step-20260907.md` records. No wall-clock duration is
  derivable.
- Diagonal policy. Unchanged from `animation-direction-20260907.md`.

## Guidance for the native renderer

The renderer currently always draws group 0. This note does not license
changing that to a specific walk or attack group, because the naming is not
proven. It does license three concrete changes that are proven:

1. Treat action `-1` as no action and never index a PZA row with it.
2. Model the previous-action slot: a transient action must restore the value
   saved at `+0x42` rather than falling back to a hardcoded 0.
3. Restrict any future action-to-row lookup to `{2}` together with
   `{6..20}`, using
   `row = class*16 + (action <= 2 ? 0 : action-5)`, and reject `3`, `4`, `5`
   and `>= 21` rather than clamping them.

Deciding idle versus walk versus attack requires either a runtime trace of
`+0x40` under known input, or recovery of the `0x931f8` interior where the
attack constant is finally chosen. Neither was attempted here.

## Reproduction

    cd native-port/diagnostics/re
    python3 disasm-thumb-range.py 0x8e4b4 0x8e4e6    # action -> table row
    python3 disasm-thumb-range.py 0x886a4 0x88750    # action commit, +0x42 save
    python3 disasm-thumb-range.py 0x8eef8 0x8ef50    # combo selector / cooldown
    python3 disasm-thumb-range.py 0x964dc 0x96620    # CMvPlayer::DoAttack
    python3 disasm-thumb-range.py 0x93eac 0x93f60    # special-state substitution
    python3 disasm-thumb-range.py 0x986c8 0x98710    # action 1 before tile move

Table extraction (read-only):

    python3 -c "
    import zlib, struct
    p='build/evidence/guest-package/Payload/zenonia3.app/data/XlsPCAction.zt1'
    d=open(p,'rb').read()
    print(struct.unpack_from('<II', d, 0))
    raw=zlib.decompress(d[8:])
    body=raw[-1024:]
    for cls in range(4):
        print(cls, [body[(cls*16+c)*16] for c in range(6)])
    "



---

## Correction and continuation, second pass

### The accepted-set claim in the first pass was wrong

The earlier summary said the accepted set is `{2}` together with `{6..20}`
while also saying `<= 2` maps to row 0. Both halves described the same code
but the first was stated as if actions `0` and `1` were rejected. They are
not. The exact guards at `0x8e4b4`, re-read instruction by instruction:

| Address | Instruction | Signedness | Effect |
| ---: | --- | --- | --- |
| `0x8e4b4` | `cmp.w r1, #-1` | — | `-1` substitutes the current action |
| `0x8e4ba` | `ldrsheq.w r1,[r0,#0x40]` | **signed** halfword load | current action is signed |
| `0x8e4be` | `cmp r1, #2` | — | sets flags |
| `0x8e4c0` | `bgt 0x8e4c6` | **signed** (`GT`) | only `r1 > 2` leaves the row-0 path |
| `0x8e4c2` | `movs r1, #0` | — | column 0 |
| `0x8e4c6` | `subs r3,r1,#6` then `cmp r3,#4`; `bls` | **unsigned** (`LS`) | accepts `6..10` |
| `0x8e4cc` | `sub.w r3,r1,#0xb`; `cmp r3,#9`; `movhi r1,#-1` | **unsigned** (`HI`) | accepts `11..20`, else `-1` |

The branch at `0x8e4c0` is `BGT`, a signed comparison, and the value it
tests was loaded by `LDRSH`. So the row-0 path is taken for every action
`<= 2` **as a signed quantity**, which includes `0`, `1`, `2` and also every
negative value. The two range checks that follow are unsigned (`BLS`,
`MOVHI`), but they are only reached when `r1 > 2`, so the unsigned
reinterpretation never sees a negative input and the two signednesses do not
conflict.

Corrected statement: the function returns a valid row for all actions
`<= 2` and for `6..20`. It returns `-1` only for `3`, `4`, `5` and `>= 21`.
Actions `0` and `1` are accepted and map to row `class*16`, exactly like
action `2`.

**Withdraw the earlier rejection guidance.** Point 3 of "Guidance for the
native renderer" above should read: reject only `3`, `4`, `5` and `>= 21`;
map everything `<= 2` to column 0. Do not reject `0` or `1`.

A separate and genuinely negative check exists one level up, and it is what
the first pass conflated with the guard. At `0x8ec6e`..`0x8ec78` (and
identically at `0x8eca4`, `0x8ed48`) the **caller** tests the returned row
with `cmp r0,#0` / `movlt r0,#-1` / `blt`, a signed `LT`. That rejects the
`-1` sentinel the row function returns for out-of-range actions. The
rejection happens on the row, not on the action.

### 0x931f8 interior: the attack constant is not there either

Following the chain from `CMvPlayer::DoAttack` downward, the action value
continues to be passed as `-1` rather than as a literal:

- `0x931f8` itself calls slot `+0x50` at `0x93220` with `r1 = 0` taken from
  `movs r1,#0` at `0x93216`, but only on the `r2 == 0` branch guarded by
  `cbnz r6` at `0x9320c`; `r2` is the caller's change-flag, not an action.
- Its second dispatch at `0x93332` passes `r1 = sl`, a register carrying the
  caller's value, and its third at `0x93344` forwards to `0x88308`.
- Slot `+0x78` (`0x924e4`) dispatches slot `+0x74` twice, at `0x925fe` and
  `0x926a4`, and both load `r1` from `r8`, which was itself initialised from
  `-1` at `0x92572`..`0x92578` or from the pathfinder `0x40138`.
- Slot `+0x1d4` (`0x9496c`) passes `r1 = -1` at `0x949a4`.

Across every `+0x74` dispatch site in the binary, a literal `r1` appears at
only six call sites, and none is in the player attack path: `r1=1` at
`0x51674`, `0x858c6`, `0x892c2`; `r1=2` at `0x6b466`; `r1=3` at `0x91048`;
`r1=0` at `0xa88a8`; `r1=-1` at `0x63a94`. The three `r1=1` sites sit in
script, network and door code respectively, not in combat.

The conclusion from the first pass therefore holds and is now stronger: the
basic sword attack group number is never written as an immediate anywhere in
the reachable player attack path. It is carried in from data or from a
runtime field. `0x9389c` is the closest candidate for the point of decision —
it takes an action in `r1`, remaps it through a signed byte table at
`0x938f2` (`ldrsb r6,[r3,r6]`), and dispatches slot `+0x78` at `0x939dc` —
but the table it indexes resolves to VA `0x16de28`, whose leading bytes are
`2, 3, 0, 1`. That is a permutation of the four cardinal direction codes
established in `animation-direction-20260907.md` (N0, E1, S2, W3), i.e. a
direction-reversal map, not an action map. `0x9389c` remaps **direction**,
not action.

### Direction semantics independently reconfirmed

`0x8f2d8` provides a clean, independent confirmation of the cardinal codes
recovered earlier, from a different function than the `0x881a0` TBB:

| Address | Instruction | Meaning |
| ---: | --- | --- |
| `0x8f2e4` | `cmp r1,#2` / `moveq r3,#1` | direction 2 is excluded |
| `0x8f2ec` | `cmp r1,#0` / `orreq` | direction 0 is excluded |
| `0x8f2f8` | `cmp r1,#1` | direction 1 versus 3 |
| `0x8f304` | `ldrb r1,[r0,#0x2a]` then `adds r1,#1` | direction 1 increments X |
| `0x8f30c` | `ldrb r1,[r0,#0x2a]` then `subs r1,#1` | direction 3 decrements X |

Directions 1 and 3 move along X in opposite senses; 0 and 2 are filtered out
of this X-axis path entirely. This matches E1/W3 and N0/S2 from the TBB at
`0x881e6` exactly, derived independently. The cardinal mapping is now
corroborated twice and can be treated as settled.

### Net position on the three requested groups

| Group | Status | Best evidence | Why not proven |
| --- | --- | --- | --- |
| idle | **not proven** | action `0` or `1`, both accepted by the `0x931f8` filter at `0x9323c` | `0`, `1`, `2` share row `class*16`; filter treats `0` and `1` symmetrically |
| walk | **not proven** | action `1` at `0x986ea` immediately before the one-tile Y increment at `0x98700`; repeated at `0x98164` | same function also handles stair and ladder traversal; a stair pose would produce an identical shape |
| basic sword attack | **not proven** | committed through slot `+0x74` at `0x966b6`, `0x966de`, `0x967ca` | all three pass `r1 = -1`; no literal action constant exists in the player attack path |

Action `1` is distinguished from all other actions by the substitution
predicates at `0x93f08` and `0x93f3a`, which is consistent with it being the
one ordinary action that has special-state variants. That is suggestive of
walk but remains circumstantial; it does not exclude idle.

No frame-count reasoning was used to reach any statement above, and none of
the three group numbers should be hardcoded into the renderer on this
evidence.

### Remaining route to a proof

Two options, neither attempted here because both exceed this note's scope:

1. Instrument `+0x40` in the touchHLE guest runtime and record the value
   under scripted input (stand still, walk one tile, single attack). This is
   a silent simulator-side read and would settle all three numbers directly.
2. Recover `0x8f5d8` and `0x8ee30`/`0x8edd8`, which read table `0x13` and
   feed `0x9389c`. If the attack action is data-driven, it is most likely
   stored there.


## Parent verification correction: 0x931f8 change-flag polarity

Direct disassembly of0x9320c is cbnz r6,0x93212. The path with r6==0 branches at0x93210 directly to0x93224, bypassing the action0 dispatch. Therefore the slot+0x50 call at0x93220 occurs when the change flag is nonzero, contrary to the earlier description. r8 carries original argument r1 (0x93206); at dispatch r1=0 and r2=r8. This correction does not yet establish a named idle/walk/attack group. Also0x88308 rewrites r1 from r3 masked by object+0x21 before calling slot+0x80, so treating every forwarded r1 as an unchanged action is invalid.

## Parent verification: row helper and argument identity

At8e4b4 argument -1 first substitutes signed object+40 (8e4ba), so it is not simply a rejected no-action group in this helper. For invalid positive actions,8e4d4 assigns offset=-1, then8e4dc..8e4e2 unconditionally computes (class<<4)+offset. Thus class1 returns15, class2 returns31, class3 returns47, not -1. Previous text claiming all invalid actions return -1 is false. No native lookup implementation should be based on that rejected claim.

At9331a sl is tested for zero; only zero reaches9332c mov r1,sl, so the second slot+50 dispatch also receives action0. At9332e r2=r8, where r8 is the original first argument captured93206. Combined with the first dispatch93216 r1=0 and9321e r2=r8, this establishes that treating the original r1=-1 in this path as an attack-action sentinel was unjustified: it occupies the direction argument of action change. Further resolve slot+50 before assigning named action semantics.

## Parent verification: resolved action change argument chain

Direct player vtable reads:178f60 (slot50)=93ead,178f84(slot74)=931f9,178f90(slot80)=40b15,179010(slot100)=964dd. At93ec0 r5 captures r1 (action),93ec2 r6 captures r2(direction). Direction -1 substitutes object+44 at93ef4. At93f54/56 these become r1/r2 passed to886a4, which stores r1 into object+40 (8872a) and r2 into object+44 (8873a). This independently proves slot50 argument positions, rather than inferring from an unnamed call. The931f8 path therefore requests action0 and passes its incoming r1 as direction at both93220 and93332. Special-state substitutions at93f0c/0e and93f3e/40 can turn action0 into21 or23 and action1 into22 or24. Named state meanings remain unproven.

## Parent verification: slot80 is coordinate placement

Player slot80 resolves40b15. At40b1a r2=-1 substitutes tileX from+26 or+2a, and at40b34 r3=-1 substitutes tileY from+27 or+2b. The function calls slot1c with these coordinates at40b62..40b6a and type-dependent mask40/80. This is coordinate placement, not an animation-action selector. The931f8->88308->slot80 path cannot be used as evidence that an attack action is data-driven. At966a2 the path reaching966b6 has r2=0 from object+6c, and passes r1=-1 plus stack x/y=-1; combined with931f8 this branch skips initial action-change, then requests action0 when sl==0, then coordinate placement. It is a reset/placement branch within DoAttack, not proof of the actual attacking group. Trace alternate DoAttack branches and slot10c next.

## Parent recovery: combo dispatch route

DoAttack967b4 passes direction sentinel -1 to player slot188, resolved directly at179098 to92235. Handler92234 saves this argument on stack, computes combo ordinal byte+ce0+1 at922b0..922b6, calls8f26c with pointer to saved direction and ordinal, then922d0 calls8ebd0(ordinal),922de calls8ebf8(saved_direction, returned_value), increments+ce0 and calls3e970(saved_direction). This is a distinct combo execution route, unlike the reset/placement path previously followed by the agent. Next inspect8ebd0/8ebf8/3e970 for actual action commit. Player slot10c resolves41ab5.

## Parent recovery: actual combo action commit

8ebd0 calls8e8a0 to compute row, loads table3 via69d6c, then reads column0/row at8ebe8..8ebec via ba514.8ebf8 receives direction r1 and action r2; unless action==-1 it forwards action directly as r1 to slot50 at8ec28, direction as r2. This proves table output is the actual committed action.8e8a0 uses combo ordinal (or+ce0 for-1), computes delta=8e87c(-1)-8e858(-1), chooses offset ordinal+3-delta if ordinal>delta, otherwise max(0,min(delta,ordinal-1)), and returns(class<<4)+offset. Resolve the two delta getters and verify table3 identity before integrating actual attack groups.3e970 afterward stores direction in+180 and invokes slot98; it does not choose the action in this route.

## Parent proof: first ordinary combo action2

Table-name array177cb8 direct pointer entries:0 XlsChar,1 XlsPCNew,2 XlsPCStatUp,3 XlsPCAction.8e858 reads table1 column2 at class row;8e87c reads column1. Retail XlsPCNew record30 bytes, last120 payload bytes, offsets18/19 give SwordKnight5/2 (delta3), ShadowHunter6/2(delta4), MechanicLauncher5/2(delta3), NatureShaman5/1(delta4). First ordinal1 thus takes lower branch in8e8a0 and offset0. XlsPCAction class rows0/16/32/48 all have action2 in column0. Combined with92234->8ebd0->8ebf8->slot50->886a4 chain, first ordinary combo action is2 for all four classes. PZA index remains action*4+direction, so first-attack rows8..11. Combo acceptance/timing/return state still require integration, and walk remains unresolved.

## Normal walking action confirmed (2026-09-08)

Player addresspoint178f10 slot78 at178f88 ->924e5. Handler924e4 forwards to common movement45ab0 at92840 after player-specific gates.45b46 checks movement byte179, then45b5a queries condition2a; absent this condition45b6a sets action1 (condition-present alternative5).45b74..45b7e calls actor virtual50 with this action and requested direction. This establishes normal walking action1 from the movement entry point. UIKit now selects action1 when engineSnapshot.motion==1 rather than rendering idle during movement. Attack still selects2 and idle0. Special-state5 and21..24 substitutions remain unconnected.

Timing lead:45b80..45bca clamps explicit speed at16, otherwise uses actor3c cache or4296c.4296c obtains a speed tier from42774 plus stat33 and modifier4da, clamps0..7 (specialcondition35 uses0..8), then indexes a pointer table at176fc0 and byte index4db. This table and update frequency remain to recover before claiming movement timing parity.

## Movement pixel patterns (2026-09-08)

Table176fc0 points to16d40b,16d41b,16d427,16d42f,16d435,16d439,16d43c,16d43e,16d43f. Firsteight contiguous sequence lengths16,12,8,6,4,3,2,1 yield pixel patterns [1]*16,[2,1,1]*4,[2]*8,[2,3,3]*2,[4]*4,[5,6,5],[8,8],[16]. Special ninth sequence [6,5,4,1] also sums16; following byte is0. Native movement_step_pattern exposes these nine sequences without inventing a wall-clock cadence.15 navigation tests pass /tmp/z3-movement-pattern-tests.log, comparing every sequence against original binary bytes.

42774 returns raw tier byte4d9 unless condition35 returns8.4296c selects pattern and indexes actor4db.42a3c resets4db,179 and3c..3f at movement cleanup. Index advancement, speed-tier initialization and scheduler cadence remain to resolve before replacing the current native90px/sec control path. No runtime speed change in this pass.

## Base player tier and phase advancement (2026-09-08)

47330 calls42774 for base tier, looks up cycle length bytes at16d3f8=[16,12,8,6,4,3,2,1,4], and advances4db by1 or resets0 when current>=length-1. Native next_movement_step preserves this including out-of-range phase recovery. This uses base tier, whereas4296c applies stat/speed modifiers to distance selection; do not conflate them.

Player initializer9581e calls8eb6c and writes return into4d9 at95828.8eb6c reads table19 column0 row66+playerce8. Name table177cb8+19*4 identifiesXlsBalance, found at payload root (notdata/). Existing player-action trace identifiesce8 as classID. Parsed root XlsBalance has351 two-byte rows;66..69 all equal6. combat::player_base_movement_tier reads those fields and validates class/tier; all four baseclasses select[8,8].17 navigation tests pass /tmp/z3-movement-tier-tests.log. Live tick cadence and modifier-dependent phase behavior remain unresolved; fixed90px/sec runtime remains unchanged.
