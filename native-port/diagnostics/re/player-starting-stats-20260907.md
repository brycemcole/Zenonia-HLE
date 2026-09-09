# Original player starting stats: bounded ARMv7 investigation

Date: 2026-09-07. Read-only investigation; this report is the only file written. No build, game execution, phone, or audio. Existing dirty/untracked work was left in place.

## Continuation: numeric formulas, starter equipment, and fresh-slot caller

This section supersedes the initial pass where it resolves an unknown. Investigation remained static/read-only except this report. No saves, code, assets, or other reports were written; no phone/audio or game execution.

### Recovered numeric result and scope

For the recovered fresh class base attributes, ordinary HP mode, no HP override, and no persistent title/other modifiers, the original formula evaluates to:

| Class | attribute[2] | HP factor | maxHP | attribute[3] | SP factor | maxSP |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Sword Knight | 10 | 60 | **600** | 8 | 14 | **112** |
| Shadow Hunter | 6 | 56 | **336** | 8 | 16 | **128** |
| Mechanic Launcher | 6 | 52 | **312** | 13 | 18 | **234** |
| Nature Shaman | 10 | 48 | **480** | 15 | 20 | **300** |

The original starter weapons contribute **zero HP/SP and zero primary-attribute modifiers**, so these totals include their verified stat effect. These are exact evaluated ordinary-mode fresh-profile totals, not guessed constants. A universal claim for every fresh slot on an existing profile remains unwarranted: the selected-title/global modifier path and special HP-mode preconditions are not fully closed. No original runtime observation was performed.

### Exact conversion algorithm

1. `0x92dc0` calls wrappers for primary attribute indices 0,1,2,3 in order: `0x92d88`, `0x92d50`, `0x92d18`, `0x92ce0`.
2. Each wrapper calls `IncStatBase(attribute, argument)` through indirect slot **0x1757cc**. With argument zero it then reads the full current attribute through `0x3f6f0(attribute,0,true)`, and passes that value to `0x92bd0`. The symbol is verified by `otool -Iv`; `0x97528` proves addition into base array +0x424. This is addition, not an overwrite.
3. `0x92bd0` iterates ten derived-stat ordinals. Its map is the ten little-endian words at **0x16deac**: `[4,5,7,8,24,6,20,21,17,23]`.
4. `0x8e824` reads **XlsPCStatUp** (table2), row `class*10+ordinal`, column `attribute_index`. `0x92c08` multiplies that coefficient by the full attribute value. The positive divide-by-ten ceiling at `0x92c0c–0x92c4e` applies only to ordinal1/stat5, **not HP/SP**.
5. `0x92c52–0x92c9e` can add skill-derived contributions. `0x92ca0–0x92cb0` adds the result to the mapped base stat via `IncStatBase`.

The HP rows (6,16,26,36) of XlsPCStatUp are `[0,0,60,0]`, `[0,0,56,0]`, `[0,0,52,0]`, `[0,0,48,0]`. The SP rows (7,17,27,37) are `[0,0,0,14]`, `[0,0,0,16]`, `[0,0,0,18]`, `[0,0,0,20]`. Thus before secondary modifiers:

```text
baseHP = HP_factor[class] * aggregate_attribute[2] + matching_skill_HP_contributions
baseSP = SP_factor[class] * aggregate_attribute[3] + matching_skill_SP_contributions
```

Aggregate attributes already include first-pass equipment/title/skill primary modifiers. The final aggregate at `0x3f6f0` is:

```text
flat = base[stat] + bank0[stat] + extra + bank2[stat]
percent = bank1[stat] + bank3[stat]
aggregate = flat + percent_adjust(flat, percent, true)
```

Here banks0..3 start at +0x1c4/+0x25c/+0x2f4/+0x38c; base is +0x424. When include=false the bank2/bank3 terms are omitted. For HP/SP there is no stat6 special case. `percent_adjust` at **0xa9d8c** returns zero if percent==0 or flat==0; otherwise it computes the signed low-32-bit product, divides by100 with truncation toward zero, and if that quotient is zero and the bool is true returns +1/-1 according to product sign. In particular **percent=1 is not discarded**: `rsbs r3,r1,#1` produces zero for r1==1. Preserve ARM integer overflow/rounding or reject out-of-range inputs in a bounded evaluator.

HP then passes through `0x3f78c`: nonzero +0x4fc override followed by optional mode-dependent percentage transformation. SP uses aggregate stat21 directly. Do not silently interpret an unresolved mode/title input as zero.

### Equipment and class effects

`0x97198` runs primary equipment pass `0x8ff18(true)`, primary skill pass `0x96fe4(true)`, attribute conversion `0x92dc0(0)`, secondary equipment pass `0x8ff18(false)`, secondary skill pass `0x96fe4(false)`.

- `0x8ff18` loops ten equipment positions. `0x8ee8c` resolves player equipment through inventory indices at manager+0x2a10; absent index -1 produces/reset an empty local record. Equipped records have 28-byte stride, not32. Their four modifier entries are `(signed stat_id byte, signed bank byte, signed value halfword)` at +0xc/+0xd/+0xe with stride4.
- `0x8e66c` partitions modifiers: true admits primary IDs0..3 and all-primary ID36; false admits other IDs. ID36 fans out to all four primary stats. Indirect slot **0x175274** is `CMvCharacter::IncStat(EnumStat,int,EnumStatValueSlot)`; `0x4719c` writes bank `+0x1c4 + 0x98*bank + 4*stat_id`.
- `0x8ff6c–0x8ffd4` also reads a selected global entry via `0x67298`, `0x65ce4`, `0x65d0c`, `0x65cbc` and applies up to five modifiers. This path is not proven empty for a fresh slot on an existing profile. It is a remaining title/global-selection dependency, not justification for a default.
- Fresh inventory setup `0x8f818` with r1=0 selects `0x68ee4`. It calls inventory reset `0x65ae0` (sets ten equipment indices to -1), obtains a class starter item via `0x64be4(class,0)`, constructs it with `0x5eadc(item,1,true)`, inserts it, and equips it via `0x66eb8(...,true,inventory_index)`.
- `0x64be4` checks XlsItem row0 columns7/8/9, all zero, then obtains class stride from XlsDropItem row0 column0 through `0x64a58 -> 0x64a30`: **46**. Item ID = class*46.

| Class | Item ID | Original name | XlsItem col13/14/15 -> modifier |
| --- | ---: | --- | --- |
| Sword Knight | 0 | Wooden Sword | stat4, value9, bank0 |
| Shadow Hunter | 46 | Practice Claw | stat4, value8, bank0 |
| Mechanic Launcher | 92 | Practice Buster | stat4, value7, bank0 |
| Nature Shaman | 138 | Practice Rod | stat4, value10, bank0 |

`0x5eadc -> 0x5dc68/0x5dc1c/0x5dbd8` reads columns13/14/15 and `0x5db18` installs the modifier. `0x5e148` initializes modifier bytes to -1 and quantity to0; starter construction sets quantity1. No random modifier call occurs in this construction path. Other granted IDs 0x318..0x31b,0x314,0x304,0x364,0x3a3 in `0x68ee4` are inserted, not passed to the equip call there; inventory presence alone is not a stat contribution.

**Correction to the initial pass:** records at player+0x9a0, stride0x20, are **skills**. `0x9f904` reads XlsSkill column25; `0x9fed8` reads its column1. Constructor `0x95132–0x95166 -> 0xa0954 -> 0xa08a0 -> 0x9ff38` initializes every skill with ID=-1 and level=0, so initial skill contribution loops skip them. The global/startup path must still be checked for subsequent skill grants before claiming first-visible-frame invariance.

All five inspected player class/base vtables have virtual+0x204=**0x8e508** and +0x208=**0x8e514**, both `movs r0,#0; bx lr`. Thus the +0x448/+0x458 writes in `0x97212–0x97254` add no intrinsic class bonus here. The class difference in base HP/SP is data-driven through PCNew/PCStatUp. Class3 also sets +0x17c=0x12 in `0x8e560`, others -1; this is not an HP/SP coefficient.

### Fresh caller verification

The **fresh-slot versus loaded-slot branch is now verified**:

- Class selection code `0x732d2–0x7332a` derives the grid selection and writes signed class ID to global+0x310. It requests app state2 via `0x3ad7c`; the confirmation callback `0x723fc` also requests state2.
- `0x52de0` is the play-entry function (literal **PLAY_START** at0x1587cc, referenced at0x52e2e; function pointer0x52de1 at0x17794c).
- At `0x530b8–0x530ce`, slot record = global + selected_slot*140; halfword at record+0x68 is read. `rsbs value,#1` plus unsigned condition makes the fresh flag **1 exactly when that halfword is zero**. A nonzero halfword takes the load branch.
- Fresh branch **0x53168** reads selected class from global+0x310 and calls **0x8cca0** with class in r3 and r1/r2=0. `0x8cd0c` dispatches classes0..3 to constructors; allocations are zero-filled. `0x8ce20` installs class at player+0xce8; `0x8ce3c` stores the real player at manager+8.
- **0x531e6–0x531f2** passes `r1=1`, `r2=1`, `r3=selected_class` into **0x91b84**. It calls `0x8f818` with r1=0 to create starter inventory, then virtual+0x20 (asset/load routine), `0x8e560(class)`, and virtual+0x70 with **r1=0,r2=1**. That virtual is **0x95f7c**, proving the fresh initialization branch and its level1/fill sequence.
- Load branch **0x5312c–0x53162** reaches the same wrapper with r1=0. It skips starter inventory and passes r2=0 to virtual+0x70, which follows **0x96004**, not the level1 reset.

Bound: the class-selection -> requested app state2 and play-entry fresh branch are independently proven; the state-constructor binding is now also resolved: `0x3acf8` calls indirect slot0x175178 = CMvGameState::CMvGameState at0x3b574; constructor0x3b594 loads local pointer0x1751b4, whose value plus8 is0x17794c; its first virtual entry is0x52de1. `0x3ad08–0x3ad12` invokes that first entry. No UI interaction or save load was used to bridge it by assumption. Also `0x514ac` is a separate reset/progression path: it should not be cited as the only New Game caller.

### Bounded implementation proposal (no code changed)

The exact recovered subset supports a pure API such as:

```rust
fn derive_class_resource_base(
    class: PlayerClass,
    attributes: [i32; 4],
    stat_up: &XlsPCStatUp,
) -> Result<ResourceCaps, StatError>;

fn derive_fresh_ordinary_stats(
    class: PlayerClass,
    tables: &StartingStatTables,
    context: VerifiedFreshOrdinaryContext,
) -> Result<StartingPlayerStats, StatError>;
```

`derive_class_resource_base` uses real table coefficients, returns HP/SP before secondary modifiers, and does not claim general combat parity. The second API should only accept an explicit verified context with no selected-title/global bonuses, no active skills, ordinary HP mode, and zero HP override; it constructs the verified starter modifier, performs primary conversion then secondary aggregation, returns level1 and full resources. Missing tables/context must return errors, never defaults. Keep current resources separate from caps and never invoke fresh initialization on Continue. A general equipment/skill/title evaluator is **not** fully recovered and should not be advertised by this API.

### Remaining unknowns and validation limits

1. State2 constructor/vtable binding is closed. Resolve selected-title/global modifier reset semantics; then distinguish clean-profile New Game from a new slot on a progressed profile.
2. Verify +0x1130 HP mode and +0x4fc override remain zero through the complete fresh path, not merely after zero-filled player allocation. No hardcoded zero should replace unresolved global state.
3. Resolve any later skill grants/title changes before first visible gameplay. General skill formulas and every equipment eligibility side effect are outside the recovered subset.
4. Runtime values have not been observed. The numeric table calculation is independently reproduced below from decompressed assets and the recovered stat-ID map, but is not an original-engine execution test.

### Additional asset hashes

- XlsPCStatUp: `fde881efc52c1f645841a34dec8852ecfbaefec1acd05556efbb77daabfab643`
- XlsItem: `98b91b392424e7752b723003b70b34f726e313b34f5c70a2168d2baa0ff99beb`
- XlsDropItem: `13b5142f2365a3e434fbc221d1a064b0b41bd1e466c665deabd8de5d47cbf487`

## Result of initial pass (superseded by continuation below)

The original initialization branch at **0x95f7c**, entered when `(u8)r2 != 0`, explicitly sets the player level byte to **1**, loads four class-dependent base stats from **XlsPCNew columns 4–7**, runs the player stat recalculation, then executes **SetHP(maxHP)** and **FullSP(true)**. This is exact static code evidence for the initialization sequence, not a recovered constant HP/SP pair. The caller that selects this branch for a fresh menu New Game was not traced to completion; do not apply it to Continue/load indiscriminately.

**Numeric starting max HP and max SP remain unresolved.** Do not substitute 100/100, interpret column 3 as HP, or pass the four base attributes directly as HP/SP caps. The evidence below establishes the next work needed to connect live NativeEngine stats without guessed defaults.

## Inputs and reproduction

Checkout: `/Users/brycecole/Files/Zenonia3-Preservation/source/zenonia3-modern`.

- `native-port/diagnostics/re/z3-armv7.thin`: SHA-256 `a8255f4f26d80f32f208906e41f517fb4e9591be9e4ff8b9e76930f81055da82`.
- `build/evidence/guest-package/Payload/zenonia3.app/data/XlsPCNew.zt1`: SHA-256 `e13488b985090d8bb57e413e09ab7741816ff03a1f8bb83e40f940db8680f2cb`.
- Current `native-port/src/combat.rs`, `tables.rs`, `engine.rs`; existing `.nm`, `.asm`, combat foundation and player-action reports used as search leads. Claims below were checked against fresh Thumb decoding and indirect-symbol entries.

Use `python3 native-port/diagnostics/re/disasm-thumb-range.py START END` with hexadecimal addresses. The helper uses Mach-O section mappings and Capstone. **VA is not file offset**: for the inspected text/data sections file offset = VA - 0x1000. Do not use raw VA indexing. Existing broad disassembly assigns nearest exported symbols to unnamed functions; e.g. the `CMvBossRogalC2Ei+...` annotation does not establish ownership of 0x95f7c. Literal pools must not be decoded as instructions. Non-lazy symbol pointers can be zero on disk; resolve with `otool -Iv`, not by interpreting zero as a null runtime callee.

## Exact sequence and table mapping

At 0x95f86–0x95f8e the low byte of r2 gates initialization. In the nonzero branch:

| Address | Evidence | Meaning |
| --- | --- | --- |
| 0x95f94, 0x95fa0 | `movs r6,#1`; `strb.w r6,[r4,#0x4cf]` | Level storage initialized to 1. Independent level-based growth code at 0x91104–0x91114 uses this byte minus one, clamped for zero. |
| 0x95fa6–0x95fb2 | Calls 0x8f048 with -1; XORs result with 0xb90ec result; writes +0xcd0 | Additional encoded state; exact semantic/value not assigned here. |
| 0x95fca | Indirect pointer at 0x1752c0 | `CMvCharacter::ClearStat(bool)` with true, verified by `otool -Iv`. |
| 0x95fce | `bl 0x8e988` | Loads base slots 0–3. |
| 0x95fd2–0x95fe0 | Virtual +0xc8, arguments (1,0,1) | Recalculate via 0x97198 for the inspected player vtables. |
| 0x95fe4 | `bl 0x3f78c` | Obtain HP cap, including override/mode handling. |
| 0x95ff2 | Indirect pointer 0x175254 | `CMvCharacter::SetHP(int)` with the returned cap. |
| 0x96000 | Indirect pointer 0x1752d0 | `CMvCharacter::FullSP(bool)` with true. |

`otool -Iv` entries: 0x175254 = `__ZN12CMvCharacter5SetHPEi`; 0x1752c0 = `__ZN12CMvCharacter9ClearStatEb`; 0x1752d0 = `__ZN12CMvCharacter6FullSPEb`.

Player vtable address point 0x178f10 has +0x70 = 0x95f7d and +0xc8 = 0x97199 (Thumb bit set). Four further address points separated by 0x28c have the same two targets. Constructor code at 0x95046–0x9504e installs a PC-relative vtable address plus 8. These are structural corroboration, not a completed New Game caller trace.

0x8e960 obtains table index 1 through 0x69d6c; 0x8e976 computes `column = attribute_index + 4`; 0x8e978 uses row `[player+0xce8]`; 0x8e97c calls numeric accessor 0xba514. At 0x8e988–0x8e9c8 indices 0–3 are read and XOR-encoded into `player+0x424+4*index`. The same loop is also called by 0x91128, a reconstruction/growth path; its existence alone does not identify every call as fresh creation.

The table envelope contains zlib data at file offset 8. Decompression yields 143 bytes: GXL header/schema followed by four 30-byte records. `tables.rs:1283` onward agrees on columns and byte offsets. Columns 4–7 are record offsets 21–24:

| Class row / label | col4 / slot0 | col5 / slot1 | col6 / slot2 | col7 / slot3 | col8–11 |
| --- | ---: | ---: | ---: | ---: | --- |
| 0 Sword Knight | 12 | 6 | 10 | 8 | 1,2,1,2 |
| 1 Shadow Hunter | 10 | 12 | 6 | 8 | 1,1,2,2 |
| 2 Mechanic Launcher | 5 | 12 | 6 | 13 | 2,1,2,1 |
| 3 Nature Shaman | 6 | 5 | 10 | 15 | 2,2,1,1 |

The four base-slot names (STR/DEX/etc.) are intentionally not assigned without additional enum evidence. 0x8e8f8 reads columns 8+index; 0x8e920 uses those as level-growth divisors: for divisor d>1, `level/d - (level-delta)/d`; for d<=1, return delta. Initial reconstruction delta is max(level-1,0), hence zero at level 1. Integer divide semantics should be verified before extending this to malformed/negative input.

Columns 1/2 feed combo helpers 0x8e87c/0x8e858. Column 3 (160,140,120,100) is returned by 0x90c0c, but its meaning is not established here. Column 12 is likewise not identified. Neither is evidence for a starting HP/SP cap.

## HP/SP derivation and live-state boundary

- `CMvCharacter::SetHP` 0x3e650 calls cap helper 0x3f78c, clamps the request to it, then XOR-encodes nonnegative values into +0x4f8. Negative requests encode logical zero. The XOR key/helper is 0xb90ec.
- `CMvCharacter::SetSP` 0x3e5cc queries aggregate stat **0x15**, extra 0, include flag 1, and stores encoded current SP at +0x500. `FullSP` 0x47424 queries the same cap and invokes virtual +0x180 with the cap and bool argument. The player override at 0x97974 must be retained/understood when implementing side effects.
- HP helper 0x3f78c queries aggregate stat **0x14**, extra 0, include flag 1. A nonzero +0x4fc replaces that result. It also checks a global mode byte at +0x1130 and can transform the cap via 0xa9d8c, using global signed halfword values at +0x9a6/+0x9a8 according to object type. Thus treating +0x4fc as an ordinary always-valid max-HP field would be wrong.
- Aggregate helper 0x3f6f0 combines XOR-decoded arrays at +0x424, +0x1c4, +0x25c, and optionally +0x2f4/+0x38c, indexed by `stat_id*4`, then applies 0xa9d8c when its modifier accumulator is nonzero. It is not a direct XlsPCNew read.
- Player recalculation 0x97198 clears selected stat banks, computes additional base values through virtual +0x204/+0x208, invokes 0x8ff18 and 0x96fe4 on both sides of 0x92dc0, then performs other virtual/global work and clamps. 0x96fe4 traverses 22 skill records at +0x9a0 with stride 0x20. 0x90e70 (virtual +0x140) traverses 13 records through virtual +0x13c. Contributions must be established rather than assumed zero.

Current `CharacterCombatState::from_object` clamps caller-supplied caps to nonnegative and fills both resources, which matches the recovered fill intention **only after authentic caps are supplied**. It has no level or class initialization. `PlayerCombatState` wraps character/combo state; it does not recover class stats. The inspected `NativeEngine` stores movement, animation, entities and script state, without an owned PlayerCombatState or level/HP/SP fields. No integration was changed in this investigation.

## Initial remaining unknowns / next bounded targets (see continuation)

1. Trace menu New Game versus Continue to virtual +0x70 and prove r2, class row, initial equipment/passive/global state and ordering. This report proves the nonzero branch, not its complete user-flow reachability.
2. Finish 0x92dc0 -> 0x92d88/0x92d50/0x92d18/0x92ce0 -> 0x92bd0, including stat conversion tables and integer rounding. These are concrete next targets for deriving HP/SP from the four base slots.
3. Resolve all startup contributions and 0x3f78c mode/override preconditions. Then calculate exact per-class numeric caps and confirm against original execution or an independently checked evaluator.
4. Verify the semantic level label through HUD/save consumers (the +0x4cf byte and initial 1 are exact; its level role is additionally supported by level-minus-one growth logic). Recover persistence and player SP-setter side effects before connecting save/load or live mutation.

No tests/builds were run: no implementation changed. Verification consisted of fresh binary disassembly, table decompression, Mach-O pointer/indirect-symbol inspection, and source inspection. Existing git-status entries remained unchanged at the final pre-write check; because native-port is already wholly untracked, top-level git status cannot prove individual concurrent file stability.

## Fresh binary excerpts

The following excerpts were decoded directly from the hashed binary during this investigation. Addresses are virtual addresses; instruction bytes are included. Literal pools outside the selected function bodies are omitted.

### 0x95f7c–0x96004

```text
00095f7c  f0b5       push {r4, r5, r6, r7, lr}
00095f7e  03af       add r7, sp, #0xc
00095f80  4df8048d   str r8, [sp, #-0x4]!
00095f84  82b0       sub sp, #8
00095f86  d5b2       uxtb r5, r2
00095f88  0446       mov r4, r0
00095f8a  8846       mov r8, r1
00095f8c  002d       cmp r5, #0
00095f8e  39d0       beq #0x96004
00095f90  0368       ldr r3, [r0]
00095f92  0121       movs r1, #1
00095f94  0126       movs r6, #1
00095f96  0a46       mov r2, r1
00095f98  db6e       ldr r3, [r3, #0x6c]
00095f9a  9847       blx r3
00095f9c  4ff0ff31   mov.w r1, #-1
00095fa0  84f8cf64   strb.w r6, [r4, #0x4cf]
00095fa4  2046       mov r0, r4
00095fa6  f9f74ff8   bl #0x8f048
00095faa  0546       mov r5, r0
00095fac  23f09ef8   bl #0xb90ec
00095fb0  6840       eors r0, r5
00095fb2  c4f8d00c   str.w r0, [r4, #0xcd0]
00095fb6  2046       mov r0, r4
00095fb8  f8f7d8fd   bl #0x8eb6c
00095fbc  464b       ldr r3, [pc, #0x118]
00095fbe  3146       mov r1, r6
00095fc0  7b44       add r3, pc
00095fc2  1b68       ldr r3, [r3]
00095fc4  84f8d904   strb.w r0, [r4, #0x4d9]
00095fc8  2046       mov r0, r4
00095fca  9847       blx r3
00095fcc  2046       mov r0, r4
00095fce  f8f7dbfc   bl #0x8e988
00095fd2  2368       ldr r3, [r4]
00095fd4  3146       mov r1, r6
00095fd6  0022       movs r2, #0
00095fd8  2046       mov r0, r4
00095fda  d3f8c8c0   ldr.w ip, [r3, #0xc8]
00095fde  3346       mov r3, r6
00095fe0  e047       blx ip
00095fe2  2046       mov r0, r4
00095fe4  a9f7d2fb   bl #0x3f78c
00095fe8  3c4b       ldr r3, [pc, #0xf0]
00095fea  7b44       add r3, pc
00095fec  1b68       ldr r3, [r3]
00095fee  0146       mov r1, r0
00095ff0  2046       mov r0, r4
00095ff2  9847       blx r3
00095ff4  dff8e830   ldr.w r3, [pc, #0xe8]
00095ff8  2046       mov r0, r4
00095ffa  3146       mov r1, r6
00095ffc  7b44       add r3, pc
00095ffe  1b68       ldr r3, [r3]
00096000  9847       blx r3
00096002  11e0       b #0x96028
```

### 0x8e960–0x8e982

```text
0008e960  b0b5       push {r4, r5, r7, lr}
0008e962  02af       add r7, sp, #8
0008e964  0546       mov r5, r0
0008e966  0748       ldr r0, [pc, #0x1c]
0008e968  0c46       mov r4, r1
0008e96a  0121       movs r1, #1
0008e96c  7844       add r0, pc
0008e96e  0068       ldr r0, [r0]
0008e970  0068       ldr r0, [r0]
0008e972  dbf7fbf9   bl #0x69d6c
0008e976  211d       adds r1, r4, #4
0008e978  d5f8e82c   ldr.w r2, [r5, #0xce8]
0008e97c  2bf0cafd   bl #0xba514
0008e980  b0bd       pop {r4, r5, r7, pc}
```

### 0x8e988–0x8e9ca

```text
0008e988  f0b5       push {r4, r5, r6, r7, lr}
0008e98a  03af       add r7, sp, #0xc
0008e98c  0021       movs r1, #0
0008e98e  4ff0ff32   mov.w r2, #-1
0008e992  0646       mov r6, r0
0008e994  fff7e4ff   bl #0x8e960
0008e998  0125       movs r5, #1
0008e99a  0446       mov r4, r0
0008e99c  2af0a6fb   bl #0xb90ec
0008e9a0  6040       eors r0, r4
0008e9a2  c6f82404   str.w r0, [r6, #0x424]
0008e9a6  2946       mov r1, r5
0008e9a8  4ff0ff32   mov.w r2, #-1
0008e9ac  3046       mov r0, r6
0008e9ae  fff7d7ff   bl #0x8e960
0008e9b2  0446       mov r4, r0
0008e9b4  2af09afb   bl #0xb90ec
0008e9b8  ab00       lsls r3, r5, #2
0008e9ba  0135       adds r5, #1
0008e9bc  3344       add r3, r6
0008e9be  6040       eors r0, r4
0008e9c0  042d       cmp r5, #4
0008e9c2  c3f82404   str.w r0, [r3, #0x424]
0008e9c6  eed1       bne #0x8e9a6
0008e9c8  f0bd       pop {r4, r5, r6, r7, pc}
```

### 0x3e5cc–0x3e5f4

```text
0003e5cc  b0b5       push {r4, r5, r7, lr}
0003e5ce  02af       add r7, sp, #8
0003e5d0  0022       movs r2, #0
0003e5d2  0c46       mov r4, r1
0003e5d4  0123       movs r3, #1
0003e5d6  1521       movs r1, #0x15
0003e5d8  0546       mov r5, r0
0003e5da  01f089f8   bl #0x3f6f0
0003e5de  a042       cmp r0, r4
0003e5e0  b8bf       it lt
0003e5e2  0446       movlt r4, r0
0003e5e4  7af082fd   bl #0xb90ec
0003e5e8  002c       cmp r4, #0
0003e5ea  a8bf       it ge
0003e5ec  6040       eorge r0, r4
0003e5ee  c5f80005   str.w r0, [r5, #0x500]
0003e5f2  b0bd       pop {r4, r5, r7, pc}
```

### 0x3e650–0x3e672

```text
0003e650  b0b5       push {r4, r5, r7, lr}
0003e652  02af       add r7, sp, #8
0003e654  0c46       mov r4, r1
0003e656  0546       mov r5, r0
0003e658  01f098f8   bl #0x3f78c
0003e65c  a042       cmp r0, r4
0003e65e  b8bf       it lt
0003e660  0446       movlt r4, r0
0003e662  7af043fd   bl #0xb90ec
0003e666  002c       cmp r4, #0
0003e668  a8bf       it ge
0003e66a  6040       eorge r0, r4
0003e66c  c5f8f804   str.w r0, [r5, #0x4f8]
0003e670  b0bd       pop {r4, r5, r7, pc}
```

### 0x47424–0x47446

```text
00047424  f0b5       push {r4, r5, r6, r7, lr}
00047426  03af       add r7, sp, #0xc
00047428  0368       ldr r3, [r0]
0004742a  ceb2       uxtb r6, r1
0004742c  0022       movs r2, #0
0004742e  1521       movs r1, #0x15
00047430  d3f88051   ldr.w r5, [r3, #0x180]
00047434  0123       movs r3, #1
00047436  0446       mov r4, r0
00047438  f8f75af9   bl #0x3f6f0
0004743c  3246       mov r2, r6
0004743e  0146       mov r1, r0
00047440  2046       mov r0, r4
00047442  a847       blx r5
00047444  f0bd       pop {r4, r5, r6, r7, pc}
```

### 0x3f78c–0x3f7f4

```text
0003f78c  90b5       push {r4, r7, lr}
0003f78e  01af       add r7, sp, #4
0003f790  0022       movs r2, #0
0003f792  0123       movs r3, #1
0003f794  1421       movs r1, #0x14
0003f796  0446       mov r4, r0
0003f798  fff7aaff   bl #0x3f6f0
0003f79c  d4f8fc34   ldr.w r3, [r4, #0x4fc]
0003f7a0  41f23012   movw r2, #0x1130
0003f7a4  8446       mov ip, r0
0003f7a6  002b       cmp r3, #0
0003f7a8  18bf       it ne
0003f7aa  9c46       movne ip, r3
0003f7ac  114b       ldr r3, [pc, #0x44]
0003f7ae  7b44       add r3, pc
0003f7b0  1b68       ldr r3, [r3]
0003f7b2  1b68       ldr r3, [r3]
0003f7b4  9b5c       ldrb r3, [r3, r2]
0003f7b6  dbb1       cbz r3, #0x3f7f0
0003f7b8  2079       ldrb r0, [r4, #4]
0003f7ba  0428       cmp r0, #4
0003f7bc  43b2       sxtb r3, r0
0003f7be  17d0       beq #0x3f7f0
0003f7c0  38b9       cbnz r0, #0x3f7d2
0003f7c2  dff83430   ldr.w r3, [pc, #0x34]
0003f7c6  7b44       add r3, pc
0003f7c8  1b68       ldr r3, [r3]
0003f7ca  1968       ldr r1, [r3]
0003f7cc  b1f9a619   ldrsh.w r1, [r1, #0x9a6]
0003f7d0  09e0       b #0x3f7e6
0003f7d2  012b       cmp r3, #1
0003f7d4  01d0       beq #0x3f7da
0003f7d6  0021       movs r1, #0
0003f7d8  05e0       b #0x3f7e6
0003f7da  084b       ldr r3, [pc, #0x20]
0003f7dc  7b44       add r3, pc
0003f7de  1b68       ldr r3, [r3]
0003f7e0  1968       ldr r1, [r3]
0003f7e2  b1f9a819   ldrsh.w r1, [r1, #0x9a8]
0003f7e6  6046       mov r0, ip
0003f7e8  0122       movs r2, #1
0003f7ea  6af0cffa   bl #0xa9d8c
0003f7ee  8446       mov ip, r0
0003f7f0  6046       mov r0, ip
0003f7f2  90bd       pop {r4, r7, pc}
```

## Continuation: fresh binary excerpts

### 8e824–8e852

```text
0008e824  b0b5       push {r4, r5, r7, lr}
0008e826  02af       add r7, sp, #8
0008e828  d0f8e83c   ldr.w r3, [r0, #0xce8]
0008e82c  0948       ldr r0, [pc, #0x24]
0008e82e  0d46       mov r5, r1
0008e830  9446       mov ip, r2
0008e832  7844       add r0, pc
0008e834  5900       lsls r1, r3, #1
0008e836  0068       ldr r0, [r0]
0008e838  db00       lsls r3, r3, #3
0008e83a  01eb0302   add.w r2, r1, r3
0008e83e  0ceb0204   add.w r4, ip, r2
0008e842  0221       movs r1, #2
0008e844  0068       ldr r0, [r0]
0008e846  dbf791fa   bl #0x69d6c
0008e84a  2946       mov r1, r5
0008e84c  2246       mov r2, r4
0008e84e  2bf061fe   bl #0xba514
```

### 92bd0–92cd4

```text
00092bd0  f0b5       push {r4, r5, r6, r7, lr}
00092bd2  03af       add r7, sp, #0xc
00092bd4  2de9000d   push.w {r8, sl, fp}
00092bd8  86b0       sub sp, #0x18
00092bda  0491       str r1, [sp, #0x10]
00092bdc  3d49       ldr r1, [pc, #0xf4]
00092bde  8346       mov fp, r0
00092be0  4ff0000a   mov.w sl, #0
00092be4  00f51a63   add.w r3, r0, #0x9a0
00092be8  0291       str r1, [sp, #8]
00092bea  3b49       ldr r1, [pc, #0xec]
00092bec  0392       str r2, [sp, #0xc]
00092bee  0193       str r3, [sp, #4]
00092bf0  0091       str r1, [sp]
00092bf2  0299       ldr r1, [sp, #8]
00092bf4  5846       mov r0, fp
00092bf6  5246       mov r2, sl
00092bf8  7944       add r1, pc
00092bfa  51f82a10   ldr.w r1, [r1, sl, lsl #2]
00092bfe  0591       str r1, [sp, #0x14]
00092c00  0499       ldr r1, [sp, #0x10]
00092c02  fbf70ffe   bl #0x8e824
00092c06  039b       ldr r3, [sp, #0xc]
00092c08  03fb00f8   mul r8, r3, r0
00092c0c  baf1010f   cmp.w sl, #1
00092c10  14bf       ite ne
00092c12  0023       movne r3, #0
00092c14  0123       moveq r3, #1
00092c16  b8f1000f   cmp.w r8, #0
00092c1a  d4bf       ite le
00092c1c  0023       movle r3, #0
00092c1e  03f00103   andgt r3, r3, #1
00092c22  b3b1       cbz r3, #0x92c52
00092c24  0121       movs r1, #1
00092c26  0a20       movs r0, #0xa
00092c28  1df008f8   bl #0xafc3c
00092c2c  0146       mov r1, r0
00092c2e  4046       mov r0, r8
00092c30  aff05eeb   blx #0x1422f0
00092c34  294b       ldr r3, [pc, #0xa4]
00092c36  83fb0812   smull r1, r2, r3, r8
00092c3a  4feae873   asr.w r3, r8, #0x1f
00092c3e  c3eba203   rsb r3, r3, r2, asr #2
00092c42  5a00       lsls r2, r3, #1
00092c44  db00       lsls r3, r3, #3
00092c46  1344       add r3, r2
00092c48  9845       cmp r8, r3
00092c4a  0cbf       ite eq
00092c4c  8046       moveq r8, r0
00092c4e  00f10108   addne.w r8, r0, #1
00092c52  019c       ldr r4, [sp, #4]
00092c54  0025       movs r5, #0
00092c56  f4b1       cbz r4, #0x92c96
00092c58  b4f90430   ldrsh.w r3, [r4, #4]
00092c5c  b3f1ff3f   cmp.w r3, #-1
00092c60  19dd       ble #0x92c96
00092c62  a379       ldrb r3, [r4, #6]
00092c64  bbb1       cbz r3, #0x92c96
00092c66  28e0       b #0x92cba
00092c68  5846       mov r0, fp
00092c6a  0499       ldr r1, [sp, #0x10]
00092c6c  059a       ldr r2, [sp, #0x14]
00092c6e  2346       mov r3, r4
00092c70  fdf77cf8   bl #0x8fd6c
00092c74  0646       mov r6, r0
00092c76  70b1       cbz r0, #0x92c96
00092c78  2046       mov r0, r4
00092c7a  4ff0ff31   mov.w r1, #-1
00092c7e  0cf041fe   bl #0x9f904
00092c82  0128       cmp r0, #1
00092c84  0246       mov r2, r0
00092c86  18bf       it ne
00092c88  b044       addne r8, r6
00092c8a  04d1       bne #0x92c96
00092c8c  0398       ldr r0, [sp, #0xc]
00092c8e  3146       mov r1, r6
00092c90  17f07cf8   bl #0xa9d8c
00092c94  8044       add r8, r0
00092c96  0135       adds r5, #1
00092c98  162d       cmp r5, #0x16
00092c9a  01d0       beq #0x92ca0
00092c9c  2034       adds r4, #0x20
00092c9e  dae7       b #0x92c56
00092ca0  009b       ldr r3, [sp]
00092ca2  5846       mov r0, fp
00092ca4  0599       ldr r1, [sp, #0x14]
00092ca6  7b44       add r3, pc
00092ca8  4246       mov r2, r8
00092caa  1b68       ldr r3, [r3]
00092cac  0af1010a   add.w sl, sl, #1
00092cb0  9847       blx r3
00092cb2  baf10a0f   cmp.w sl, #0xa
00092cb6  9cd1       bne #0x92bf2
00092cb8  07e0       b #0x92cca
00092cba  2046       mov r0, r4
00092cbc  4ff0ff31   mov.w r1, #-1
00092cc0  0df00af9   bl #0x9fed8
00092cc4  0028       cmp r0, #0
00092cc6  e6d0       beq #0x92c96
00092cc8  cee7       b #0x92c68
00092cca  a7f1180d   sub.w sp, r7, #0x18
00092cce  bde8000d   pop.w {r8, sl, fp}
00092cd2  f0bd       pop {r4, r5, r6, r7, pc}
```

### 53168–53208

```text
00053168  aa4b       ldr r3, [pc, #0x2a8]
0005316a  d0f81003   ldr.w r0, [r0, #0x310]
0005316e  0121       movs r1, #1
00053170  7b44       add r3, pc
00053172  4ff0ff32   mov.w r2, #-1
00053176  1b68       ldr r3, [r3]
00053178  1990       str r0, [sp, #0x64]
0005317a  0793       str r3, [sp, #0x1c]
0005317c  1868       ldr r0, [r3]
0005317e  0091       str r1, [sp]
00053180  0391       str r1, [sp, #0xc]
00053182  8918       adds r1, r1, r2
00053184  2523       movs r3, #0x25
00053186  2492       str r2, [sp, #0x90]
00053188  0193       str r3, [sp, #4]
0005318a  0a46       mov r2, r1
0005318c  123b       subs r3, #0x12
0005318e  0293       str r3, [sp, #8]
00053190  199b       ldr r3, [sp, #0x64]
00053192  39f085fd   bl #0x8cca0
00053196  079b       ldr r3, [sp, #0x1c]
00053198  0022       movs r2, #0
0005319a  0621       movs r1, #6
0005319c  1a90       str r0, [sp, #0x68]
0005319e  1868       ldr r0, [r3]
000531a0  0823       movs r3, #8
000531a2  0093       str r3, [sp]
000531a4  1633       adds r3, #0x16
000531a6  0291       str r1, [sp, #8]
000531a8  0193       str r3, [sp, #4]
000531aa  1a99       ldr r1, [sp, #0x68]
000531ac  1d3b       subs r3, #0x1d
000531ae  0392       str r2, [sp, #0xc]
000531b0  0493       str r3, [sp, #0x10]
000531b2  39f0f9fc   bl #0x8cba8
000531b6  089a       ldr r2, [sp, #0x20]
000531b8  1168       ldr r1, [r2]
000531ba  d1f80c33   ldr.w r3, [r1, #0x30c]
000531be  9a00       lsls r2, r3, #2
000531c0  1b01       lsls r3, r3, #4
000531c2  1344       add r3, r2
000531c4  da00       lsls r2, r3, #3
000531c6  c3eb0203   rsb r3, r3, r2
000531ca  5b18       adds r3, r3, r1
000531cc  4ff0ff31   mov.w r1, #-1
000531d0  a3f85810   strh.w r1, [r3, #0x58]
000531d4  099a       ldr r2, [sp, #0x24]
000531d6  0123       movs r3, #1
000531d8  0221       movs r1, #2
000531da  1068       ldr r0, [r2]
000531dc  0093       str r3, [sp]
000531de  0622       movs r2, #6
000531e0  109b       ldr r3, [sp, #0x40]
000531e2  0af0e7f8   bl #0x5d3b4
000531e6  1b9a       ldr r2, [sp, #0x6c]
000531e8  1a98       ldr r0, [sp, #0x68]
000531ea  199b       ldr r3, [sp, #0x64]
000531ec  82f00101   eor r1, r2, #1
000531f0  0122       movs r2, #1
000531f2  3ef0c7fc   bl #0x91b84
000531f6  dff82002   ldr.w r0, [pc, #0x220]
000531fa  1a99       ldr r1, [sp, #0x68]
000531fc  0022       movs r2, #0
000531fe  7844       add r0, pc
00053200  0068       ldr r0, [r0]
00053202  0068       ldr r0, [r0]
00053204  4ff06cf9   bl #0xa24e0
```

### 91b84–91bc8

```text
00091b84  f0b5       push {r4, r5, r6, r7, lr}
00091b86  03af       add r7, sp, #0xc
00091b88  ceb2       uxtb r6, r1
00091b8a  0446       mov r4, r0
00091b8c  1d46       mov r5, r3
00091b8e  16b1       cbz r6, #0x91b96
00091b90  0021       movs r1, #0
00091b92  fdf741fe   bl #0x8f818
00091b96  2368       ldr r3, [r4]
00091b98  2046       mov r0, r4
00091b9a  1b6a       ldr r3, [r3, #0x20]
00091b9c  9847       blx r3
00091b9e  2946       mov r1, r5
00091ba0  2046       mov r0, r4
00091ba2  fcf7ddfc   bl #0x8e560
00091ba6  2368       ldr r3, [r4]
00091ba8  6579       ldrb r5, [r4, #5]
00091baa  0021       movs r1, #0
00091bac  2046       mov r0, r4
00091bae  1b6f       ldr r3, [r3, #0x70]
00091bb0  3246       mov r2, r6
00091bb2  9847       blx r3
00091bb4  ff2d       cmp r5, #0xff
00091bb6  69b2       sxtb r1, r5
00091bb8  05d0       beq #0x91bc6
00091bba  2368       ldr r3, [r4]
00091bbc  2046       mov r0, r4
00091bbe  0122       movs r2, #1
00091bc0  d3f88430   ldr.w r3, [r3, #0x84]
00091bc4  9847       blx r3
00091bc6  f0bd       pop {r4, r5, r6, r7, pc}
```

### 8e508–8e518

```text
0008e508  0020       movs r0, #0
0008e50a  7047       bx lr
0008e50c  a0f5c470   sub.w r0, r0, #0x188
0008e510  00f000b8   b.w #0x8e514
0008e514  0020       movs r0, #0
0008e516  7047       bx lr
```

### 9ff38–9ff62

```text
0009ff38  b0b5       push {r4, r5, r7, lr}
0009ff3a  02af       add r7, sp, #8
0009ff3c  4ff0ff33   mov.w r3, #-1
0009ff40  8380       strh r3, [r0, #4]
0009ff42  084b       ldr r3, [pc, #0x20]
0009ff44  0025       movs r5, #0
0009ff46  0446       mov r4, r0
0009ff48  7b44       add r3, pc
0009ff4a  8571       strb r5, [r0, #6]
0009ff4c  c571       strb r5, [r0, #7]
0009ff4e  0572       strb r5, [r0, #8]
0009ff50  4572       strb r5, [r0, #9]
0009ff52  1b68       ldr r3, [r3]
0009ff54  00f10c00   add.w r0, r0, #0xc
0009ff58  9847       blx r3
0009ff5a  2576       strb r5, [r4, #0x18]
0009ff5c  6583       strh r5, [r4, #0x1a]
0009ff5e  a583       strh r5, [r4, #0x1c]
0009ff60  b0bd       pop {r4, r5, r7, pc}
```

### a9d8c–a9dd2

```text
000a9d8c  f0b5       push {r4, r5, r6, r7, lr}
000a9d8e  03af       add r7, sp, #0xc
000a9d90  d1f10103   rsbs.w r3, r1, #1
000a9d94  38bf       it lo
000a9d96  0023       movlo r3, #0
000a9d98  0028       cmp r0, #0
000a9d9a  08bf       it eq
000a9d9c  43f00103   orreq r3, r3, #1
000a9da0  d6b2       uxtb r6, r2
000a9da2  0bb1       cbz r3, #0xa9da8
000a9da4  0023       movs r3, #0
000a9da6  12e0       b #0xa9dce
000a9da8  00fb01f0   mul r0, r0, r1
000a9dac  0023       movs r3, #0
000a9dae  6422       movs r2, #0x64
000a9db0  0446       mov r4, r0
000a9db2  4feae475   asr.w r5, r4, #0x1f
000a9db6  2046       mov r0, r4
000a9db8  2946       mov r1, r5
000a9dba  99f036ee   blx #0x143a28
000a9dbe  0346       mov r3, r0
000a9dc0  28b9       cbnz r0, #0xa9dce
000a9dc2  26b1       cbz r6, #0xa9dce
000a9dc4  002d       cmp r5, #0
000a9dc6  acbf       ite ge
000a9dc8  0123       movge r3, #1
000a9dca  4ff0ff33   movlt.w r3, #-1
000a9dce  1846       mov r0, r3
000a9dd0  f0bd       pop {r4, r5, r6, r7, pc}
```

### 5db18–5db72

```text
0005db18  f0b5       push {r4, r5, r6, r7, lr}
0005db1a  03af       add r7, sp, #0xc
0005db1c  4df8048d   str r8, [sp, #-0x4]!
0005db20  4db2       sxtb r5, r1
0005db22  5eb2       sxtb r6, r3
0005db24  0021       movs r1, #0
0005db26  0ffa82f8   sxth.w r8, r2
0005db2a  0446       mov r4, r0
0005db2c  0246       mov r2, r0
0005db2e  92f90c30   ldrsb.w r3, [r2, #0xc]
0005db32  ab42       cmp r3, r5
0005db34  0ad1       bne #0x5db4c
0005db36  92f90d30   ldrsb.w r3, [r2, #0xd]
0005db3a  b342       cmp r3, r6
0005db3c  06d1       bne #0x5db4c
0005db3e  8b00       lsls r3, r1, #2
0005db40  03eb0400   add.w r0, r3, r4
0005db44  c289       ldrh r2, [r0, #0xe]
0005db46  4244       add r2, r8
0005db48  c281       strh r2, [r0, #0xe]
0005db4a  0fe0       b #0x5db6c
0005db4c  0131       adds r1, #1
0005db4e  0432       adds r2, #4
0005db50  0429       cmp r1, #4
0005db52  ecd1       bne #0x5db2e
0005db54  2046       mov r0, r4
0005db56  fff7d1ff   bl #0x5dafc
0005db5a  b0f1ff3f   cmp.w r0, #-1
0005db5e  05d0       beq #0x5db6c
0005db60  8000       lsls r0, r0, #2
0005db62  0019       adds r0, r0, r4
0005db64  0573       strb r5, [r0, #0xc]
0005db66  4673       strb r6, [r0, #0xd]
0005db68  a0f80e80   strh.w r8, [r0, #0xe]
0005db6c  5df8048b   ldr r8, [sp], #4
0005db70  f0bd       pop {r4, r5, r6, r7, pc}
```

### 64be4–64c4c

```text
00064be4  f0b5       push {r4, r5, r6, r7, lr}
00064be6  03af       add r7, sp, #0xc
00064be8  2de9000d   push.w {r8, sl, fp}
00064bec  8246       mov sl, r0
00064bee  1748       ldr r0, [pc, #0x5c]
00064bf0  1446       mov r4, r2
00064bf2  8b46       mov fp, r1
00064bf4  7844       add r0, pc
00064bf6  0521       movs r1, #5
00064bf8  0568       ldr r5, [r0]
00064bfa  2868       ldr r0, [r5]
00064bfc  05f0b6f8   bl #0x69d6c
00064c00  2246       mov r2, r4
00064c02  0721       movs r1, #7
00064c04  55f086fc   bl #0xba514
00064c08  0521       movs r1, #5
00064c0a  8046       mov r8, r0
00064c0c  2868       ldr r0, [r5]
00064c0e  05f0adf8   bl #0x69d6c
00064c12  2246       mov r2, r4
00064c14  0821       movs r1, #8
00064c16  55f07dfc   bl #0xba514
00064c1a  0521       movs r1, #5
00064c1c  0646       mov r6, r0
00064c1e  2868       ldr r0, [r5]
00064c20  05f0a4f8   bl #0x69d6c
00064c24  0921       movs r1, #9
00064c26  2246       mov r2, r4
00064c28  55f074fc   bl #0xba514
00064c2c  50b9       cbnz r0, #0x64c44
00064c2e  b8f1000f   cmp.w r8, #0
00064c32  07d1       bne #0x64c44
00064c34  5046       mov r0, sl
00064c36  3146       mov r1, r6
00064c38  4246       mov r2, r8
00064c3a  4346       mov r3, r8
00064c3c  fff70cff   bl #0x64a58
00064c40  0bfb0044   mla r4, fp, r0, r4
00064c44  2046       mov r0, r4
00064c46  bde8000d   pop.w {r8, sl, fp}
00064c4a  f0bd       pop {r4, r5, r6, r7, pc}
```

### Independent numeric evaluation

Re-decompressed the hashed PCNew and PCStatUp assets and computed the four coefficient dot products in memory: `(class,HP,SP) = (0,600,112), (1,336,128), (2,312,234), (3,480,300)`. No evaluator file, build, or save was created. The normal-mode/persistent-modifier boundaries above still apply.


## Live-resource integration handoff, 2026-09-08

Prior work checked first: Fermat's continuation above already closes fresh-slot selection, PCNew attributes, PCStatUp HP/SP coefficients and starter-weapon contributions. Parent's `gameplay-script-integration-20260907.md` records implemented resource aggregation and equipped-item eligibility. Do not duplicate those helpers. This follow-up re-read current combat/engine source and freshly decoded level-change/FullSP code; only this report was appended. No tests, builds, engine/UIKit changes or runtime observation were performed.

### Current source boundary

`combat.rs` already supplies `XlsPCNew::base_stats`, `base_stat_growth`, `class_resource_base`, `class_resources_with_modifiers`, `resource_stat_total`, `player_experience_threshold`, `player_experience_rollover`, `CharacterCombatState` and `PlayerCombatState`. Equipped modifier selection is implemented in inventory and has existing combat tests. `CharacterCombatState` stores distinct current/cap HP/SP, fills on construction and clamps setters, but exposes no cap-update API; reconstructing it on every recalculation would erroneously refill resources and reset combat state. Its `full_sp` does not model the original player accumulator described below.

Current `NativeEngine::StartNewGame` sets level1, XP/money0 and marks inventory initialization pending. `initialize_player_inventory` creates the selected class inventory separately. `add_scalar_rewards` applies XP rollover and publishes level/remainder/money only. Engine fields, snapshot and save serialization have no owned combat state, four base attributes or current/cap HP/SP. Thus existing numeric helpers do not yet provide live HUD or damage state. Existing saves cannot supply resource values they never stored; loading them needs an explicit migration/unsupported-state policy, not an accidental full-resource reset.

### Exact level-change sequence and refill

`0x95bd4–0x95bd6` calls `0x95978(player,+1,0)` after strict XP-over-threshold comparison (`0x95bbe–0x95bc0`, unsigned BLS means equality does not level). Level limit is99; preserve the existing threshold/rollover helpers and distinguish their arithmetic subset from original alive/UI gates.

On the accepted path, `0x959ae–0x959b2` changes level first. `0x959f4–0x95a32` obtains growth for attributes0..3 through `0x8e920` and calls `CMvCharacter::IncStat` with bank4. Resolved non-lazy pointer at `0x175274` verifies that callee; bank4 maps onto base array+0x424. For divisor d=PCNew column8+attribute: growth is `newLevel/d - oldLevel/d` when d>1, otherwise level delta. `0x8e946/0x8e952` call ARM signed integer division; valid positive levels yield floor division. Do not add a constant attribute increment every level or discard player-allocated base attributes when applying growth.

`0x95a34–0x95a42` invokes recalculation virtual+0xc8 with arguments(0,0,1). Then `0x95a44–0x95a50` calls AddStatPoint(6*delta), through `0x1757fc`; `0x95a52–0x95a5e` calls AddSkillPoint(2*delta), through `0x175800`. These are unspent point awards, distinct from automatic attribute growth. Initial point balances are not newly established here.

`0x95a60–0x95a70` obtains the NEW HP cap through `0x3f78c`, then calls SetHP(cap) through `0x175254`. `0x95a72–0x95a7c` calls FullSP(true) through `0x1752d0`. A successful level increase therefore fully restores BOTH resources after recalculation; it does not merely add the cap difference or preserve the old percentage. This fill occurs even if a particular cap did not grow. XP awards that leave the level unchanged do not execute this level-change refill.

FullSP dispatches to player SetSP override `0x97974`. It calls base SetSP through `0x1757b0` (`0x97998`), then true clears player+0xcf0 (`0x9799a–0x979a2`). With false, `0x979a4–0x979c0` instead updates that accumulator to `max(0, oldAccumulator + newSP - oldSP)`. The accumulator's higher-level purpose remains unnamed; do not silently claim the current Rust full_sp helper reproduces this side effect. Later level-up effects/sound/UI work at `0x95aae+` remains outside resource arithmetic.

### Minimum correct integration policy for parent

1. Fresh initialization must combine the selected class, loaded PCNew/PCStatUp tables and actual eligible equipped modifiers before publishing ready resources. In the verified ordinary/no-title/no-skill/no-HP-override subset, begin with these attribute arrays and full caps:

| Class | Base attributes0..3 | HP/current=max | SP/current=max | Level2 automatic attributes | Level2 caps without other modifiers |
|---|---|---:|---:|---|---|
|Sword Knight|12,6,10,8|600|112|13,7,11,9|660/126|
|Shadow Hunter|10,12,6,8|336|128|11,13,7,9|392/144|
|Mechanic Launcher|5,12,6,13|312|234|6,13,7,14|364/252|
|Nature Shaman|6,5,10,15|480|300|7,6,11,16|528/320|

2. Own mutable current HP/SP separately from derived caps and base attributes. Damage/SP spending, HUD queries and saves must use the same state. Ordinary equipment/stat recomputation should update caps and clamp existing resources, not call the full constructor. New Game and accepted level-up are explicit fill events; map changes, menu transitions and HUD refresh are not.
3. Stage reward rollover, automatic growth, point awards, equipped-stat recalculation and current-resource refill together before publishing level/XP/inventory. Missing tables or invalid class/modifier inputs must not leave a partially advanced level with stale caps. Multiple positive levels can use the existing divisor-difference helper for final attributes, but per-level side effects still require their own treatment.
4. Persist class, base/allocated attributes, resource currents and any supported point balances with deliberate save-version handling; derive/validate caps from the matching loaded data and modifiers. Continue must restore currents rather than invoke fresh initialization. Expose current/max pairs and readiness for HUD; fixed full bars cannot stand in for unknown state.
5. This closes ordinary fresh HP/SP plus level-up fill policy, not all combat attributes/damage formulas, selected-title persistence, skill contributions or special HP mode. Preserve Fermat's unresolved context bounds above and use an explicit supported context rather than presenting absent modifier state as recovered zero.

Suggested verification when integration is owned: all four fresh class rows; damaged/spent resources at threshold equality versus threshold+1; multi-level automatic growth plus6stat/+2skill points per gained level; level99 behavior; unchanged-level rewards do not heal; equipment cap shrink clamps without refill; save/load preserves depleted values; rejected/missing data leaves the whole reward transaction unchanged. No new runtime or test result is claimed by this read-only handoff.
