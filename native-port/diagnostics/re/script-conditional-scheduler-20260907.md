# Conditional scheduler 0x4d4c0 (2026-09-07, rev 4)

Read-only. This workstream owns only this note and the adjacent .asm.
No Rust was changed.

Revision 3 adds the authoritative opcode-to-handler mapping and the 142-144
slot sources, and retracts an inverted op3/op4 claim. Revision 2 corrected three errors in the first draft, all found by parent
verification and re-confirmed against the binary here. The corrections are
listed first because the earlier text was actively misleading.

## Corrections to rev 1

**1. 0x4d55e does not load cmd.next.** The entry at 0x4d576 loads
`r3 = [r4,#0x38]` (the *existing* continuation) and branches to 0x4d55e when it
is non-zero, landing *past* the `ldr r3,[r1,#0x10]` at 0x4d55c. So r3 still
holds the existing +0x38, and 0x4d55e stores that value into +0x3c. Only the
zero case falls to 0x4d55c and loads cmd.next. Rev 1 claimed both paths wrote
cmd.next; they do not.

    0x4d576  ldr r3, [r4, #0x38]   ; existing continuation
    0x4d578  cmp r3, #0
    0x4d57a  bne #0x4d55e          ; skips the load below
    0x4d57c  b   #0x4d55c
    0x4d55c  ldr r3, [r1, #0x10]   ; zero case only: cmd.next
    0x4d55e  str r3, [r4, #0x3c]
    0x4d560  str r6, [r4, #0x38]

**2. The cmd argument is already condition.next.** The opcode-2 handler loads
`ldr r1,[r1,#0x10]` at 0x4d594 before calling 0x4d4c0 at 0x4d5c6. The scheduler
therefore receives the command *after* the condition. Consequently
`r6 = [cmd+0x0c]` is the condition command itself, not some earlier node. Rev 1
described r6 loosely as "prev" without stating what it points at, which matters
because r6 is what gets stored into +0x38.

**3. The non-zero +0x3c path scans from the old +0x3c.** At 0x4d4c6 the
scheduler loads `r1 = [r0,#0x3c]` *before* any branch. When non-zero it goes to
0x4d57e, which sets `r6 = [r3,#0x0c]` from the newly passed cmd and forces
`r5 = 0`, then joins at 0x4d4d4 where the pair is cleared. The loop then runs
with r1 still holding the *old* +0x3c. The scan resumes at the saved
continuation, not at the newly passed command.

## Polarity (unchanged, still the easiest thing to invert)

| Value | Meaning | Set by |
| --- | --- | --- |
| r2/r5 into 0x4d4c0 | unequal / condition-failed | 0x4d5c4 `movne r2,#1` |
| r2 into 0x4e1d4 | skip-mode (suppress handler) | 0x4d4f0 `movs r2,#1` |

Condition true yields 0, false yields 1. Only the 0x4d4ee call site converts a
failed condition into skip-mode. 0x4e1d4 executes when its flag is zero and
otherwise returns `[self+0x38] ? [self+0x38] : [cmd+0x10]` with no handler call.

## Layout

Command node (0x14 bytes, allocator 0x9d458): +0x00 opcode, +0x04 argc,
+0x08 operand array, +0x0c prev, +0x10 next.

Script object: +0x08 list head, +0x2c execution cursor, +0x30 pending label,
+0x38 continuation, +0x3c active-condition marker.

## Algorithm

`0x4d4c0(self, cmd, failed)` where cmd is already condition.next:

1. Load `r1 = [self+0x3c]`. If non-zero (nested / re-entrant), set
   `r6 = cmd.prev`, force `r5 = 0`, clear both fields, and scan from the **old**
   +0x3c. If zero, `r6 = cmd.prev` (the condition), clear both fields, scan from
   cmd.
2. Loop while the cursor is non-null:
   - opcode 5: `eoreq r5,r5,#1` toggles the failed flag, then falls into the
     same body. This is the else mechanism.
   - opcode 6: dispatch with flag 0 and return. Block terminator.
   - if `r5 != 0`: dispatch with flag 1 (skip); the dispatcher's return value
     becomes the next cursor; continue.
   - else classify `k = opcode - 7`; `k > 0x49` shares the yielding path.
3. The tbb at 0x4d4fe has 74 entries resolving to exactly two targets:
   - **inline class**, 0x4d54e, 32 opcodes: dispatch with flag 0, take the
     result as the new cursor, stay in the loop.
     7, 8, 23, 24, 25, 27, 31, 35, 36, 39, 40, 42, 46, 47, 56, 57, 59, 62, 64,
     65, 67, 68, 69, 71, 72, 73, 75, 76, 77, 78, 79, 80.
   - **yielding class**, 0x4d576, 42 opcodes plus out-of-range: write the
     continuation pair per correction 1, dispatch with flag 0, and return.
     9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 26, 28, 29, 30, 32,
     33, 34, 37, 38, 41, 43, 44, 45, 48, 49, 50, 51, 52, 53, 54, 55, 58, 60,
     61, 63, 66, 70, 74.
4. Running off the end returns 0.

## How handler returns choose +0x38

70 handlers in 0x4d000-0x51200 end with the same idiom:

    ldr r0, [rX, #0x38]
    cbnz r0, +
    ldr r0, [r1, #0x10]
    +  bx lr

That is: **return the continuation if one is set, otherwise cmd.next**. The
dispatcher's skip path at 0x4e1e0 uses the identical rule, and
`CMvScript::Process` at 0x50fa8 is the degenerate form (`ldr r0,[r1,#0x10]`).
So +0x38 acts as a global override on "where to go next": once the scheduler
sets it, every subsequent handler return inside the block redirects to it
instead of falling through. Opcodes 0, 5, 6 and a successful opcode-11 jump
clear the pair, which restores plain fallthrough.

## How the main update resumes conditions

Opcode 11 (0x4eb38) is a goto, not a fallthrough: it walks from `[self+8]`
for an opcode-9 whose first operand equals its own, clears both continuation
fields, and returns that label's next. No match returns null and the script
ends. Opcode 9 is a label definition.

The deferred form is the resume driver at 0x4d848:

    0x4d84c  ldr r1, [r0, #0x30]   ; pending label id; 0 -> nothing to do
    0x4d850  ldr r3, [r0, #0x38]   ; continuation
    0x4d852  ldr r2, [r0, #0x2c]   ; current cursor
    0x4d854  cbnz r3, 0x4d85a      ; no continuation -> cursor.next
    0x4d85a  ldr r2, [r3]          ; else require [+0x38].op == 9
    0x4d85c  cmp r2, #9
    0x4d860  ldr r2, [r3, #8]      ; and its label operand == pending id
    0x4d86a  str r3, [r0, #0x2c]   ; adopt as cursor
    0x4d86c  str r4, [r0, #0x38]   ; clear pair
    0x4d86e  str r4, [r0, #0x3c]

So a pending label at +0x30 is honored only when the stored continuation is
itself the matching label command; otherwise the cursor advances normally.
This is the path that lets a block resume across frames rather than unwinding.

## Actionable interpreter semantics

- condition handlers return `failed = (actual != expected)` and pass
  `condition.next` to the scheduler;
- the scheduler stores `r6 = condition` into +0x38 when it yields, and stores
  into +0x3c either the existing +0x38 (if set) or `cmd.next` (if not);
- every handler return resolves as `continuation or cmd.next`;
- opcode 5 toggles failed, opcode 6 ends the block, opcodes 0/5/6 and a taken
  opcode 11 clear the pair;
- re-entry with +0x3c set resumes the scan at the saved +0x3c with failed
  forced to 0.

## Validation

Simulating the corrected model over the real map/001_001 stream reproduces the
quest-2 gate: flag 0 skips both blocks and reaches op0 with no reveal; flags 1
and 2 each take their block, execute `op11 (3,1)`, and run op27/op31/op36 after
label 1. Both true-cases converge on the same label. The rev-1 model produced
the same three outcomes for this script, because map/001_001 never sets +0x38
before a yield, so corrections 1 and 3 are not observable here. That is exactly
why they were missed, and why this script is not sufficient validation for the
continuation logic.

## Unresolved

- No shipped script in my trace exercises correction 1's non-zero branch or
  correction 3's re-entry path, so both are read from the instruction stream
  rather than confirmed by observed behavior.
- Whether an inline-class opcode can set +0x38 mid-loop, which would change the
  0x4d576 outcome for a later command in the same block, is not established.
- The +0x30 pending-label producer is not traced here; only its consumer at
  0x4d848 is.
- Wait/pause timing semantics are outside this trace; opcodes are classified
  only by scheduling class.


## Opcode-to-handler mapping (rev 3, authoritative)

Handlers must be identified from the constructor's literal pool, not by sorting
addresses. The constructor at 0x4d9ec fills the 8-byte-stride table at
0x21baf8 (base literal 0x4df38 = 0x1ce026, resolved at 0x4dace).

| Opcode | Table offset | str site | Literal | Raw | Handler |
| ---: | ---: | --- | --- | --- | --- |
| 0 | +0x00 | 0x4dad2 | 0x4df3c | 0x0000127d | 0x4ed51 |
| 1 | +0x08 | 0x4dade | 0x4df40 | 0x00000cdd | 0x4e7bd |
| 2 | +0x10 | 0x4daea | 0x4df44 | 0xfffffa9d | 0x4d589 |
| 3 | +0x18 | 0x4daf6 | 0x4df48 | 0x000010d1 | 0x4ebc9 |
| 4 | +0x20 | 0x4db02 | 0x4df4c | 0x00001075 | 0x4eb79 |
| 5 | +0x28 | 0x4db0e | 0x4df50 | 0x0000101d | 0x4eb2d |
| 6 | +0x30 | 0x4db1a | 0x4df54 | 0x00001051 | 0x4eb6d |

This reproduces script-dispatch-table-20260907.tsv exactly. Opcode 3 is the
**higher** handler address and opcode 4 the lower; they are not in address
order.

### Comparison semantics (corrected)

- opcode 3 -> 0x4ebc8: `cmp r2,r3; ite gt; movgt r2,#0; movle r2,#1` at
  0x4ec02. failed = (actual <= expected), so the condition is **true iff
  actual > expected**. Signed greater-than.
- opcode 4 -> 0x4eb78: `cmp r2,r3; ite lt; movlt r2,#0; movge r2,#1` at
  0x4ebb2. failed = (actual >= expected), so the condition is **true iff
  actual < expected**. Signed less-than.

Both load the index from `[args+4]` and the comparand from `[args+0x10]`, and
both read the flag with `ldrsb.w r2,[sb,r3]` (signed byte) after the same
modulo-145 reduction. Magic 0xe1fc780f and table base 0x21bd8c are identical
across opcodes 2, 3 and 4 (literals 0x4d5cc/0x4d5d0, 0x4ebc0/0x4ebc4,
0x4ec10/0x4ec14).

An earlier revision of this note asserted the opposite mapping. That was wrong:
it inferred the pairing from ascending handler address rather than reading the
table entries. The TSV was correct.

## Prepare named slots 142/143/144

All three are written by Prepare 0x4d8d0 into the r6 block based at 0x21bd8c,
so they are flag indices 0x8e, 0x8f and 0x90 = 142, 143, 144.

**Index 142** (0x4d940, `strb.w r3,[r6,#0x8e]`), GOT slot 0x175134:

    r3 = [[0x175134]] ; r3 = [r3] ; r3 = ldrb [r3, #4]

Slot 0x175134 is the same root the index resolver 0x4d5d4 dereferences at
0x4d5e8 to reach the `+0x214` category table, so it is the world/game root.
Index 142 is the unsigned byte at root+4.

**Index 143** (0x4d952, `strb.w r3,[r6,#0x8f]`), GOT slot 0x175210:

    r3 = [[0x175210]] ; r3 = [r3] ; r3 = [r3, #8] ; r3 = ldr [r3, #0xce8]

Note the source is a full word but the store is `strb`, so only the low byte
survives. The same `[+8]` sub-object and `+0xce8` field appear in actor-handle
resolution at 0x8a7fa, where `handle - 0x3e8` is compared against it, and
0x4fe4e reads bytes 4/5/6 of that same `[+8]` object for the player handle.

**Index 144** (0x4d96e, `strb.w r3,[r6,#0x90]`), GOT slot 0x175110:

    r3 = [[0x175110]] ; r1 = [r3]            (loaded at 0x4d90a..0x4d914)
    n  = [r1 + 0x30c]
    elem = r1 + n*140                        (0x4d956..0x4d966: n*20 then *8-1)
    r3 = ldrb [elem, #0x68]

The identical expression appears at 0x501b6..0x501c8 in the opcode-27 sibling,
where the byte is compared against 1 with `bgt` and against 0 with `cbz`,
so it is a small enum rather than a boolean.

Related but distinct: r5[3] at 0x4d934 reads the **same** record byte and
normalizes it to 0/1 (`subs r3,r3,r4; movne r3,#1`). Index 144 keeps the raw
value; the r5 copy is the boolean form. Do not treat them as interchangeable.

The r5 block based at 0x21bd88 is separate from the r6 flag table at 0x21bd8c
and is not addressable by condition opcodes.


## Symbolic identity of the Prepare roots (rev 4)

The three GOT slots are `LOCAL` in the indirect symbol table and the __data
targets (0x19b5c0, 0x19b768, 0x19b5c4) carry no exact `nm` symbol, so identity
is established two ways: from each singleton constructor that writes the slot,
and from named member functions that call methods on the object it holds.

### Constructor evidence (definitive)

Each `CGsSingleton<T>::C2` stores `this` into its own ms_pSingleton slot:

| Slot | Constructor | Symbol |
| --- | --- | --- |
| 0x175134 | 0x6e7f0 | `CGsSingleton<CMvMap>::CGsSingleton()` |
| 0x175210 | 0x8e0e4 | `CGsSingleton<CMvObjectMgr>::CGsSingleton()` |
| 0x175110 | 0x3b4e8 | `CGsSingleton<CMvSystemMenu>::CGsSingleton()` |

Resolved from each constructor's second PC-relative literal (0x6e7fa/0x6e7fc,
0x8e0ee/0x8e0f0, 0x3b4f2/0x3b4f8). Note 0x3b4e8 stores `this - 0x2ec`
(`sub.w r0,r0,#0x2ec` at 0x3b4f4), so slot 0x175110 holds a **base
subobject** pointer, not the CMvSystemMenu base. Any host reimplementation must
respect that adjustment.

### Call-site evidence for 0x175134 = CMvMap

Three named functions load slot 0x175134 and immediately call a CMvMap method
through another slot:

| Caller | Object slot | Method slot | Method symbol |
| --- | --- | --- | --- |
| `CMvCharacter::IsSafeZone()` 0x3e4dc | 0x175134 @0x3e4ec | 0x1751f0 @0x3e4ee | `CMvMap::GetAttrib(int,int,int)` |
| `CMvObject::GetMapAttrib(int,int,EnumDir,int)` 0x47034 | 0x175134 @0x47058 | 0x175270 @0x47064 | `CMvMap::GetToDirAttrib(EnumDir,int,int,int)` |
| `CMvCharacter::IsSafeZone(EnumDir)` 0x97378 | 0x175134 @0x97384 | 0x175270 @0x9739a | `CMvMap::GetToDirAttrib(...)` |

The first also calls `IS_SAFEZONE_ATTR(unsigned char)` via slot 0x175250. A
CMvMap method invoked on the object from slot 0x175134 fixes the type.

This is consistent with the resolver 0x4d5d4, which dereferences the same slot
to reach the `+0x214` category table.

### Flag sources, restated with types

**Index 142**, written at 0x4d940:

    r3 = [[0x175134]]      ; CMvMap*
    r3 = [r3]
    r3 = ldrb [r3, #4]     ; unsigned byte
    strb r3, [r6, #0x8e]

Source is the unsigned byte at `CMvMap + 4`. I did **not** find a named getter
for offset +4, so the member's role is not established from symbols. A host can
populate index 142 only by knowing what CMvMap stores at +4; that mapping is
still open.

**Index 143**, written at 0x4d952:

    r3 = [[0x175210]]      ; CMvObjectMgr*
    r3 = [r3]
    r3 = [r3, #8]          ; object pointer held at CMvObjectMgr+8
    r3 = ldr [r3, #0xce8]  ; 32-bit load
    strb r3, [r6, #0x8f]   ; only the low byte is stored

The same `[CMvObjectMgr+8]` object appears in 0x4fe4e, where bytes 4/5/6 are
packed into the **player** handle, and in 0x8a7fa, where `handle - 0x3e8` is
compared against that object's `+0xce8`. So `+8` is the manager's reference to
the player object and `+0xce8` is a 32-bit field on it. The `strb` truncation
is silent and lossy; a native host must reproduce the truncation, not store the
word.

**Index 144**, written at 0x4d96e:

    r3 = [[0x175110]]      ; CMvSystemMenu base subobject (this - 0x2ec)
    r1 = [r3]
    n  = [r1 + 0x30c]
    elem = r1 + n*140      ; 0x4d956..0x4d966
    r3 = ldrb [elem, #0x68]
    strb r3, [r6, #0x90]

The identical expression appears at 0x501b6..0x501c8, where the byte is tested
`cmp #1 / bgt` and `cbz`, so it is a small enum with at least three values.
Prepare also derives r5[3] at 0x4d934 from the **same** byte, normalized to 0/1
via `subs r3,r3,r4; movne r3,#1`. Index 144 keeps the raw enum; r5[3] is the
boolean. They are not interchangeable and live in different blocks
(0x21bd88 vs 0x21bd8c).

### What a native host can populate today

- 143 is actionable: mirror the low byte of the player object's `+0xce8` word.
- 144 is actionable once the `n*140` record array is modeled; the index is
  `[root+0x30c]` and the field is byte `+0x68`, with the raw enum preserved.
- 142 needs the meaning of `CMvMap+4` before it can be populated correctly.

### Not established

- No named getter resolves `CMvMap+4`, `+0xce8`, or `+0x68`; the symbol table is
  stripped to 1520 entries and these members have no accessor symbols.
- Enclosing-function attribution by address range is unreliable here (large
  gaps between retained symbols), so it was not used for any claim above.
- The semantic names of these three flags remain unknown. They are identified
  by owning class and member offset only, which is what the dispatch evidence
  supports.
