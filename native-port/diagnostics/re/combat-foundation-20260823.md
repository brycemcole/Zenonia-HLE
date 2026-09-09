# Combat foundation evidence

Date: 2026-08-23

## Inputs

- ARMv7 Thumb disassembly: `z3-armv7-thumb-targeted.asm`
- ARMv7 symbols: `z3-armv7.nm`
- `data/XlsPCAction.zt1`, SHA-256 `83f9abadf32b30479cda1c2230f168ec63b84809cf4cbed5e88d066ac85a487d`
- `pc/000.pza`, SHA-256 `8691016c64a359404379f3adc2e428c50656acba3291ee6318bc79b7a88999b9`

## Recovered state

| ARMv7 symbol/address | Observed behavior | Native state |
| --- | --- | --- |
| `CMvObject::AmIBattleObject` `0x3d250` | Signed byte `this+0x04` is accepted only for `0, 1, 4, 5, 12`. | `ObjectCombatState::is_battle_object` |
| `CMvObject::IsAlive` `0x3d220` | Signed halfword `this+0x24` is nonzero for alive. | `ObjectCombatState::is_alive` |
| `CMvObject::KillMyself` `0x3d22c` | Stores zero to `this+0x24`. | `ObjectCombatState::kill_myself` |
| `CMvObject::IsDeadBody` `0x3d234` | Byte `this+0x20` is dead-body only when it is zero. | `ObjectCombatState::is_dead_body` |
| `CMvObject::GetAni` `0x3d4dc` | Action value at `this+0x10` indexes an animation pointer array. | `ObjectCombatState::action_id` and `ActionClip` pairing |
| `CMvMob::IsAlive` `0x3e63c` | Decoded HP at `this+0x4f8` is nonzero for alive. | `CharacterCombatState::is_alive` |
| `CMvCharacter::SetHP` `0x3e650` | Requested HP is capped at the recovered max; negative/zero values encode as logical zero. | `CharacterCombatState::set_hp` |
| `CMvCharacter::KillMyself` `0x3e674` | Calls the virtual setter with zero. | `CharacterCombatState::kill_myself` |
| `CMvCharacter::SetSP` `0x3e5cc` | SP follows the same bounded setter shape at `this+0x500`. | `CharacterCombatState::set_sp` |
| `CMvCharacter::IsDeadBody` `0x3e518` | Signed byte `this+0x688` is dead-body when it is not `-1`. | `CharacterCombatState::is_dead_body` |
| `CMvCharacter::IncreaseMovingCnt` `0x47330` | Byte `this+0x4db` increments and wraps at the supplied animation count. | `AnimationCursor::advance` |
| `CMvCharacter::IsDoNotAttackStatus` `0x473bc` | Checks status `3` for nonzero object types, then `4`, `0`, `0x23`, `0x20`, `0x21`. | `CharacterCombatState::is_do_not_attack_status` |
| `CMvCharacter::GetWeaponDefaultHitRate` `0x3e4d8` | Returns `0`. | `CharacterCombatState::weapon_default_hit_rate` |
| `CMvCharacter::GetCriticalAddPercent` `0x470f0` | Returns `100`. | `CharacterCombatState::critical_add_percent` |
| `CMvPlayer::IsFinalCombo` `0x978c0` | Combo byte at `this+0xce0` is final when it is at least the helper boundary. | `PlayerCombatState::is_final_combo` |
| `CMvPlayer::IsLastBasicCombo` `0x975c0` | Helper difference equals the supplied integer. | `PlayerCombatState::is_last_basic_combo` |
| `CMvPlayer::IsFinalComboRange` `0x975ec` | Helper difference is less than the supplied integer. | `PlayerCombatState::is_final_combo_range` |

`ActionClip` does not infer a row-to-PZA mapping. The caller supplies both indices, and the test binds table row 0 to PZA action 0 and row 2 to PZA action 2. Real `XlsPCAction.zt1` values are action type 2/sound 2 for row 0 and action type 7/sound 3 for row 2. Real `pc/000.pza` action 0 has four frames with first entry `(image_index, dx, dy) = (0, 2, 0)`, and action 2 has image indices `29, 30, 31, 32`.

## Scope and remaining integration

The native model covers deterministic entity life/death channels, bounded HP/SP, status gates, action/frame selection, and player combo predicates. It does not claim damage formulas, hitboxes, map collision, AI, resource-manager ownership, or an inferred semantic mapping between action-table rows and PZA action indices. Those remain integration work against the original call sites and runtime evidence.


## Original damage and kill EXP audit — 2026-09-08

Read-only source/binary audit; this appendix is the only intended repository edit. No engine/combat code, tests, dialogue, widescreen, build, or device operations. Runtime source observations below are a snapshot during parallel work, not a claim about subsequent agent changes.

### Reproduction and arithmetic contract

Re-decode each address range below with `python3 native-port/diagnostics/re/disasm-thumb-range.py START END` (hex addresses). Binary: `native-port/diagnostics/re/z3-armv7.thin`, SHA256 `a8255f4f26d80f32f208906e41f517fb4e9591be9e4ff8b9e76930f81055da82`. Use `z3-armv7.nm`, `z3-armv7-relocs.txt`, and `otool -Iv` for retained names and imported pointer slots; nearest surviving symbol in the old whole-binary listing is NOT the name of a stripped function. Literal pools and jump tables are data; restart decoding at proven branch/function boundaries if linear decoding stops.

Balance values were read directly from `build/evidence/guest-package/Payload/zenonia3.app/XlsBalance.zt1`, SHA256 `d8d706039a3c5e62447d55336f61c543e459676ec78f683fa858c0fd2808ed4c`. Zlib at file+8 yields GXL1, one type-2 column, 351 two-byte rows; payload data starts at11. `B[r]` below means column0,row r, as passed to `0xba514` after table-manager selector19. Keep the actual balance asset/context; values are not universal constants across releases.

- `P(v,p) = stat_percent_adjust(v,p,true)`: `0xa9d8c..0xa9dd2` returns0 for zero input/percent; multiplies low32 bits, interprets product signed, divides by100 truncating toward zero, and substitutes sign(product)*1 if quotient is0. Wrapped zero product with nonzero inputs returns+1. Do not combine sequential P stages or substitute floating point/floor division.
- `S(entity,id,extra)` is `0x3f6f0(entity,id,extra,1)`: decoded base + primary flat + extra + secondary flat, then P of that flat sum by summed percent banks. Stat6 instead computes its percentage on `max(0,flat - virtual[0x160]())`, then adds the result to flat. Existing `resource_stat_total` is insufficient for that stat6 exception.
- RNG `R(n)` at `0xbba0c..0xbba48`: if signed n<=0, return0 without advancing; otherwise `seed = low32(seed*214013 +2531011)`; return `((seed>>16)&32767) % n`. Constants are at0xbba40/44. `blx 0x142528` switches to ARM: ARM decoding shows unsigned remainder by shift/subtract (do not Thumb-decode this callee). Thus R is modulo-biased, including hit/critical rolls; it is not a uniform host RNG. Preserve call order, including forced-critical and low-damage rerolls. Initial seed and cross-system consumption remain untraced.

### Proven ordinary basic-attack pipeline

Binary vtable evidence: mob address-point0x178794 has slots0x168=0x45605,0x16c=0x439e1,0x170=0x41871,0x190=0x7ab8d. Player address-point0x178f10 has0x168=0x93365,0x16c=0x901f1,0x170=0x41871,0x190=0x91511. Low bit marks Thumb. Relocations at0x17887c/0x178ff8 identify slot0xe8 as `IsFinalCombo`, not a generic capability flag.

1. **Hit gate** `0x3f97c..0x3f9fa`, used by `0x4390c..0x43940`: `H=clamp(S(attacker,6,0)-S(target,7,0)+100*(attacker.level-target.level),1500,9500)`. Accept when `R(10000)+1 <= H`, else return damage0 before attack-roll RNG. Attacker parent pointer+0x1bc causes the calculation to repeat using that parent, ending at the root; target stays unchanged. Probability thresholds are in ten-thousandths, but actual LCG/modulo probabilities are biased.
2. **Player attack roll** `0x8ee30..0x8ee88`, `0x8edd8..0x8ee2c`, `0x93364..0x93382`: let A=S(player,4,0), D=S(player,1,0). If A>0: low=`max(0,A-max(1,P(D,B[0x83])))`; high=`A+max(1,P(D,B[0x84]))`; sample=`low+R(high+1-low)`. If A<=0 both endpoint helpers return0. Recovered B[0x83]=4, B[0x84]=6. Stat1's semantic attribute name should be tied to the class-stat mapping, not guessed here.
3. **Mob/shared attack roll** `0x45604..0x45660`: if A=S(mob,4,0)<=0 return0; otherwise spread=`max(1,P(A,B[0x85]))`, low=`max(0,A-spread)`, sample=`low+R(A+spread+1-low)`. B[0x85]=10. This differs from the player override.
4. **Attack scale, defense, statuses** `0x43940..0x439da`: scaled=`P(sample,scale)`; if attacker+0x17b==0 and status0x11 active, derive its cost with0x4313c using maxSP; if currentSP covers it, spend it and double scaled. Then damage=`max(1,scaled-S(target,5,0))`. If attacker status0x19 active, subtract its0x4313c value and clamp at0. The status helper0x4313c..0x43172 returns a status value or P(base,value) when its record mode byte+5 is1; active-time evaluation is0x47558, not a constant percentage.
5. **Scale source and ordered finishing stages**: mob `0x439e0..0x43a4e` supplies scale100, then element stage0x41fe4, critical stage0x417b4, final stage0x3f800. Player `0x901f0..0x9028e` uses explicit scale unless -1, in which case0x8e9ec reads `B[0x49 +6*class +comboByte]`; it then follows those same stages. Binary attack-scale indexing uses combo byte+0xce0. The Rust combo boundary/difference fields are caller supplied; integration must reproduce the original combo sequence and must not assume a zero-based scale row. Row0x49=8000 is not a sensible assumed default attack scale; actual combo indexing matters. Raw rows for comboByte1..5 by class0..3: [75,85,90,50,120], [60,70,70,120,60], [80,80,90,150,200], [80,80,80,80,65].
6. **Element stage** `0x41fe4..0x420f4`: absent target or element=-1 returns input. Otherwise delta=`max(1,attacker.virtual[0x12c](element)-target.virtual[0x130](element))`; probability is supplied or derived by0x3eb44. On `R(100)+1 <= probability`, add `trunc(max(1,P(damage,delta))/5)` to damage, then possibly apply an element status through0x3eab8/0x3eb00/0x3ea94 and target virtual0x1a4. /5 uses literal0x66666667 and shift1. Side-effect/status meanings and all skill variants remain outside this proven basic branch.
7. **Critical stage** `0x417b4..0x41870`: nonpositive input returns0 and clears critical flag. A pre-set flag gives threshold10000, but STILL draws `R(10000)+1`. Otherwise threshold=`max(S(attacker,8,0)-S(target,24,0), finalCombo ? suppliedFloor : 0)`. Success: damage=`S(attacker,18,damage+P(damage,criticalAddPercent))`, flag=1. Player sets forced flag for status0x1b or byte+0xdaf (then clears that byte); percentage is B[0x7e+class] = [70,100,90,80], not the base-class constant100. Player final-combo floor helper0x8eb44 returns B[0x7a]+class =60+class, in the same 10000 roll units (do not silently multiply by100). Mob override0x78ef4 ->0x78ed4 returns B[0x82]=85, not100; shared caller passes floor0.
8. **Final outgoing stat stage** `0x3f800..0x3f818`: nonpositive damage returns0, otherwise `S(attacker,17,damage)`. Target argument is unused in this helper.
9. **Receive/application** `0x41870..0x4193c` dispatches target virtual0x190. Mob override0x7ab8c forwards to0x45810, with animation/reaction bookkeeping. Player override0x91510..0x915e4 rejects invulnerable/nonpositive/global-blocked/action3-or4 cases; accepted attacker-present damage is scaled by B[0x15e]=80 via P before forwarding (no such scale when attacker null). Shared0x45810 rejects status0x21, tracks attacker, handles status removal/reflection/leech/reactions, then calls0x44ddc. In0x44ddc..0x44ec0: input<=0 does nothing; byte+0x4eb suppresses to0; otherwise input1..10 becomes `1+R(10)`, input>=11 is retained. Displayed number and HP subtraction use that final amount; decoded HP is passed through bounded SetHP; zero invokes0x3fbb0 death handling. Return/success from0x45810 uses pre-reroll damage, so do not conflate nominal damage, applied damage, and attack result.

Receive side-effect anchors:0x45894 uses target stat31 with incoming damage, and B[0x33]=30 chance to reflect the positive difference;0x45914..0x459c8 use attacker decoded banks+0x2d0/+0x400 and+0x2d4/+0x404 with B[0x31]/B[0x32]=20 chances for HP/SP restoration. Restoration amounts narrow to u16 before calls0x416e8/0x43848. These branches have additional caller flags; do not enable them unconditionally.

### Proven ordinary mob kill EXP (not generic AddExp)

Death-body state0 in0x7c5b0..0x7c646 calls0x7b7ac after excluding virtual0x3c slave state and virtual0x178 value6. `0x7b7ac..0x7b988` checks player alive, attribution helper0x40a28, and excludes mode-helper return5; training-map check (`IsTrainingMap`, pointer0x1752c8) excludes queueing later. Attribution0x40a28 compares mob/player+0x5c values and last-attacker+0x138's+0x5c; preserve this actual predicate rather than awarding every despawn. Mode-helper pointer0x1753b8 is LOCAL, so its UI label is not established here.

- `0x7b760..0x7b7ac`: baseEXP=`B[0xb4]*(effectiveMobLevel+1) + (effectiveMobLevel² arithmetic_shift_right1)`. B[0xb4]=8, so ordinary positive levels give `8*(L+1)+floor(L²/2)`. No random term in this EXP calculation.
- Effective L is0x7b648, NOT universally mob+0x4cf. Runtime byte>1 returns immediately; otherwise it resolves XlsChar column7, with conditional row correction and mode transformations (0x7b648..0x7b740). This accessor must be wired or supplied as an explicitly resolved input. The level-difference adjustment below uses runtime level bytes, distinct from this effective L.
- Delta=`mob.runtimeLevel-player.runtimeLevel`. Percent by delta: <=-10:50; -9..-8:60; -7..-6:70; -5..-4:80; -3..-2:90; -1..1:100; 2..3:110; 4..5:120; 6..7:130; 8..9:140; >=10:150. `award=max(1,P(baseEXP,percent))` (0x7b7d6..0x7b87e).
- Selected global record byte+0x68 (record stride140, selected index+0x30c) then applies P(award,B[0x10]=85) when1, or P(award,B[0x13]=75) when>1; zero skips. Do not label these modes without tracing their setter.
- Next, object type5 applies P(award,B[0xae]=300); ELSE virtual0x1e0(-1)==4 applies P(award,B[0x152]=300). These are mutually exclusive branches, not two multiplicative bonuses (0x7b8c8..0x7b91a).
- Non-training maps: if0x92f74 progression gate returnsfalse, low32 addition queues award into player+0xcd4 (0x7b930..0x7b94e). Fairy, if present, receives `max(1,award unsigned_shift_right1)` via0x4c3e4 and mob level via0x4c50c, even when the progression gate blocked player queueing. `CMvFairyObject::CalcBonusExp`0x4c6d8 returns unsigned floor(input/3), and0x4c3e4's own fairy-level/state gates decide its use. It is not a player kill-EXP multiplier.
- Player update0x968da..0x96932 applies pending+0xcd4 with0x95b74 after its action/update/alive gates, then clears pending. `0x95b74` first transforms a NONZERO pending award with0x8ffe8, then adds existing decoded+0xccc and does strict-greater-than threshold rollover. At player level99 it returns before applying pending award. In contrast named AddExp0x97934 checks0x92f74, directly adds its unsigned input to+0xccc, and calls0x95b74 with0; this bypasses0x8ffe8 and can preserve an added balance at cap. Existing generic rollover alone cannot encode these source-dependent policies.
- `0x8ffe8..0x90058`: for nonzero pending award, `result=max(1,P(pending,B[0x16]+activePackedBonus))`; B[0x16]=90. Bonus is0 unless signed low16 of decoded player+0xd40 ispositive; then signed high16 selects0x65d34's lookup.0x65d34..0x65d78 scans five signed IDs and reads B[0xa7+index] on match, else0 (values [50,0,0,30,30]). Packed-state meaning, lifetime/consumption, and ID labels remain unproven; do not call it an equipment/title bonus without tracing setters.
- Example only for explicit ordinary context (runtime/effective L10, playerL10, selected mode0, type not5/variant not4, no packed bonus, eligible, below cap): base138 -> level-adjusted138 -> queued138 -> applied124. L1/playerL1 in that same context gives16 ->14. These are arithmetic examples, not live gameplay captures.

Different reward path0x95c0c..0x95f38 computes coefficient*(stageByte²+10), writes global+0x764, and calls imported AddExp at0x95f02 (pointer0x1757e8). It must not replace ordinary kill EXP. Likewise0x7c494's level*B[0x17] plus randomized +/-B[0x18] percent feeds player+0xcdc, not EXP+0xcd4. Randomizing mob EXP by that nearby formula is incorrect.

### Runtime gaps and bounded integration handoff

Current `combat.rs` has HP/SP channels, status predicates, combo predicates, resource/stat-percent helpers and numeric XP rollover. It has no RNG, attack sampling, stat6 hit-rate exception, defense/critical/element pipeline, or kill-award calculation. `CharacterCombatState::damage` only saturating-subtracts a supplied amount. `engine.rs:599` applies caller-provided scalar XP immediately; it recalculates caps/growth and level-up resource fills but has no kill pending queue, attribution, original progression/mode gates, or0x8ffe8 award modifier. `engine.rs:698` exposes that raw player damage operation. `EngineEntity` is position/motion/direction/cursor only; Attack handling at813 sets a timer, and update1418 selects motion. No target HP/damage resolution/death-award transaction was found in these paths. Older evidence stating the engine has no player-owned HP/SP is stale; it now does.

Integration owner can bound work to ordinary basic attacks and ordinary mob kills:

1. Add isolated numeric stages using explicit resolved inputs and injectable original RNG state; keep P at every original boundary. Resolve aggregate stats4/5/6/7/8/17/18/24, class/combo scales, effective mob L and mode context before admitting a combatant. Reject/mark unsupported unknown inputs rather than fill them with zero.
2. Wire one attack contact transaction: original action/contact selection -> hit roll -> player/mob attack sampling -> scale/status/defense -> element -> critical -> stat17 -> receive override -> low-damage reroll -> same owned HP. Reuse existing player HP state, add corresponding mob state, and keep nominal/applied/result distinct. Numeric parity does not prove contact frames/hitboxes or AI.
3. On the original death transition exactly once, evaluate attribution and kill gates, compute award with each sequential truncation, queue it, then consume via the original player-update policy and0x8ffe8 before existing rollover/growth/fill logic. Persist enough pending/death state to prevent duplicate rewards; do not route all XP sources through kill modifiers or apply the bonus per kill when the original applies it to an aggregated pending batch.
4. Validate fixed RNG seeds including n<=0/no advance and modulo behavior; player versus mob sample endpoints; hit bounds/parent attribution; forced critical still consumes RNG; defense floor and status-zero result; damage0/1/10/11 and invulnerability; every delta-band edge; mode/type ordering; aggregated pending rounding; threshold equality/+1; level99 pending versus AddExp; one death/one award and save/resume pending state. No tests were run or added in this audit.

Unproven/full-parity boundary: complete class stat4/5 derivation and all modifier sources; special skill damage routes and overrides; all element-status timing; labels/setters of mode and packed-bonus state; RNG seed/global scheduling; exact contact frames/hitboxes, targeting, AI, death animation timing, and observed original-vs-native gameplay. The formulas above are instruction-backed at their stated inputs/branches; none is evidence that current native attacks already apply them.

## Ordinary stat initialization audit — 2026-09-08

Read first: `player-starting-stats-20260907.md` continuation and current `combat.rs`/`engine.rs`. Fresh decoding used `python3 native-port/diagnostics/re/disasm-thumb-range.py START END` on `z3-armv7.thin` (SHA256 a8255f4f26d80f32f208906e41f517fb4e9591be9e4ff8b9e76930f81055da82), with `otool -Iv`/relocations for imported slots. Numeric assets were read from `build/evidence/guest-package/Payload/zenonia3.app`, zlib at byte8, using `gen_tables.py::parse_gxl` without invoking its generator. This appendix changes evidence only; no original runtime execution, tests, builds or devices.

### Player: all ten PCStatUp outputs, starter banks and hit baseline

The existing fresh caller proof remains applicable: selected-slot halfword+0x68==0 at0x530b8; fresh0x53168/0x531e6 ->0x91b84 -> starter inventory0x8f818(0) ->0x95f7c(r2=1). Level=1; ClearStat(true); PCNew columns4..7; recompute0x97198(1,0,1); fill HP/SP. Continue takes a different branch. Attribute labels below remain indices0..3 rather than guessed STR/DEX/etc.

`0x92bd0` performs EACH attribute contribution separately. PCStatUp row=class*10+ordinal, column=attribute index (`0x8e824`); stat-ID map at0x16deac is `[4,5,7,8,24,6,20,21,17,23]`. Multiply attribute by coefficient. Only ordinal1/stat5 with POSITIVE product uses ceil(product/10), at0x92c0c–0x92c4e; zero/negative products skip that division. Sum the separately rounded contributions, not ceil(sum/10). No random draw occurs in this conversion. Each vector below is columns0..3; columns are the four classes in their usual order.

| Stat | Sword Knight | Shadow Hunter | Mechanic Launcher | Nature Shaman |
| --- | --- | --- | --- | --- |
| 4 attack | 5,1,3,0 | 2,4,1,0 | 2,4,0,2 | 2,1,0,5 |
| 5 defense | 6,0,8,0 | 4,0,6,0 | 5,0,7,0 | 4,0,6,0 |
| 7 evasion | 0,14,8,0 | 0,18,8,0 | 0,18,6,0 | 0,16,6,0 |
| 8 critical | 10,14,0,0 | 12,18,0,0 | 10,20,0,8 | 6,18,0,12 |
| 24 critical resistance | 0,12,0,5 | 0,18,0,6 | 0,18,0,8 | 0,8,0,10 |
| 6 hit contribution | 10,20,0,14 | 8,25,0,10 | 8,25,0,12 | 6,18,0,14 |
| 20 HP | 0,0,60,0 | 0,0,56,0 | 0,0,52,0 | 0,0,48,0 |
| 21 SP | 0,0,0,14 | 0,0,0,16 | 0,0,0,18 | 0,0,0,20 |
| 17 outgoing augmentation | 0,0,0,0 | 0,0,0,0 | 0,0,0,0 | 0,0,0,0 |
| 23 (semantic unresolved) | 0,0,0,0 | 0,0,0,0 | 0,0,0,0 | 0,0,0,0 |

`0x90b90` reads Balance row0x46+class (7500,8500,8500,8000). `0x9727e–0x97294` adds this to BASE stat6 through slot0x1757cc=IncStatBase. Pass this SAME baseline separately to `CombatStat::hit_rate`: percentage modifiers exclude it. Do not add the baseline twice. Stat9..12 and13..16 intrinsic getters are zero for all inspected player vtables (existing player evidence); starter weapons supply only bank0/stat4.

`ClearStat(true)` at0x47268 writes the XOR key into all38 entries of all FIVE 0x98-byte arrays, i.e. logical zero in modifier banks0..3 and base bank4. It is not raw zero memory. Fresh0x95fca calls it; recompute preserves base primary attributes and rebuilds derived fields/modifier banks. `0x971c6–0x97210` uses the bank overload to clear banks0..3 and the stat-category overload for derived entries. Follow primary equipment -> primary skills -> conversion -> secondary equipment -> secondary skills, then add default hit. Logical CombatStat banks start `[0;4]`; after starter equip only bank0/stat4 is [9,8,7,10] by class. Preserve it as a bank, not baked into base, for subsequent modifier changes.

Evaluated ordinary/no-skill starter totals (HP override and special HP mode absent):

| Class | Primary attributes | attack (base+bank0) | defense | hit (baseline) | evasion | crit | crit resist | HP/SP |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | 12,6,10,8 | 96+9=105 | 16 | 7852 (7500) | 164 | 204 | 112 | 600/112 |
| 1 | 10,12,6,8 | 74+8=82 | 8 | 8960 (8500) | 264 | 336 | 264 | 336/128 |
| 2 | 5,12,6,13 | 84+7=91 | 8 | 8996 (8500) | 252 | 394 | 320 | 312/234 |
| 3 | 6,5,10,15 | 92+10=102 | 9 | 8336 (8000) | 140 | 306 | 190 | 480/300 |

### Correction: the alleged selected-title gate is an equipped-set gate

Supersedes the interpretation in the earlier player report: `0x67298` does NOT read a persistent selected title. It scans table18 rows and calls0x67200, which loops ten EQUIPPED inventory indices at manager+0x2a10; for eligible nonempty items it compares signed item byte+5 to the candidate row and returns true only when the match count is EXACTLY THREE (`0x67284`). Item IDs0x388..0x38a and0x3a3..0x3ba are assigned comparison value-1. `0x67298` returns the first match or-1. With just the single verified equipped starter there cannot be three matches; `0x8ff7c–0x8ff82` therefore skips all five extra modifiers. This closes that specific fresh-set dependency without any title-reset assumption.

For future set support: table18 columns4+3*i,5+3*i,6+3*i are stat ID,value,slot respectively (`0x65d0c`,0x65ce4,0x65cbc). At0x8ffb0 slot2 is converted to slot0 with value*10 before0x8e66c. This special table-slot conversion must not be applied to ordinary equipped-item bank2 modifiers.

No-skill context is explicit: constructor initializes all22 skill records ID=-1/level0 (existing evidence). `0x90e70` additionally visits the first13 through virtual+0x13c=0x9681c; that routine skips ID<=-1 or level0 and updates skill state, not an unconditional player stat bonus. This does not prove later scripts never grant skills. No independent title modifier route or whole-profile reset was established; the specific earlier alleged title route is now disproven. HP override+0x4fc is explicitly zeroed by0x4055c/0x40592; later writes exist, so global HP mode+0x1130 and subsequent special overrides remain explicit unsupported-context gates.

### Mob initialization and exact ordinary inputs

Mob vtable addresspoint0x178794: +0x70=0x7c365, +0xc8=0x7bf41. `0x7c364` with initialization flag calls0x7c120. That routine computes effective level0x7b648, stores its LOW BYTE at+0x4cf (`0x7c14a`), calls recompute via+c8, then SetHP(maxHP) and FullSP(true), at0x7c190–0x7c1be. Recompute0x7bf40 first calls ClearStat(true), verified literal0x7c110 ->slot0x1752c0. Thus all four modifier banks are zero immediately after this ordinary recomputation. It then sets the following BASE stats; other base entries remain logical zero.

Let L be effective level returned by0x7b648, A=XlsChar[row][8], E=XlsChar[row][9]. Use the resolved mob row at object+0x18, not name matching. XlsChar column7 is u8 at record offset26, column8 u16 at27, column9 u8 at29; column1 at19 controls variant. HP/defense/hit/crit are computed, not additional guessed XlsChar columns.

| Base stat | Formula before the documented special branches | Store / source |
| --- | --- | --- |
| 4 attack | A then player-level scaling below | 0x7c032;0x7b40c |
| 5 defense | L+5+trunc(L²/10) | 0x7c044;0x7bf08 |
| 20 HP | L*Balance[0xb1]=280*L, then player-level scaling | 0x7c052;0x7bca4 |
| 21 SP | L*Balance[0xb2]=30*L | 0x7c06a;0x7bc74 |
| 6 hit | 8000+100*L | 0x7c082;0x7bc54 |
| 7 evasion | 100*L | 0x7c09a;virtual+0x1ec=0x7bc3c |
| 8 critical | Balance[0xb3]+50*L=1000+50*L | 0x7c0b0;0x7bbe8 |
| 24 critical resistance | same as critical | 0x7c0c2;0x7bc24 |
| 9+i element attack | 4*L if i==E, otherwise0 | 0x7c0ea;virtual+0x1f4=0x7bbbc |
| 13+i element resistance | 4*L if i==E, otherwise2*L | 0x7c0fe;virtual+0x1f8=0x7bb7c |

For i=0..3, E=255 matches none: elemental attacks zero, ALL four resistances2*L, not zero. Mob weapon-default-hit virtual+0x160 is relocated at0x1788f4 to0x3e4d8, which returns0. Stat17 and18 remain zero after this initializer; do not synthesize an intrinsic critical-damage bank when the crit pipeline separately uses Balance[0x82].

**Ordinary context:** selected record byte+0x68=0; not training map; object type !=5; no slave/parent contribution; not manager's special object tested by0x3ea58; variant column1 !=4; AI getter+0x178 not6 or12; ordinary HP mode/override. These are explicit branch predicates, not a claim that every creature on every fresh map qualifies.

Training check is now named and reproducible: slot0x1752c8=CMvMap::IsTrainingMap(int), code0x471d4; argument0 uses current map byte+4, table8 column1==6. It gates both alternate formulas and omission of player-level scaling. On a NON-training map, ordinary attack and HP are scaled even in mode0. `0x78be0` copies40 signed words from0x16dc30. For p=player runtime level, p>=51 returns100; otherwise index=floor((p-1)/5), use columns0/1 for ordinary attack/HP:

| Player levels | attack percent | HP percent |
| --- | --- | --- |
| 1–5 | 50 | 75 |
| 6–10 | 50 | 75 |
| 11–15 | 53 | 75 |
| 16–20 | 56 | 75 |
| 21–25 | 59 | 75 |
| 26–30 | 62 | 75 |
| 31–35 | 65 | 75 |
| 36–40 | 69 | 75 |
| 41–45 | 73 | 80 |
| 46–50 | 75 | 85 |
| 51+ | 100 | 100 |

Multiply then signed truncation /100 (`0x7b604–0x7b614`,0x7beac–0x7bebc), WITHOUT P's minimum-one rule. Columns2/3 for type5/its slaves are [60,62,64,66,68,70,72,74,75] with first60 repeated, and100 throughout; this audit does not enable their additional formulas.

Example conditional ordinary row1 Mukaka: col1=0,col7=1,col8=72,col9=255; at player level1 gives attack36, defense6, HP210, SP30, hit8100, evasion100, crit/resist1050, elemental attack[0;4], elemental resistance[2;4], banks all zero. Row5 Watering has the same four relevant fields and therefore same conditional totals. AI/special-object/map gates must still be checked before using either example for an actual spawn.

### Runtime level versus effective level and exclusions

`0x7b648` returns stored runtime u8+0x4cf immediately when >1. Otherwise it reads column7, with mode-dependent row adjustment only when byte68!=0 and0x88f38(row) true: variant4 subtracts1, others2. Training map or original-row column1==7 bypasses the following mode transform; mode0 returns field; mode1 returns55+trunc(30*field/55); mode>1 returns85+trunc(10*field/85). Signed division constants at0x7b758/0x7b75c are0x094f2095/0x60606061. Initialization writes the result to the runtime byte before subsequent stat helpers query it again. Do not independently reapply difficulty scaling on every helper call. Preserve both resolved row and stored runtime level; direct spawn overrides exist at0x8d3cc,0x8d536,0x8d6f0 after0x8d038 and require their own ordering audit.

Special cases outside the bounded ordinary implementation include type5 attack polynomial and extra HP/attack multipliers; training formulas; slave attack inheritance; variant4 attack P(A,B[0x150]) and HP P(HP,337) (337 is an IMMEDIATE, not a Balance lookup); AI6 HP40%, AI12 HP B[0x155]; special-object half-player-HP contribution. Mode1/nontraining/non-col1==7 attack uses P(A,120), HP P(HP,180); mode>1 uses200/500 before final player-level scaling. Preserve these exclusions rather than silently treating them as ordinary. Default initial runtime byte=1 is written by0x3fb9a; the complete factory-to-reset chain for every mob subclass has not been proved here.

### Bounded integration handoff, current gap and verification targets

At source inspection, `CombatStat`, hit/base/element/crit/final/receive and kill-EXP helpers exist in combat.rs; engine owns player resources/attributes, but no CombatStat provider or ordinary mob stat initializer feeds those pipelines. Engine reward rollover exists; scalar `damage_player(amount)` is not proof of the attack pipeline being wired. Concurrent engine edits were observed, so treat this as a snapshot, not ownership of those files.

1. Add an initialization provider for the verified context: class attributes, full PCStatUp map, separate starter bank0 and hit baseline; retain all38 base stats and four banks. Reuse existing resource aggregation and eligible-equipment lookup. Reject unsupported context/missing tables; no guessed scalar attack/defense defaults.
2. Add ordinary mob initialization taking resolved XlsChar row, stored runtime level/initialization phase, player runtime level, map-training predicate, mode byte and explicit special-case predicates. Apply player-level scaling with truncation, retain elementary resistances, then fill resources once. Unsupported cases need a surfaced unsupported result until recovered.
3. Feed hit/evasion/levels, attack spread inputs, defense, element fields, crit/resist and separate stat17/18 into the existing numerical combat stages in their recovered order; pass the same mob runtime/effective-level distinction into kill EXP. Preserve zero modifier banks as state that later effects can change.
4. Verify the four player rows above; defense per-attribute ceil boundaries; hit baseline excluded from percent scaling; mob row1 example; player-level5/6,10/11,40/41,50/51 scaling boundaries; E=255 versus0..3; runtime1 fallback versus>1 bypass; recompute does not refill, fresh spawn does. These are proposed tests for the code owner, not tests executed by this audit.

Remaining proof needed for a claim of entire first-visible-gameplay parity: fresh script skill grants, global HP-mode state, all factory/reset/level-override ordering and exact actual-map AI/special-object predicates. The initializer formulas and set-gate correction above are proven static inputs; those broader context claims remain unproven.


## Ordinary attack contact, frame gates and combo handoff — 2026-09-08

Read-only ARMv7/table/PZA audit; no engine, combat, movement or UIKit edits. Addresses below refer to `z3-armv7.thin`, reproducible with `disasm-thumb-range.py`. This section complements the numeric pipeline; it does not establish complete input buffering, every shape, or all mob subclasses.

### Player contact is an action-table frame event

Player contact routine `0x90290–0x903c8` calls virtual+0x1cc, then virtual+0x174 with check-only=false. The latter resolves to shared `0x42d14`, not a distance cooldown. Only an accepted gate proceeds to action/shape selection and target collection. The caller at `0x941bc–0x941d6` checks alive, calls0x94084, then0x90290; the complete main-loop/action callback binding remains outside this bounded trace.

The player loader addresspoint is0x179b54. Its virtual slots+4/+8/+0xc/+0x10 resolve respectively through0x8ecfc/0x8ece4/0x8eccc/0x90cfc to XlsPCAction columns1/2/3/4: three crash-frame fields and interval. Action=-1 resolves the current action through0x8ec98/0x8e4b4. Table getter0xba514 sign-extends type0 bytes: raw255 means -1, not frame255. The shared gate0x42d14 passes these fields to0x42bb4.

`0x42bb4` first rejects an indirect guard whose identity is not closed here, then requires armed latch actor+0x17d and update flag+0x22. Current zero-based frame f is0x87898, reading the cursor at actor+0x14; frame count N is0x878ac, reading animation+0x14. Let a,b,c be the three signed table fields individually clamped by signed min(field,N-1). For valid nonnegative frames and the -1 sentinel:

| Fields | Candidate contact frames | Terminal frame |
| --- | --- | --- |
| a=-1 | N-1 | N-1 |
| a present, b=c=-1 | a; also frame1 when a=0 | a |
| a present, b=-1, c present | inclusive a..c | c |
| a,b present, c=-1 | a or b | b |
| all present | a or b or c | c |

The frame0/frame1 alias is the exact low-bit branch at0x42c38–0x42c48 for normal table values, not a general early-frame tolerance. With check-only=false, reaching/passing the terminal frame clears+0x17d at0x42cb2 before interval filtering. For a candidate contact, if interval>1, f!=a, and signed previous accepted frame+0x6be>=0, require max(0,f-previous)%interval==0 unless0x878d8 permits the exceptional completion-related branch. The full meaning of0x878d8 remains unclosed; do not replace it with an assumed timer. Acceptance writes max(0,f) as a byte to+0x6be at0x42cfc.

Action commit sets+0x22 at0x8874c. Object update clears+0x22/+0x23 at0x877c4–0x877d2. Character animation update captures the prior frame, advances via0xcad34, and can skip setting+0x22 when a multi-frame animation remains on the same frame (`0x4421e–0x44258`). Thus a displayed PZA frame held across renders is not permission to apply contact on every render. Attack arming writes+0x17d in0x3c24c/0x3c258; cancellation clears it in0x3c294/0x3c2b0. Preserve action-state arming rather than making any animation automatically damaging.

Retail XlsPCAction is a 64-row,15-column GXL with16-byte records; column6 is signed halfword, the other columns signed bytes. The first ordinary action is2, PZA direction record index action*4+direction (0=N,1=E,2=S,3=W). Direct inspection of pc/000.pza through003.pza gives:

| Class | Action-table row | crash1/2/3; interval | Shape; target mode | PZA frame count; contact indexes |
| --- | --- | --- | --- | --- |
| 0 Sword Knight | 0 | 3,-1,-1;1 | 74;0 | 5;3 |
| 1 | 16 | 2,5,-1;1 | 46;1 | 9;2,5 |
| 2 | 32 | 4,6,-1;1 | 77;1 | 11;4,6 |
| 3 | 48 | 5,-1,-1;1 | 77;1 | 10;5 |

These first-action records match across all four directions. Their PZA entry flag bytes are all0. PZA entries contain image u16, hold byte, signed dx/dy and flag; the contact indexes above come from XlsPCAction, not an invented PZA damage bit. Class0 holds are[2,1,1,1,2]; class1 eight1 then2; class2 eleven1; class3 nine1 then2. No millisecond conversion is asserted here.

### Shape, facing, target filtering and repeat scope

After frame acceptance,0x902b6 reads comboByte player+0xce0 and0x8ebd0 resolves its action. Virtual+0x1e8=0x90c88 reads XlsPCAction column6 and adds aggregated stat26 through0x3f838. Virtual+0xb4=0x90bf0 ->0x8ec5c reads column7, the target-selection mode, NOT a radius. Call0x3ced4 takes attacker, shape code, target mode, facing byte+0x44, and maxTargets=0.

`0x3cdb4` obtains footprint width/height through virtual+0x88/+0x8c and cell coordinates+0x2a/+0x2b. It records left=(width-1)>>1, right=width>>1, up=(height-1)>>1, down=height>>1. Shapes above2 dispatch to0x3c6ec. For the verified rectangle family54..126,0x3d334 computes base=9*(floor((shape-9)/9)+1);0x3bbc4 gives longitudinal length=shape-base+1;0x3c434 gives transverse width=floor((base-54)/9)+1. These are cell dimensions, not pixels or Euclidean distance.

For shape74, base72, transverse=3 and longitudinal=3. Shape75 is3x4;77 is3x6;78 is3x7;79 is3x8. These examples assume stat26=0. At0x3c4a8–0x3c586, let T=transverse, R=longitudinal, and (x,y) be actor cell:

| Facing | Rectangle top-left | Rectangle width,height |
| --- | --- | --- |
| N=0 | x-left-floor((T-1)/2), y-up-R | T+footprintWidth-1, R |
| E=1 | x+right+1, y-up-floor((T-1)/2) | R, T+footprintHeight-1 |
| S=2 | x-left-floor((T-1)/2), y+down+1 | T+footprintWidth-1, R |
| W=3 | x-left-R, y-up-floor((T-1)/2) | R, T+footprintHeight-1 |

Consequently a one-cell Sword Knight's first attack examines a3x3 rectangle immediately ahead, excluding its own row/column along the forward axis. Do not apply this rectangle recipe to shape46: its base45 family additionally filters lateral versus forward offsets at0x3c8c4. That family needs its complete origin/filter contract retained before class1 contact can be claimed exact.

Enumeration at0x3c976–0x3c9b0 is y outer, x inner.0x3c0e4 resolves map occupants through0x88e64 and feeds0x3bfbc. The latter rejects null, rejects different signed runtime-layer byte+5 except shape6, checks alive via virtual+0x28, and calls attacker virtual+0xb0 with target mode. Additional special-object branches exist. The semantic identity of that eligibility predicate is not closed here; do not treat all NPCs as enemies.

Every call to0x3ced4 clears50 target pointers (0xc8 bytes) at attacker+0x6c.0x3bba4 ->0x3bb44 deduplicates exact target pointers before0x3bb94 appends them. This proves once per target PER CONTACT SCAN, including actors occupying multiple cells. It does not prove once per whole attack: later accepted crash frames can collect that target again. Modes1/3 default to one target at0x3ce84–0x3cea0 and use0x3cd64 then0x3cce0 preference/fallback when multiple candidates exist. Their exact preference ordering remains unresolved; do not substitute first enumerated candidate. Mode0 first Sword Knight contact does not impose that default one-target limit.

Player iteration0x90300 onward rechecks nonnull/alive. If comboByte==0 it repairs it to1 at0x90314. It calls outgoing virtual+0x16c=0x901f0 with scale=-1 and an initially-zero critical flag, then application virtual+0x170=0x41870 at0x9034c. Preserve resulting target order and explicit RNG consumption through the existing numeric helpers. Later result/bookkeeping calls occur at0x903a8 and0x3be74; the contact scan alone is not the entire attack transaction.

### Combo ordinal is committed action state

DoAttack0x967b4 invokes player virtual+0x188=0x92234. That routine checks virtual+0x1b4=0x91ff0 and final-combo virtual+0xe8=0x978c0, with a reset branch writing+0xce0=0 at0x92272. An additional imported/basic-action predicate participates; complete input acceptance/buffering is not yet established.

It computes prospective ordinal=comboByte+1 at0x922b0, resolves target/facing through0x8f26c ->0x3d084, maps ordinal to action through0x8ebd0, and commits via0x8ebf8 ->virtual+0x50=0x886a4. Only then0x922e2–0x922ec increments comboByte once and0x3e970 applies direction/reset bookkeeping. A no-target result can reject object type1 while type0 player may still proceed. No-target attacks are therefore not generally forbidden.

Final-combo0x978c0 compares comboByte against PCNew column1, class values[5,6,5,5]. PCNew column2=[2,2,2,1]; let d=column1-column2. Row offset for ordinal<=d is max(0,min(d,ordinal-1)); otherwise ordinal+3-d, plus16*class. The ordinary committed sequences are:

| Class | Ordinals | XlsPCAction row offsets | Action IDs |
| --- | --- | --- | --- |
| 0 | 1..5 | 0,1,2,4,5 | 2,6,7,9,10 |
| 1 | 1..6 | 0,1,2,3,4,5 | 2,6,7,8,9,10 |
| 2 | 1..5 | 0,1,2,4,5 | 2,6,7,9,10 |
| 3 | 1..5 | 0,1,2,3,4 | 2,6,7,8,9 |

Numeric combo scaling indexes Balance[49+6*class+current comboByte]; first committed attack uses1, not0.0x92124–0x92164 has a further latch/mode/predicate-dependent reset. Field+0xda0 and cooldown+0xc9a are distinct state, not substitutes for comboByte. Do not increment combo once per victim/contact frame, or reset it using an arbitrary fixed cooldown.

### Bounded mob basic-contact path

Combatant mob routine0x79a60 uses shared virtual+0x174=0x42d14 with check-only=false. Mob virtual+0x1cc=0x798ac reads XlsChar column10 for row object+0x18 and adds stat26. Its ordinary collection calls0x3ced4 with target mode1, current facing, maxTargets0; thus the single-target preference above matters. A preexisting target can take0x44848's alternate path before collection, including+0x17c/skill-related state; that branch is not generalized here.

The accepted live target proceeds through0x4390c with scale100, element, critical, final outgoing and receive/application stages. Default CMvCharTableLoaderImp crash getters0x470a0/0x470a8/0x470b0 return-1 and interval0x470b8 returns1. The concrete mob embedded-loader override has NOT been resolved, so these defaults do not prove every mob hits on its last frame. Neutral map NPCs are not proven to run CMvMob's attack path.

### Minimum integration policy and remaining proof

1. Drive contact from committed action and actual animation-frame updates; carry an explicit armed latch, terminal handling and interval state. Use signed XlsPCAction crash fields and PZA frame count. Start the class0 action2 scan on frame3, not button-down or each render.
2. Compute shape from table column6 plus stat26, footprint and facing; use original cell occupancy, layer/alive/eligibility checks. The shape74 rectangle above is sufficient only for that bounded family/context. Preserve per-scan identity dedup and enumeration order; later accepted contact frames may hit again.
3. Feed each accepted target into the existing numeric pipeline in order, with current committed comboByte, explicit stat/modifier providers and RNG. Keep resource/death/EXP application in the transaction owner. No guessed stats, hitbox radius, cooldown or collision pixels are needed or justified.
4. Before enabling all classes/mobs, close action acceptance/reset and callback scheduling, the indirect gate in0x42bb4,0x878d8 interval exception, target eligibility and preferred-single-target selection, shape46/nonrectangle filters, and concrete mob crash-loader overrides. These are required runtime inputs/branches, not proven defaults.

Suggested parent verification: no damage before class0 frame3; one scan despite held render frames; same multi-cell target once within a scan; two accepted class1/class2 contact frames can revisit a target; all four shape74 orientations and larger footprints; combo advances once on action commit and feeds ordinal1 on first attack; cancellation disarms; terminal frame disarms even if interval rejects. This audit executed disassembly/table inspections only, not code tests or live gameplay verification.

### Parent attack contact latch implementation (2026-09-08)

`animation_player::AttackContactLatch` now implements the bounded42bb4 gate with explicit frame-updated, indirect-guard, interval-exception and check-only inputs. Parent redecoded42bb4..42d14: check-only bypasses terminal disarm but still writes previous accepted frame at42cfc; tests preserve that behavior. Signed crash values<-1 and invalid frame counts remain unsupported rather than silently normalized. Arming/cancellation remain explicit caller actions. Four focused tests pass in `/tmp/z3-contact-latch-tests.log`, including actual PCAction/PC000..003PZA firstattack frames for every facing. This does not yet connect damage to the native renderer or prove unresolved action/target policy.

## Actual map002/map004 spawn context handoff — 2026-09-08

Read-only follow-up after provider review. Fresh Thumb decoding and retail asset reads; no code edits, tests, builds or device actions. Current engine source is a concurrent-work snapshot. This section narrows the previous ordinary-context gates; it does not authorize silently defaulting unavailable session state.

### Concrete placement and factory provenance

Decompressed map/002.zt1 and map/004.zt1 (zlib after8-byte header) using the existing MapNavigationMap format:24-byte header, metadata_count*10, then per section8-byte counts +width*height*2 cells +19-byte records +20-byte character records. Character kind is LE u32 at+6; XlsChar row is LE u16 at+14. Both maps have3 sections. All following monsters are in section1, category0, initially-hidden byte+19=0, and direction byte+2=2:

- Map002 Mukaka row1: cells(20,21),(29,28),(11,21),(4,13). Other monsters here are Mukuku row2 at(30,22),(17,27),(3,23); do not assign row1 to every monster on the map.
- Map004 Watering row5: cells(38,11),(9,9),(14,23),(36,22),(40,32),(9,32),(6,46),(41,46),(24,34).
- Example raw map002 record: `0100020014150000000000000000010000000000`; map004: `02000200260b0000000000000000050000000000`.

Original section loader0x6ece4–0x6ed06 copies each20-byte record and calls0x8d038. At0x8d058–0x8d070 the factory decodes row+14 and kind+6. Kind0 reads XlsChar column1 at0x8d082–0x8d09e: values5 or6 choose descriptor type5 at0x8d296; other values choose descriptor type4 at0x8d250. Row1 column1=0, row2=1, row5=0, so all named placements take TYPE4. Do not equate map category0 with original object type0.

In mode byte68==0 the variant row remap at0x8d0ba–0x8d120 is skipped, retaining rows1/2/5. Factory0x8bcec dispatches descriptor type4 via0x8bd60 to0x8be54, zero-allocates0x720 bytes and constructs0x797b8(row) ->0x796f4. At0x7972c it supplies type4 to the base constructor0x4135c;0x41520–0x41526 stores that type in object+4. Base object0x88058–0x8805a stores the supplied row at+0x18. The mob vtable installed at0x7973c–0x79742 is addresspoint0x178794. Factory0x8c33a–0x8c350 calls its virtual+70 with initialize=true ->0x7c364 ->0x7c120 ->stat recompute. This closes actual ordinary map-placement construction, rather than inferring a class from sprite/name.

### AI getter +0x178 is now concrete

Vtable0x178794+0x178 points to0x79e24. It reads signed override word mob+0x6b4; when -1 it calls0x78d98 with row argument-1, which resolves object+0x18 and reads XlsChar COLUMN23 (decimal23=0x17), u8 at record byte46. If the resolved AI value is15, getter returns15 only when signed halfword mob+0x40==5; otherwise it returns2. Other values return unchanged.

Fresh base constructor0x4135c calls0x4055c at0x41494. The latter sets r8=-1 at0x4056e and stores it into+0x6b4 at0x405c2, proving the initial override is absent. Thus:

| Placement | XlsChar row | variant col1 | AI col23 / initial getter | object type | table level |
| --- | --- | --- | --- | --- | --- |
| Map002 Mukaka | 1 | 0 | 0 | 4 | 1 |
| Map002 Mukuku | 2 | 1 | 0 | 4 | 1 |
| Map004 Watering | 5 | 0 | 2 | 4 | 1 |

AI0 for Watering would be wrong even though both0 and2 happen to pass the current HP/EXP exclusions. Later writes exist:0x7abb6 sets override1 on a receive path,0x7a21e conditionally writes another override. Initial getter values are not immutable lifetime AI state. Variants are likewise data-derived, not a synonym for object type or map category.

### Slave, training and special-object gates

- **Slave=false at ordinary construction:**0x7975e calls0x78acc, which stores0 at+0x1bc (0x78ade). Relocation0x1787d0 resolves virtual+3c to0x3e498, which tests that pointer for nonzero. Setter0x3e470 can subsequently install a parent and recompute stats; ordinary placement creation above does not use it. Native ordinary map placements have no parent association, so the explicit supported construction path can represent this proven null state. This does not cover scripted summons or later attachment.
- **Training=false for both maps:**0x471d4(IsTrainingMap) uses current map ID when argument0, reads table8/XlsMap column1 and tests==6. Retail map2 column1=1, map4=2. The provider must keep its NON-training player-level scaling. These map-type fields are distinct from raw map layer counts and native actor.runtime_layer.
- **HP override=0 at construction:**0x40592 stores0 to+0x4fc. Future override writes and global HP mode remain separate state. Fresh base runtime level1 is written at0x3fb9a through constructor call0x4148e; mob initializer then resolves/stores level1 for these rows. No extra level override is present in these raw map records/factory path.
- **Special object is script state, not an XlsChar flag:**0x3ea58 resolves import0x1750fc, identified by `otool -Iv` as `CGsSingleton<CMvGameScriptMgr>::ms_pSingleton`, and compares GameScriptMgr+0x44 to the actor pointer. Do NOT cite character-manager counter clearing0x899f4 as clearing this pointer; these are different managers.
- GameScriptMgr construction stores0 at+0x44 at0x504e0. Handler0x4ff64 resolves its operand through0x4fe40/0x4d704 and stores the resulting actor pointer into GameScriptMgr+0x44 at0x4ff84. Registration0x4de94–0x4dea2 resolves handler pointer0x4ff65 and stores it at table offset0x240, stride8 => **opcode72**. Existing native opcode72 label `set_quest_phase` is misleading; no script code was edited. Cleanup0x50120–0x5014c acts on and clears this designation.

Read the complete command streams (count/opcode/operand-count/value pairs) for map/001_001 and quest/001_S,001_E,002_S,002_E,004_S,004_E: none contains opcode72. Retail script/map has no002_001/002_002/004_001/004_002 files; ordinary loader0x6c340 tries suffix2 then1. This is bounded negative evidence for those files, not an exhaustive proof of every quest/call dispatch preceding a room load. For a fresh GameScriptMgr with no executed designation handler, special_object=false is proven. A placement alone, or an arbitrary Continue/map revisit, cannot establish it. The complete selected quest-dispatch history still needs auditing or explicit state tracking before claiming universal first-visible-frame absence.

### What current native ordinary placement actually determines

At this inspection, engine::install_map builds NpcPlacementState directly from records_20, retaining category, table_id, source_layer, visibility, position, direction and height. It does not yet build original mob objects or track AI overrides, parent pointers, script special-object identity, original difficulty byte68 or global HP-mode+0x1130. load_monster_movement_table parses XlsChar but retains only column5 movement tiers. Therefore:

1. **Already determined by native model:** actual map ID, category0 placement provenance, exact row1/2/5, position and initial visibility. With the now-proven ordinary factory mapping and loaded XlsChar, object_type4, variant0/1, initial AI0/2 and level1 are derivable, not guesses. Preserve row2 Mukuku distinctly.
2. **Proven construction defaults that integration can explicitly represent:** no AI override, no slave parent, HP override0, zero modifier banks, initialized full HP/SP. Limit them to ordinary map-record fresh construction; do not apply to unknown script-created actors, restore paths or arbitrary recomputation.
3. **Data needed but no further formula RE for these maps:** XlsChar col1/7/8/9/23; XlsMap col1; Balance rows already documented; current player level. Table loading must retain these fields rather than reusing movement-tier arrays as combat metadata.
4. **Session gates requiring state/provenance:** normal-mode byte68==0, global HP mode inactive, and no GameScriptMgr designated special actor. The existing player ordinary-context label is a native supported-subset declaration, not independent binary proof of those global states. Restrict initialization to an explicitly established normal-newgame session, or surface unsupported/unresolved context. Do not fill false just because a field is absent from NpcPlacementState.

Concrete handoff for a verified normal-newgame/non-special session: map002 row1 uses ai_type0, object_type4, variant0; map004 row5 uses ai_type2, object_type4, variant0; both training=false, slave=false, hp_override0, runtime/effective level1. With player level1 both have attack36, defense6, HP210, SP30, hit8100, evasion100, critical/resistance1050, element attacks0 and element resistances2. AI difference must still be retained for later behavior. Remaining global/session predicates above are conditions on this result, not silently recovered constants. No additional code is needed from this worker before parent review.


## Attack acceptance, callback scheduling and completion closure — 2026-09-08

Read-only follow-up; only this evidence append changed. Supersedes any implication above that0x967b4 by itself proves human input scheduling, or that the completion helper returns false when animation state is absent.

### Update order and separate latches

Player vtable addresspoint0x178f10: +0xc=0x968ac (update), +0xfc=0x941bc (basic contact), +0x98=0x3c24c (arm), +0x9c=0x3c294 (cancel basic), +0x15c=0x92124 (attack result), +0x188=0x92234 (attack request), +0x1b4=0x91ff0 (acceptance). Slot+8=0x94fb8 is RESET, not the gameplay update callback; it clears comboByte and other player state. Do not invoke that reset constructor path to finish an attack.

Player update0x968ac calls character update0x441d0 FIRST at0x968b4. Character update restores/advances animation (`0xcae44`,0xcad34), derives update flag+0x22 at0x4421e–0x4425e, runs status processing0x43a50, then handles movement/attack. Movement-active+0x179 takes priority at0x442ca. Otherwise, if basic-active+0x17a!=0, it invokes virtual+0xfc at0x442f4 ->0x941bc -> alive check ->0x94084 special-effect attempt ->0x90290 contact. AFTER that callback it calls0x877dc(false); if true, virtual+0x9c cancels at0x44306–0x4430e. Skill-active+0x17b has its own alternate callback and cancel slots. Preserve this ordering: the final accepted contact is evaluated before completion cancellation. Existing pause/status/delay branches can bypass this section; this is the ordinary unpaused, nonmoving attack branch, not an unconditional render callback.

Arm0x3c24c sets both+0x17a and+0x17d to1. The crash-frame gate can clear only+0x17d at its terminal frame, leaving+0x17a active for animation recovery. Cancel0x3c294 clears+0x17a,+0x17d, target count+0x178 and byte+0x57, and sets shape+0x164=-1. It does NOT clear comboByte. Skill cancel0x3c2b0 instead clears+0x17b,+0x17d,+0x178,+0x56 and sets shape=-1. A timer standing in for both attack-active and contact-armed loses this distinction.

### Exact completion predicates

`0x877dc(false)` returns true when either object enable byte+0x21 or+0x20 is zero, action+0x40==-1, animation virtual+0x60 is absent, animation+8 state pointer is absent, or byte[state+2] has bit0x04. Otherwise it returns false. The true argument also permits the state-byte-zero case through0x87824–0x8782e; ordinary basic completion passes false. This is animation STATE completion, not merely cursor==lastFrame.

`0x87848` returns state byte+2 bit0 (with the same absent/disabled fallbacks returning true). `0x878d8` returns true on those disabled/missing-action/missing-animation fallbacks; otherwise it calls the resolved GetPzxMgr import at slot0x175224. If that is absent it returns true; if present it compares frame==frameCount-1. This closes the crash interval exception's local test. In particular, the previous shorthand “no animation false” was wrong: the fallback at0x87918 explicitly returns1.

### Acceptance and first increment

`0x92234` first requires player acceptance0x91ff0. Its shared prerequisite0x42fbc rejects basic-active+0x17a, dead actors, flags+0x1c0 bit2, IsDoNotAttackStatus, movement-active+0x179, and actions3/4. Actions0/1 are immediately eligible after those checks. Other actions require status0x2a OR0x877dc(false). Thus ordinary active attacks cannot restart just because their contact latch was cleared.

Player0x91ff0 additionally rejects GetLiftObject (virtual+0xdc, relocation0x178fec), a ladder attribute, word+0x6c8!=0, and—when pointer+0x980 is nonnull—IsFinalComboRange(comboByte). Ladder check calls GetMapAttrib(-1,-1,-1,true), then IS_LADDER_ATTR (slots0x17529c/0x175288). Keep+0x6c8 and+0x980 as explicit context inputs until their lifecycle is independently integrated.

The formerly anonymous guard at0x42bd2 and shared acceptance0x42fe2 resolves to IsDoNotAttackStatus, slot0x1752d4, function0x473bc. It tests status3 for non-type0 actors, then statuses4,0,0x23,0x20,0x21. Type0 player skips status3 in this helper. Do not substitute a generic “any status blocks attack” rule.

On accepted request,0x92234 resets comboByte to0 when IsFinalCombo (0x978c0: combo>=PCNew col1), OR when IsDoNotMoveStatus AND IsLastBasicCombo(combo) (imports0x175238/0x1757c8). IsLastBasicCombo0x975c0 means EXACT equality to d=PCNew col1-col2. IsFinalComboRange0x975ec means combo>d, not equality. For four classes d=[3,4,3,4]. Additional type1 reset side effects are not part of ordinary human type0 initialization.

Then prospective ordinal=combo+1; resolve action/target/facing0x8f26c and0x8ebd0; type1 may reject no target, type0 does not use that rejection.0x8ebf8 calls action commit0x886a4 with action,direction and all three boolean arguments zero.0x922e2 increments comboByte exactly once AFTER that call, without inspecting its return.0x3e970 subsequently reevaluates virtual+0x1b4: it arms only when that predicate is now FALSE, writes direction+0x180, invokes arm+0x98 and clears previous-contact-frame+0x6be to0. This inverted post-commit check is intentional in the binary: the newly selected unfinished attack animation is no longer an eligible idle action. First successful ordinary request therefore reaches combo1 before its contact callback; do not increment from0 at first damage except for the existing0x90314 defensive repair.

Action commit0x886a4 itself is not an unconditional restart. It compares requested action/direction with current. With force=false, if unchanged, its early-return path is controlled by0x878d8,0x877dc and0x87848 (`0x886f4–0x88722`); changed action/direction proceeds to store current/previous action and direction and set+0x22 (`0x88724–0x8874e`). Keep action acceptance and actual animation replacement separate; a bool returned by the outer request is the final arm result, not proof that no intermediate state changed.

### Result reset versus completion; input boundary

Attack-result virtual+0x15c=0x92124 is called by0x90290 after contact iteration. If contact-armed+0x17d is still set it does not perform the following reset. Once disarmed, result mode0 clears comboByte ONLY when IsLastBasicCombo(combo) is true (`0x92152–0x92164`). Modes1/2 follow their own feedback paths and do not take this combo-zero store. Therefore an unsuccessful terminal BASIC-stage contact can reset at the basic/final boundary, while animation completion cancellation alone preserves combo. Map/UI button release is not proven to clear combo.

Correction to the earlier caller label:0x967b4 lies inside0x964dc, which is vtable+0x100 (AI branch), not a demonstrated touch-input handler. That routine can set pending byte+0xce1 when selector+0xda0==1 and basic-active (`0x9676c–0x9677c`). Its target search, selectors and cooldown+0xc9a must not be transplanted as human button buffering without tracing the actual control dispatcher. Human press/held/release delivery and the consumer of+0xce1 remain outside the closed portion. The action request0x92234 and per-update contact/completion policy above are independently proven.

### Encountered target eligibility

Player target predicate virtual+0xb0=0x42330. It requires attacker alive, attacker group word+0x5c!=3, target nonnull/alive, signed target type+4 in0..5 excluding2/3. The ordinary global-mode-zero path rejects target flags+0x1c0 bit1 combined with row+0x18==0xc2, target statuses0x1b/0x1c, IsSafeZone (import0x17524c), and target group3. For target modes0/1 it additionally rejects target flags bit0x80 and target byte+0x56!=0, then requires target group!=attacker group. Modes>1 instead require same group; mode4 excludes self. Layer matching remains the separate collector gate from the preceding section. Nonzero global+0x1130 has a special type4/non-slave early-accept branch; do not apply the ordinary filter universally. No neutral-NPC-by-name eligibility heuristic is justified.

### Code-ready ordinary transition policy

Maintain committed action/direction, animation cursor AND animation state flags, combo ordinal, basic-active, contact-armed and prior accepted contact frame as separate state. Keep explicit status, lift, ladder and special-pointer guards.

1. On a delivered attack request, evaluate0x91ff0/0x42fbc. If rejected there, do not start an animation or change combo. Do not accept another request while basic-active.
2. Apply the two source reset predicates; resolve ordinal+1/action/facing; perform action commit under its same-action restart rules; increment combo once; perform post-commit arm check and initialize the contact state as above.
3. On simulation animation updates, derive+0x22 eligibility; run the ordinary basic callback while basic-active. The frame gate alone decides whether to scan and run numeric damage. Apply its terminal-latch change before the result callback; honor mode0/basic-boundary combo reset.
4. After contact callback, test animation completion state bit0x04 through0x877dc(false). Cancel basic-active/contact-armed and cached attack-shape/count state; retain combo unless a separate proven reset fired. On explicit cancellation use the same cancel semantics, not player Reset.
5. A later delivered request can select the next ordinal once acceptance succeeds. Do not synthesize a fixed attack_timer, timeout-based combo reset, held-button queue, or human buffering semantics from the AI selector path. Parent can connect the proven request/update policy now while keeping human input delivery as a separately labeled remaining integration boundary.

Verification targets: completion bit versus merely last cursor; contact before completion cancellation; contact disarmed while recovery remains active; rejected early request unchanged; first ordinal1; successful/basic-boundary versus mode0 terminal result reset; final ordinal wrap; cancel preserves combo; status/lift/ladder rejection; group-based target filtering. No code edits or tests were executed for this RE-only append.

## Opcode72 manager identity, cleanup triggers, and host integration boundary (2026-09-08)

Independent Thumb recheck: designation is a resolved actor POINTER in singleton GameScriptMgr+44, not script-local+44, an NPC table row, or a selector to resolve again later. Handler4ff64 reads its OWN operand at4ff6e, calls4fe40 then4d704, and unconditionally writes the result at4ff84. Opcode27's current actor is not its input. Constructor504e0 initializesNULL. Re-designation overwrites the old pointer without calling5011c or deleting the previous actor.

Resolution4fe40: operand0 builds the current player object's packed identity from actor bytes+4/+5 and halfword+6. Nonzero operands call4d5d4 with group-count1: signed operands>=1000 pass through; smaller values add the first placement-group descriptor's+8 base. The result is packed as low16=ff03, high16=resolvedID. Consequently -1 is NOT a proven clear-designation sentinel; it participates in this signed group-relative conversion. 4d704 resolves the packed identity through8a7b4. Its own packed-identity -1/current-actor and10000/null branches must not be confused with opcode72's raw operand, which already passed4fe40. 8a7b4 handles wildcard groupff by searching groups0,1,2 in order through88b4c; it returns the first matching signed identity halfword+6 and accepted type. Type selector3 accepts actual kinds3..5 through88af4..88b30. Exhaustion88b92 returnsNULL. Thus failed lookup MUST replace a previous designation withNone, not retain it and not store Some(unresolved_selector). The current ScriptPlayer accessor is only the last executed logical operand; authoritative validity and identity require the future host resolver.

Script lifetime is distinct from designation lifetime. Common loader4f760 allocates/initializes a new0x50-byte script and appends it to manager+4 at4f81a..4f81e, without resetting manager+44. Map-script loader4f904 calls that same loader and adjusts suppression+2c only. Completion50d58..50d94 removes/destroys the finished script and resumes the outer stack entry; it does not restore an older designation. Bulk script cleanup4fb30 destroys entries and clears count+0c, with no+44 store or5011c call. End therefore does not clear designation; nested entry/return, native player replacement, or group-selection changes alone do not rebind or restore it. A child designation overwrites the one shared manager value.

Direct-call scan of executable __text found5011c callers50302,50414,504f6,78fdc; indirect calls are not excluded by this scan. Constructor504f6 invokes the cleanup after initializing+44=NULL. Handler50448 is registered as opcode71 in the existing dispatch table and calls5032c with its operand. The switch at50346..50354 has cases input-1->50412(cleanup),0->503aa,1->50358,2->503f8; only -1 directly invokes5011c. This independently exposes another misleading native label: opcode71 is currently branch_quest_state, while this original handler controls the designated-actor mode. No opcode71 code change was made during this audit.

Other cleanup triggers: actor-dependent routine50190 reaches50302 only through its fallback lookup9a4d8(category7, derived actor row)>0 at502de..502f2, after starting that script through4f9cc. The earlier category3/8 paths have distinct branches and do not universally clean up. Actor callback78f90 requires manager+3c==1, exact pointer equality manager+44==actor, a successful4d480 check using actor bytes+2a/+2b, and a nonzero9a4d8(category9,row1) result. It starts the selected script at78fd6 and then calls5011c at78fdc. The semantic meaning of4d480 is not relabeled as death/map exit without further trace.

Cleanup5011c is destructive actor cleanup, not merely clearing a flag: when designated,5012e calls8b84c to remove kinds8/13/14 whose+5c equals that pointer;50132..50146 packs the designated actor identity and calls8b08c with remove/delete=true. That routine finds the exact packed identity and calls88f14, which invokes the object's virtual destructor through88ba0 before removing its list entry. Only afterward5014c sets manager+44=NULL. Cleanup additionally resets manager+40/+42,+3c and related presentation resources. Do not implement this full operation by blindly deleting whichever new-map actor happens to match an old selector.

Map boundary evidence and remaining limit: world map-script entry6c340->4f904 does not itself prove a designation reset. Gameplay teardown52af2 calls actor-manager899f4(0,1), then52b04 bulk script cleanup4fb30; neither observed call site invokes5011c. Actor cleanup899f4->89820 selectively retains actor-manager+8/+10 when its retain flag permits and otherwise invokes object destruction, while clearing/rebuilding the group lists. No universal original map-transition+44 reset has been established by these ranges; destructor-side notification and every map-transition route remain unclosed. It would be incorrect to report either unconditional original map-clear semantics or safe persistence of a raw selector into newly populated groups as proven.

Proposed host contract, NOT IMPLEMENTED: keep one engine/session-owned Option<ActorHandle> shared by all script players; resolve each opcode72 synchronously in the current group/map context and overwrite with the resolved live handle orNone. Retain its raw operand only for diagnostics. Use generation-bearing identity so despawn/map reconstruction invalidates the old actor without rebinding to another actor with the same selector/table row. Preserve designation across script replacement/nested return/End while the SAME actor remains alive; actual actor removal invalidates the handle. Carry a player designation across a map only if that player instance survives the native lifecycle. Wire the proven explicit cleanup triggers separately, performing removal of the designated instance/attachments before clearing. Current ScriptPlayer::clear_special_actor_designation only clears its operand snapshot and is not a substitute for original5011c. Do not poll a replacement player's defaultNone to erase manager state, or replay its stale snapshot after map load. Implementing native generation invalidation is a safe identity contract, not a claim that original code contains a matching generation counter. No source/runtime edits or tests were performed for this append.


## Human attack button routing and one-slot buffer — 2026-09-08

Read-only closure of the visible UIKit attack-button path. Reused the existing DPad/event-finalization evidence in `animation-direction-20260907.md`, then directly verified controller setup, attack handler, player key consumer and pending-bit consumer. Only this evidence document was appended; no engine/UI/code changes.

### Visible button is a TouchDown pulse, not a held-repeat key

Gameplay loadAll0x4670 resolves selector `touchedBtnAttack` via0x47aa ->selector reference0x196b08 ->string0x1462cb, storing it at stack+0x8c. At0x4994 it resolves `addTarget:action:forControlEvents:` via0x196af0.0x4996 places event mask1 on the stack and0x49a0 loads that attack selector;0x49a4 registers the action. Mask1 is TouchDown. The same button registers `restoreDpadKey` (selector ref0x196aec ->string0x1462dc) for masks0x40,0x80,0x100 at0x49bc–0x49ec: touch-up inside, touch-up outside and cancellation. No TouchDownRepeat registration or hold-repeat timer appears in this button setup.

Attack handler0x3eac changes the button artwork, then emits EXACTLY ba704(2,-5,0) at0x3ee0 followed by ba704(3,-5,0) at0x3eea. Thus physical TouchDown delivers a logical press AND release pulse; physical hold is not logical key16 held across updates. Up/outside/cancel restores visuals and, if DPad.getCurrentKey is nonzero, reexecutes the held D-pad sector (`0x3be8–0x3c54`, getCurrentKey selector0x196ac4 and execHitRegion0x196ac0). Do not issue another attack on physical release.

Event2 routes through app virtual+0x18=0x3a290 ->0x3a1e8 ->0xaf444. Raw-5 normalizes to16 through0xaf1f0/0xaf270. Event3 routes through app virtual+0x1c=0x3a510 ->0xaf410(clear=false). Because the immediately preceding press sets input+0x25, release sets deferred latch+0x26 rather than erasing the key. App update order is KeyProc, Update, transition, then input finalization0xaf3b8 at0x3a946. This guarantees an accepted pulse can be observed for one update even though press and release arrive together. Multiple taps before a simulation update share the input state; this is not a counted tap queue.

Input0xaf444 writes raw key+8, normalized current key+0xc, press state1 through0xaee68, timestamps and fresh-press flag. Player consumes the normalized CURRENT KEY rather than testing state==new-press. For attack, player additionally force-clears the key through0xaf410(true) at0x94d26 after dispatch. Generic callers which keep raw-5 logically held are therefore not equivalent to the visible UIKit button, and must not be used to infer auto-repeat behavior. The separate0x52764–0x52774 synthesized raw-5 path is guarded by GameUI dialogue actor/name+0x28/+0x30 (singleton0x17513c), not a held-attack field.

### Human player consumer, distinct from AI

Player update0x968ac runs character animation/contact/completion first. Near its end, ordinary type0 idle handling at0x96ab6–0x96ae8 invokes0x3e908 when animation is complete (or a lift object exists) AND basic-active, skill-active and movement-active are all clear.0x3e908 dispatches player virtual+0x74=0x931f8. Only AFTER that idle/buffer handling,0x96aee calls human keyproc0x94c28. The subsequent type1-only AI dispatch at0x96b00–0x96b1e is a different path, virtual+0x100=0x964dc.

Human keyproc0x94c28 applies script/modal/global/pause/control gates before reading CGsInputKey+0xc at0x94e08–0x94e18. Key=-1 does nothing. It subtracts12 and dispatches five keys using TBB0x94cea:12=N,13=S,14=W,15=E,16=attack. Key16 selects0x94cf4. That branch rejects status0x23, obtains CMvMap::IsBattleMap through imported slot0x1753d4 at0x94d10, and calls0x8fa14(player,isBattleMap,true) at0x94d18. It then force-clears logical key at0x94d26. The bool passed to0x8fa14 is battle-map eligibility, NOT whether the button is held.

`0x8fa14` is a combined interaction/basic-attack request path. It first checks its indirect guard and interaction helpers0x8f9f4/0x8e3fc, can take the equipped-item/lift interaction route0x8f2d8/0x8e518, and checks virtual+0x154 when its third bool is true. These interaction/status predicates must remain explicit; do not make key16 attack through dialogue or an interactable unconditionally. In the ordinary no-interaction context: if isBattleMap=false, no basic attack is requested; if true and movement-active+0x179 OR basic-active+0x17a, write pendingAttack+0xce1=1 (`0x8fa92–0x8faa2`). Otherwise call virtual+0x188=0x92234 with direction=-1 (`0x8faac–0x8fab8`). The routine's own return is not the accepted-commit result: it returns0 after this branch even when the virtual request returns another value.

Correction to prior shorthand: player virtual+0x50 is0x93eac, NOT directly0x886a4. It applies the already documented special-state action substitutions and then forwards to0x886a4. Ordinary first-combo0x8ebf8 passes loop=false, as independently traced in `animation-tick-step-20260907.md`; one-shot completion is animation state, not the native fixed-duration attack_timer.

### Buffer consumption, cancellation and combo-reset timing

PendingAttack+0xce1 is one byte used as a BOOLEAN. Repeated attack taps while busy overwrite it with1; they do not accumulate multiple future attacks. Player idle0x931f8 tests current action eligibility (0,1,21..24 or permitted/completed other action;0x9323c–0x9326c) before consuming it. This routine can first request idle action0 via virtual+0x50 when its force argument is true (0x93212–0x93220), as in the0x3e908 caller.

At0x9326e:

- If pending!=0 and IsFinalCombo is false, invoke attack request0x92234 with direction=-1 exactly once at0x93288. Then clear pending unconditionally at0x93290, even if request/arm failed. Return through0x93348 without taking ordinary idle combo reset.
- If pending!=0 and IsFinalCombo is true, skip the request, clear pending, and return. A queued tap does not automatically wrap the final combo into a fresh first attack.
- If pending==0, run movement/attack/skill cancellation and explicitly clear comboByte at0x932b6, then finish idle action bookkeeping. This closes the previously unresolved normal-idle combo reset: low-level CancelAttack0x3c294 itself preserves combo, but ordinary idle processing with no queued attack resets it.

A tap arriving while an attack is active therefore queues at most one continuation; after completion/cancel, the subsequent idle pass requests the next ordinal before the no-pending reset can run. A tap first delivered on an already-idle update instead follows idle reset and starts ordinal1. At the final combo, a pending tap is dropped. A new key16 pulse delivered during that update can separately request a fresh attack through normal acceptance/final-combo reset; do not conflate the queued tap with a new pulse.

Direction dispatch0x947d0 clears pending immediately at0x947de, before its movement eligibility work. Thus a direction key processed after the queued tap cancels the buffered continuation, even if movement subsequently fails. This does not itself establish that direction input interrupts the active attack animation. Player reset0x94fb8 clears pending, and the separate reset/control branch0x95606–0x9562e also clears it. Ordinary logical key release0xaf410 does NOT clear player pendingAttack; releasing the physical attack button therefore does not cancel a queued follow-up by itself. DPad restoration on release may subsequently deliver a direction and clear it via0x947d0.

### Minimum human integration contract

1. Preserve a physical button state only for event dedup/artwork. On actual attack TouchDown, deliver one raw-5 press/release pulse through the common deferred input latch. Do not repeat on unchanged hold or emit an attack on release. On up/outside/cancel, restore the D-pad's held key if applicable.
2. Per simulation update, retain source order: animation/contact/completion, ordinary idle/pending processing, human key dispatch, then common input finalization. A fresh action committed in the late key phase receives its animation/contact processing on the following update; do not replay the entire earlier phase immediately after commit.
3. On eligible key16 in ordinary battle/no-interaction context, set the boolean pending bit if moving/basic-active; otherwise invoke the recovered action-acceptance/commit/arm pipeline. Force-clear the logical key after this dispatch. Maintain the prior documented status/lift/script/modal/interaction gates.
4. On ordinary idle opportunity, consume pending once unless at final combo; always clear the attempted pending bit. With no pending, perform the proven idle combo reset. Direction processing clears pending. Keep low-level attack cancellation, pending cancellation and combo reset as distinct operations.
5. Replace the fixed attack duration with committed one-shot PZA state and its completion flag. Frame contacts stay in the earlier callback phase and use XlsPCAction gates. No attack cooldown, hold-repeat rate, multi-tap queue length or timeout reset is supported by this human path.

Parent regression matrix: idle press starts ordinal1 once; stationary hold produces no additional attack; two/ten busy taps queue one continuation; attack release alone preserves pending; DPad restoration/directional key clears pending; no queued tap resets combo on idle; queued tap at final combo is dropped; rejected queued request still consumes pending; nonbattle interaction does not become a swing; sub-update press/release survives to one keyproc; catch-up updates do not replay the same pulse. All findings are static binary/control-flow evidence; no live original execution or code tests were performed.

## Fresh-session difficulty and HP-mode gates; equipment-order confirmation (2026-09-08)

Read-only binary audit using disasm-thumb-range.py against z3-armv7.thin, SHA256 a8255f4f26d80f32f208906e41f517fb4e9591be9e4ff8b9e76930f81055da82. This section supplies session provenance for the stat-provider context, not guessed map-derived defaults. No source changes or tests were performed in this audit.

### Selected record +0x68: fresh branch and later change

Play entry0x52de0 selects record=global+140*global.word[0x30c] (global through LOCAL slot0x175110). At0x530b8–0x530e0 it reads the HALFWORD at record+0x68 and takes the fresh branch0x53168 iff that halfword is zero. Thus both byte+0x68 and byte+0x69 are proven zero on this branch, by its actual precondition. Fresh class construction0x53192->0x8cca0 and player initialization0x531f2->0x91b84(r1=1,r2=1) follow. This establishes byte68=0 for explicit fresh New Game; it does not establish the value for Continue/imported saves. A new native session should encode that provenance, rather than infer normal difficulty from map2 or a low player level.

Setter0x514ac writes selected byte68: r1==-1 increments it at0x514d8–0x514de; otherwise0x514f6 stores r1's low byte. The later local clamp to2 at0x5150c–0x51516 is not a clamp of the stored byte. Callback0x51f04 supplies(-1,1,1) at0x51f0c–0x51f18. Dialog builder0x52810 installs callback0x51f05 at0x528b8–0x528c2; it reads byte68 at0x52832 and selects OPEN_HARD_MODE for zero, OPEN_HELL_MODE otherwise (strings0x1587ac/0x1587bc; selection0x52892–0x5289c). This closes a concrete later difficulty-increment path, not an ordinary quest reward rule.

That dialog is reached from script completion0x50cf8 at0x50e6e. The active quest-completion branch manager+0x1c!=0 at0x50dcc–0x50dec handles its quest operation and bypasses this block. Otherwise0x50df0–0x50e18 reads selected record byte+0x77 and clears it when nonzero. Pending values equal to XlsGameData(selector17) column0 rows40/41, decoded as53/54, take0x51a8c; other nonzero values reach0x52810. Zero does not open the difficulty dialog. Opcode58 supplies this pending byte: registration0x4ddc8 at dispatch offset0x1d0 identifies handler0x4f0d4; operand0 is stored to selected record+0x77 at0x4f0f8–0x4f0fc. Do not interpret the current native opcode58 label branch_quest as authoritative semantics.

### HP mode belongs to GameUI, and starts inactive

The cap helper0x3f78c resolves LOCAL slot0x17513c (slot contents0x19b5c8), then reads GameUI byte+0x1130. Singleton constructor0x5b87c stores its this pointer through the SAME slot at0x5b888–0x5b88c; imported constructor slot0x175454 identifies CMvGameUI. This is a live GameUI field, separate from selected-record difficulty, actor designation, and save flags.

Play entry allocates0x19ac bytes at0x52ed2/0x52ef6, clears the entire allocation with memset(0,0x19ac) at0x52efa–0x52f02, and calls0x57e34->0x578bc at0x52f10, before the fresh-player branch above. Constructor inspection finds no activation:0x57b1e additionally clears+0x900 through+0x1127;0x55080 initializes adjacent+0x1128/+0x1129/+0x112c/+0x1138 while leaving+0x1130 zero. Thus constructor-established inactive HP mode is a sourced fresh-play input.

Explicit activation0x55be4 stores1 to GameUI+0x1130 at0x55bf8–0x55c00. The discovered direct caller0x80878 is in0x8080c: it obtains destination from0x6b8d4, XlsGameData(selector17) row10,column0=137, saves previous map/position when first entering, writes pending map+0x130=137 at0x80858, then enables the mode. Calls into this workflow were found at0x80df2,0x80e18,0x85328. Its complete user-facing feature/eligibility semantics remain unclosed; do not rename it from a guessed feature. It is a specific map137 workflow, not an ordinary map-change side effect.

Disable0x558d8 checks the byte and stores0 at0x55904. Return workflow0x80788 calls it at0x807e8 after restoring previous-map/position fields. Map transition also calls it at0x8db0e on the branch after its two special-map tests fail (0x8dad2 and0x8daea); this audit does not assign new semantic names to both tests. These are sourced state changes; they do not justify enabling the mode on a normal room spawn.

Cap correction: even when GameUI+0x1130 is active,0x3f7b8–0x3f7be returns the aggregate cap unchanged for object_type4. For other applicable types the helper selects the mode percentage from signed global halfword+0x9a6 for type0, +0x9a8 for type1; other types use zero. Entity+0x4fc is a separate earlier raw-cap override. Therefore the existing ordinary mob provider's rejection of active HP mode is conservative; active mode is not itself proof that a type4 mob's HP is scaled. This is evidence only, not a requested expansion of supported contexts.

### Opening quest boundary and concrete handoff

Fully decoded retail Quest001–004 start/end command streams (001_E/S:36/179 commands;002_E/S:79/10;003_E/S:82/733;004_E/S:32/89) contain no opcode58 and no opcode72. Map entry001_001 has14 commands and neither opcode; no corresponding retail map002/map004 entry script was present. These negative results are bounded to these decoded files, not a proof about arbitrary nested scripts or all later gameplay.

Quest003_S contains mode-looking opcode80 values1,2,4,-1 around map41 transitions including185,3,4. Opcode80 registration0x4def4 (dispatch+0x280) resolves0x4e19c: it gets its manager through slot0x17537c and invokes0x9d0ac. That routine writes manager WORD+8 at0x9d0b0, with additional presentation calls for cases3/4; it is not the GameUI+0x1130 setter. These cutscene commands must not be translated into HP-mode activation or difficulty changes.

Integration boundary: an explicit fresh New Game that follows the proven construction branch can initialize selected_record_byte68=0 and special_hp_mode=false. Carry them as session state through ordinary opening quests; neither quest reward nor monster table row supplies them. A native session that does not implement the pending-end-mode/dialog callback or dedicated map137 workflow must surface either transition as unsupported before continuing with stale normal-context assumptions. Continue/imported saves require actual restored difficulty provenance; arbitrary history, indirect/alias writes and the full map137 entry eligibility remain outside this audit. Other provider predicates (skills, titles, actor raw HP override, special designation, factory/AI context) retain their independently documented sources and support limits.

### Equipment primary/secondary ordering review: confirmed category split

The earlier ordering is by STAT CATEGORY, not bank0/1 versus bank2/3 stages. Equipment helper0x8e684–0x8e6aa accepts IDs0..3 and36 on its primary pass, and the other IDs on its secondary pass. Its bank argument is saved in r8 at0x8e67c and forwarded unchanged at0x8e6bc/0x8e6de. Primary total wrappers request inclusion of the extra banks (attribute3 example0x92ce0,0x92d00–0x92d02->0x3f6f0);0x3f738–0x3f750 then includes bank2 flat and bank3 percentage. Therefore primary-attribute bank2/3 contributions legitimately enter derived-stat conversion.

Current provider prepopulation of all equipment banks is equivalent within its supported context: conversion reads primary totals and writes derived BASE entries; it does not fold already populated secondary banks into those bases. Secondary modifiers apply when the derived total is subsequently evaluated. The prior review added tests/combat.rs::primary_attribute_banks_two_and_three_enter_conversion_before_derived_modifiers: primary base10,+2 bank2,+50% bank3 produces18; derived HP base1080 with secondary+10/+10% produces1199, attack base120 and defense base23. The previous provider run passed35 tests. This turn confirmed the source ordering and recorded it; it did not rerun tests or edit code.


## Mob receive → death phases → EXP and kill notifications — 2026-09-08

Read-only ordinary-mob transaction audit. Reused existing numeric and quest-counter evidence, then traced the actual callers. Only this document was appended. Scope is an ordinary enabled, non-slave CMvMob with AI kind!=6, nontraining map and source-supported stats; it does not assert every first-map placement satisfies those predicates. No new guessed death boolean or immediate-kill reward is justified.

### Lethal receive initializes a phase; it does not award the kill

Mob receive override0x7ab8c forwards to shared0x45810 at0x7abfe. Shared receive checks status0x21 first. With attacker present, it updates last-attacker pointer+0x138 at0x45850–0x45858 unless attacker flags+0x1c0 bit0x80 is set; this attribution update precedes damage application and other receive side effects. Preserve this actual last-attacker rule, including attackerless damage retaining prior attribution.

After existing receive/reaction processing,0x45a66–0x45a6c calls0x44ddc. That helper ignores input<=0; byte+0x4eb suppresses applied damage to0; inputs1..10 reroll to1+R(10), larger inputs remain. It emits the damage display before bounded SetHP(current-applied) (`0x44e7c`,0x44e98). When decoded post-write HP==0,0x44ea8–0x44eb2 calls0x3fbb0 with ALL state arguments zero.0x3fbb0 wraps state object actor+0x684 and0x474bc writes phase byte+0x688=0, timing fields+0x68a/+0x68c/+0x68e/+0x690=0, byte+0x689=0 and byte+0x692=-1.

This is not an oldHP>0/newHP==0 test: the helper literally sees post-write zero. Original ordinary contact callers protect against later corpse hits by rechecking target virtual+0x28. CMvMob::IsAlive0x3e63c is a nonzero encoded-HP comparison; it does not require death animation to finish. CMvCharacter::IsDeadBody0x3e518 separately tests phase+0x688!=-1. Consequently reject ordinary contact against HP-zero mobs immediately; do not invoke receive again on a corpse and accidentally reinitialize phase0/requeue rewards. The raw receive helper itself is not an idempotent public kill API.

Shared receive returns success based on positive pre-reroll input at0x45a70–0x45a86, and performs further attacker-present virtual+0x148 bookkeeping after HP application. Do not equate its return with “new death” or skip source bookkeeping because HP just became zero.

### Scheduled death processing and once-only phase transitions

Mob update0x7a758 calls character update0x441d0 FIRST, then its own live/dead branch. Subject to pause/special gates at0x7a824–0x7a854, zero HP reaches0x7a90e. A positive respawn delay+0x6e4 decrements there; otherwise virtual+0x198 at0x7a940 dispatches mob0x7c5b0 (vtable addresspoint0x178794, slot0x198=0x7c5b1). Thus lethal damage in another actor's update need not run death side effects until the victim's next eligible update; whether that is the same outer world tick depends on actor iteration order, not a fixed wall-clock delay.

`0x7c5b0` requires actor enable byte+0x21 and phase in0..3. One invocation takes one phase case; it does not run all phases in a while-loop.

| Phase | Source work in order | Exit/next phase |
| --- | --- | --- |
| 0 | special type5 setup if applicable; when !slave and AI!=6 call0x7c494 (gold-related queue/RNG), THEN0x7b7ac (EXP queue), set player+0xd8c=1; call0x3e9c4(false) cleanup; ordinary nonhatching branch invokes reaction virtual+0x194=0x7ab0c with action4,lastAttacker,mode2 for nonslave |0x7c6a6–0x7c710 sets phase1 with zero timing |
| 1 | wait while word+0x4e0>0 OR !0x877dc(false), unless IsHatching permits bypass; when complete invoke virtual+0x80(false,-1,-1), THEN0x7b128 item/drop routine |0x7c6ea–0x7c710 sets phase2 |
| 2 |0x87d0c supplies timing; set duration=max(10, value>>1), interval1, reset elapsed |0x7c6f8–0x7c710 sets phase3 |
| 3 | require elapsed u16+0x690 >= duration u16+0x68e AND duration!=0; then0x4070c(...,false) before0x7b9f4 |finalization resets phase to-1, prepares respawn/cleanup and notifies |

The phase1/phase0 exceptional helper resolves to IsHatching (slot0x175708), not a generic “animation finished” predicate. AI6/disabled/type5/slave paths have different handling and must stay explicit exclusions. Death reaction may be suppressed by its own guards; no guessed fixed-length death animation should replace phase1's actual completion condition.0x87d0c's returned quantity is intentionally left in original tick units; this audit does not assign milliseconds to it.

State setter0x474bc resets elapsed+0xc within the state object whenever advancing phase. Character status processing0x43a50 calls0x47558 on actor+0x684; with update=true and interval1 it increments elapsed. This occurs in character update before the mob death callback, so newly installed phase3 duration starts from zero and is advanced on subsequent eligible updates.

### EXP attribution, queueing and application are separate from quest timing

Phase0 skips BOTH0x7c494 and0x7b7ac for slaves and AI6. Gold helper0x7c494 runs before EXP and consumes RNG; preserve that ordering if implementing gold alongside deterministic damage/EXP. Its output accumulates player+0xcdc and mob+0x6f4; do not relabel it quest notification.

EXP helper0x7b7ac requires player alive, attribution0x40a28 and map-mode helper!=5; it computes the existing documented table-driven award. Nontraining check at0x7b91a–0x7b92e precedes queueing. If player0x92f74 progression gate is false,0x7b940–0x7b94a adds award to pending EXP player+0xcd4. The separate fairy path can still run when that player gate suppresses queueing; it awards max(1,award>>1) and receives mob level. Missing/unsupported fairy context is not permission to change the player award.

Attribution0x40a28 is exact: let P=player group+0x5c and M=mob group. If lastAttacker!=null, eligible iff lastAttacker.group==P (regardless of M). If lastAttacker==null, eligible iff M!=P. Thus requiring pointer equality to the player would wrongly reject allied attribution and source-permitted attackerless kills. This same helper is reevaluated at finalization for kill notifications.

Player pending EXP is applied later in player update0x968da–0x9692e: for ordinary type0, action!=5 and0x877dc(false), if alive, nonzero pending EXP goes through0x95b74, then pending gold through0x8f7f4, then+0xd8c feedback. The three pending fields are cleared at0x96924–0x9692e even if the player was not alive at that flush point. Incomplete animation leaves the queue pending. Therefore EXP ENQUEUE precedes corpse finalization, but actual level growth/resource refill versus quest notification depends on when the player's eligible flush occurs. Do not promise an unconditional “level up before quest counter” order or heal at mob death.

### Corpse finalization: title achievements first, quest notification second

`0x7b9f4` is called only after phase3's expiry/cleanup in the ordinary path. It computes respawn delay+0x6e4 for eligible nonslaves/nontraining context (0x7ba06–0x7ba22), performs training-specific counters separately, clears mob+0x6f4, and calls0x3fbd8 at0x7ba66. That resets death phase to-1 via0x474dc/0x474bc BEFORE notifications, so another dead update cannot dispatch phase0 or repeat finalization. It then calls object-manager0x8a518 for AI!=6, with a distinct type5 manager path.

Only if NOT training, attribution0x40a28 true, and !slave (`0x7baa8–0x7bacc`) does it emit:

1. `0x8ad64(manager,3,mob.tableRow)` at0x7bada. This uses the ORIGINAL raw row+0x18. Correction (2026-09-08): this is the TITLE achievement condition path, not an object/map condition bus. Indirect symbols resolve CMvTitleMgr helpers; its records are distinct from QuestMgr's nine tracked quest slots. Its48-record scan skips records already marked state1, matches event kind3 and target row (ordinary single-target condition), increments its own u16 counter and marks satisfied state1 once threshold reached (0x8aec0–0x8aeee,0x8b00e). Script-active gating and other condition encodings remain part of that dispatcher; don't replace it with quest-counter mutation alone.
2. Compute row-variant predicate0x88f38(rawRow), then call script-manager0x50190(manager,mob,predicate) at0x7baf8. This performs quest event processing and can start quest scripts. Unlike EXP queueing, this outer notification gate does NOT directly require player alive or the EXP progression gate. Do not suppress quest notification merely because EXP was zero/suppressed, or emit it from the EXP helper.

`0x50190` repeats !slave. In normal difficulty mode0 its quest target is raw mob.tableRow. In nonzero mode with the variant predicate true it subtracts2; for type4/variant4 it subsequently adds1. Preserve the raw event-bus row versus normalized quest-target distinction.

Quest dispatch order is kind3 first at0x50210; only if return==0, kind8 at0x5021e. A positive newly-ready quest result can set player feedback+0xdb8, update world flags/objects, select quest script field9 through0x4f8cc, or request phase3 through0x4f9cc depending on field10. Branches that do not return through those routes reach the separate kind7 dispatch0x502ea and its phase3/0x5011c path. Preserve this control flow rather than broadcasting kinds3/8/7 unconditionally.

QuestMgr0x9a4d8 scans nine tracked slots in order, skipping empty and already-ready conditions. Matching0x988b8 requires signed condition kind!= -1, current<required, exact kind and exact signed target; increments current once and caps to required. It invokes readiness/UI processing, and returns IMMEDIATELY at the first newly-ready quest (`0x9a572–0x9a582`). Thus one kill can advance earlier matching slots but must not update later slots after the first becomes ready. Reuse the already implemented dispatch_condition_event stopping rule described in `quest-progression-evidence.md`; do not duplicate counters in engine death code. Quest readiness is not quest reward/turn-in completion.

### Exactly-once engine transaction recipe

Use per-spawn identity/generation and explicit death phases. The generation/idempotency key is an integration safeguard, not a newly discovered original field.

- Ordinary contact transaction: reject HP-zero targets, apply source receive/last-attacker/RNG/resource changes, then initialize death phase0 when accepted application leaves zero HP. Do not emit EXP/quest immediately. Once HP is zero, subsequent targets/scans cannot send another ordinary receive.
- First eligible phase0 callback: execute permitted reward computations/queue mutations once, in gold then EXP order, perform cleanup/reaction and advance phase. Keep queue eligibility snapshots/inputs explicit; do not recompute phase0 after a save reload or redraw.
- Advance phase1 from actual animation completion, phase2 to its source-derived corpse timer, phase3 to finalization once. Preserve simulation update boundaries, pause gates and original actor iteration order where known.
- Finalize exactly once: perform cleanup/reset phase out of0..3 BEFORE event callbacks, then raw-row event3 followed by normalized quest dispatch/script handling under their own eligibility. Reentrant script/map changes must not replay the old spawn's notifications. Respawn creates a fresh eligible generation; do not use tableRow as the dedup identity, since several same-row mobs are separate kills.
- Player EXP flush remains its own animation-gated transaction with pending clear, growth and resource refill policy. Quest notification must not depend on whether that flush happened. Saving/loading an in-progress death needs phase and “already queued/finalized” state preserved or a deliberately unsupported save boundary; reconstructing phase0 from HP==0 alone duplicates rewards.

Parent tests to add: two attacks against the same lethal target queue once; different same-row mobs each count; phase0 pauses/does not replay; phase1 waits for completion; phase3 finalizes once; attribution null/different/same groups; attacker bit0x80 preserves previous attribution; training/slave/AI6 exclusions; progression-suppressed EXP still permits separately eligible notification; quest counter cap and first-newly-ready stopping; raw versus mode-normalized row; pending EXP survives unfinished animation and flushes/clears once; reentrant map transition cannot repeat death events. First-map specific spawn AI/context and outer actor iteration order remain inputs for the engine owner to validate live. No code changes, tests or live execution were performed by this audit.

## Full selector arithmetic, cleanup implementation plan, and first quest users (2026-09-08)

Read-only follow-up; proposal below is NOT IMPLEMENTED. Rechecked4fe40,4d5d4,8a7b4,88af4/88b4c,8c27e..8c31a,88d0c and8b84c against the original binary, and inspected current engine/map/particle structures. This extends the manager-identity section above rather than claiming the current bounded resolver handles all original selectors.

Exact opcode72 resolver pseudocode (all raw words remain32-bit): if raw==0, resolve the current player identity. Otherwise let s=raw as i32; let adjusted=if s>=1000 {raw} else {raw.wrapping_add(first_group_character_count)}; let id=(adjusted as u16) as i16; search actor groups0,1,2 in that order for the first actor whose signed identity halfword+6 equals id and whose actual kind is3,4,or5. ReturnNone when none exists. 4d5d4 uses a SIGNED comparison to1000 and ARM32-bit addition;4fe6a discards upper16 bits while packingff03 in the low16;8a7ce sign-extends the remaining identity halfword. Neither abs(), saturation, subtraction1000, nor rejecting all negatives matches this path. The relative base is the first descriptor's+8 reached through world+214->+1c, fixed by r2=1 at4fe60; it is not the actor's mutable runtime layer or the currently selected dialogue actor.

Examples to test independently of retail occurrence: with base2, raw-1 resolves identity1, while raw0 STILL selects the player. raw-2 resolves identity0 in kind3..5, not the player. raw1000 resolves identity1000 without adding base; raw65537 resolves identity1 after16-bit truncation, whereas raw32768 resolves signed identity-32768. Only raw0 takes the player path. A missing identity overwrites the previous designation withNone. The generic4d704 packed-identity-1/current-actor shortcut is unreachable for these nonzero selectors because their low16 isff03. The type2 special case in8a7e6 (ID>=1000 compared with player+ce8) is also not the opcode72 path: opcode72 packs type3. Do not use that player-class exception to reinterpret absolute selectors.

Original actor identity is not table_id or sprite_id. Factory8c27e..8c2a0 copies the supplied descriptor's kind/group/id into object+4/+5/+6. If the descriptor id is-1,8c300..8c31a substitutes88d0c's allocated ID; that allocator sums counters+28..+3c for kinds<=5. This is why full support needs an explicit identity lookup, including dynamically created actors, rather than direct indexing of a placement vector for every possible ID. Existing native npcs entries preserve record slots and source_layer, but NpcPlacementState has no original kind/group/id or attachment-owner field. category1 NPC andcategory0 ordinary monster correspond to original kinds3 and4 in the recovered construction paths; kind5 and dynamic identity allocation are not represented by this struct. Existing EngineEntity has only pose/motion/cursor and cannot be treated as an original actor/attachment registry. The implemented record+map-generation handles remain useful for resolving a registry entry to a live native actor.

Code-ready incremental proposal for Huygens: (1) add a small actor-identity record alongside each live actor: original_kind:i8, original_group:u8, original_id:i16, handle:ScriptActorIdentity. Populate it at the ORIGINAL construction point, preserving record slots even when a record is unmaterialized; do not infer IDs from compacted live-actor count. Preserve the current positive retail selector mapping only where its record-ID correspondence is already verified; explicit/dynamic IDs need their actual descriptor or allocation result. Implement the arithmetic above in a pure helper and search this registry by group then insertion order. Register/unregister on spawn/removal/map install; never re-resolve a saved selector after a map replacement. Add per-slot generations before supporting reuse inside one map. No universal original map-wide reset is newly proven here.

(2) Represent original attachment ownership explicitly for runtime objects of kinds8,13,14: owner:Option<ScriptActorIdentity>. At8b84c the removal filter is EXACT kind membership plus pointer equality at object+5c. It is not proximity, matching sprite, matching NPC row, slave-parent+1bc, or every particle in the room. Registry order is groups0..2; deletion compacts the original list and retries the same index. A native stable-slot/take implementation may remove the same matched set without rebinding other actors. Global group4 weather/PTC001 emitters must not be deleted merely because they are particles; no ownership equivalence to+5c is established. Until a producer is modeled, its missing owner relationship cannot be reconstructed from a UIImage/entity index.

(3) Implement a dedicated cleanup_special_actor operation returning Applied/Unsupported, not a visibility toggle. Resolve/check the saved live handle once; preflight support before mutation. Remove owned kinds8/13/14 first, then the designated actor, then clear the designation. The native placement removal can use npcs[record-1].take(), retaining vector indexing and invalidating that slot's identity; remove its identity-registry entry and prevent any queued script/group walk or camera reference from targeting a later reused slot. Unrelated actors and unowned attachments survive. A known-empty attachment registry on a supported native construction path permits cleanup without fabricated attachment work; an unmodeled attachment producer or designated player removal must return Unsupported before changing anything. Original5011c also resets manager mode+3c=-1, halfwords+40/+42=0 and presentation/resource state via b2e20/55984; include explicit host cleanup notifications for those resources rather than silently claiming full cleanup from actor deletion alone. With no designation, original still performs these ancillary resets. Exact rendering resource behavior remains with its owner.

(4) Wire opcode71[-1] to that operation, retain unknown modes as explicit unhandled events, and keep71/72 execution synchronous. Full first-use parity ALSO needs71[0]/[1]/[2] state:5032c stores mode atmanager+3c;0/1 configure the designated actor and presentation,2 handles resource28. Implementing only-1 unblocks cleanup but does not make the complete quest022 escort sequence supported. Preserve generation-safe identity across ScriptPlayer replacement/End; do not use the raw snapshot as authoritative state. Original cleanup triggers50302/78fdc and their prerequisite quest/actor conditions remain as described above.

Full command-stream enumeration: independently inflated and parsed all377 scripts under script/{map,quest,com,call}, using declared count and typed operand pairs and checking complete consumption. Found22 instructions in16 files; no map or call file uses71/72. PCs below are zero-based; they establish file order, not proven runtime quest chronology.

| File | PC: opcode[operand] |
| --- | --- |
| quest/022_S | 93:72[12],94:71[0] |
| quest/022_E | 3:71[-1] |
| quest/025_S | 13:71[2] |
| quest/030_S | 91:72[5],92:71[1] |
| quest/030_E | 3:71[-1] |
| quest/042_S | 12:71[2] |
| quest/042_E | 3:71[-1] |
| quest/049_S | 117:72[2],118:71[1] |
| quest/049_E | 3:71[-1] |
| quest/075_S | 54:71[2] |
| com/021 | 33:72[12],34:71[0] |
| com/022 | 13:71[2] |
| com/023 | 15:72[5],16:71[1] |
| com/024 | 12:71[2] |
| com/025 | 24:72[2],25:71[1] |
| com/026 | 18:71[2] |

Priority: quest022_S/E and com021/022 first, then030_S/E with com023/024, then049_S/E with com025/026; also cover standalone cleanup042_E and mode2 quest025/042/075. No quest001..021 uses either opcode. Every shipped opcode72 operand is positive and<1000 (12,5,2); negative/absolute72 support is a recovered general contract, not a blocker demonstrated by this corpus. Quest049_S performs41[167,10,11,0] atPC34 and41[58,31,31,0] atPC88 before designationPC117: resolve selector2 on the then-current map58, never the earlier map167. Tests should cover signed/truncated arithmetic, group-order/type filtering, missing lookup overwrite, same-map slot reuse, replacement-player persistence, owned versus unowned attachments, no-designation ancillary resets, and unsupported preflight nonmutation. Only this evidence document was appended; no source edits, builds, tests or runtime actions.

## Parent contact result aggregation closure (2026-09-08)

Direct Thumb decoding90290..903c8 establishes last-processed-live-target semantics: sl initializes0 at902c2, null/dead targets skip without changing it (90302..90310), each outgoing receive-wrapper call90350 overwrites sl with r0 at90360, and903a6 supplies sl to virtual15c at903a8. This is neither maximum nor OR of results. Player vtable178f10+170 resolves41871. Wrapper41870 calls targetvirtual190 at418b2, then returns0 for rejected receive (41920),1 for accepted receive with critical byte0,2 for accepted receive with nonzero critical byte (418b8..418c0). Mode is based on actual receive acceptance, not HP delta alone. Ordinary player on-hit callbacks preserve this returned mode. Examples: accepted critical followed by rejected receive yields0; accepted normal followed by dead-target skip retains1; no live processed target yields0. Exact receive acceptance and special attacker type5 effects remain their own transaction inputs. Read-only source evidence; no original-device execution.

## Fresh normal-map occupancy, groups, defaults and contact result (2026-09-08)

Read-only ARMv7/table audit for Huygens; no source changes or runtime execution. Scope is the fresh ordinary player and XlsChar rows1/2/5 on normal maps. These facts do not establish arena, summon, special-actor or arbitrary status contexts.

Combat group is character word+0x5c, separate from signed runtime layer byte+5. Factory8bcec takes combat group as its fourth stack argument: player8bdbc and mob8bea8 store it at+5c. Map loader6ece4..6ed0e visits its20-byte character records in increasing record order and passes2 at6ecfa to8d038;8d046 retains it inr8 and8d138 passes it through the factory. Ordinary map mobs therefore start group2. Player creation5317e..53192 explicitly supplies group1 to8cca0, which forwards the group at8ce74..8ce86 into that same factory store. Other callers can supply another group; this is not a constructor-wide immutable class constant. AI-specific and special designation paths can subsequently change it.

Collector3c0e4 calls88e64 with direction=-1 and step1. After bounds88d8c and coordinate conversion88d30,88ed0..88edc returns exactly ONE pointer from occupancy cell+8, with16-byte cells and index=y*manager.widthByte98+x. It does not enumerate every geometrically overlapping actor. Shape rectangle enumeration3c976..3c9b0 is y outer/x inner. Dedup3bba4->3bb44 is exact actor pointer equality; append3bb1c rejects a duplicate and stores at the first null slot, capped at50. Reset3ced4 zeroes the200-byte target list per contact scan, not per whole attack. Multi-cell actors are encountered once per scan; a later accepted contact can collect them again.

Registration8b70c uses the same virtual footprint getters+88/+8c and centered offsets(width-1)>>1,(height-1)>>1. Its nested loops8b7ac..8b7fe are y outer/x inner. In per-cell registration8b5d8, kind9 is excluded, as is kind4 with AI10. For ordinary incoming character kinds0..5,8b66c..8b6a8 overwrites cell+8 even when an ordinary actor already occupies it: LAST REGISTERED ordinary actor wins. Rejecting all overlaps is not original behavior. Additional kind6/object exceptions exist and must not be generalized away. This audit directly proves map record construction order; Huygens separately reports McClintock closed the outer occupancy order as player first, then groups0..2 in insertion order. That outer rebuild order was not independently traced in this bounded pass.

Character footprint3e570/3e590 uses bodySize from loader virtual+24: width=min(bodySize+1,3), height=bodySize<=1?1:2. The player loader slot179148 and class3 constructor's loader slot1793d4 both point to8e4e8->8e4f0, returning0: player footprint1x1. Mob loader79914->7991c reads XlsChar column4 (byte offset23). Direct decompression of the shipped XlsChar.zt1 gives rows1/2 bodySize1, row5 bodySize0: Mukaka/Mukuku footprints2x1, Watering1x1. In particular, do not use a universal1x1 mob stub. These are cell footprints, not sprite or navigation collision radii.

Fresh ordinary mob allocation is zero-filled8be62..8be6a. Constructor4140e..4142a initializes24 status records at+504, stride16. Reset405a6->3e9c4 visits indexes0..23 via virtual17c=443ec;44470..44478 resets each record through474dc/474bc: type byte=-1, payload/count fields0, trailing marker=-1. The separate record+684 is reset too. Consequently fresh status predicates1b/1c/2b are absent. Byte+56 starts0 in the fresh allocation; animation/state changes can subsequently modify it, so this is not a permanent flag.

Fresh ordinary mob flags byte+1c0 is0 for these three rows:78ae4 clears it, AI0/2 take the default no-bit/no-group-override path, slave pointer+1bc is0 from78ade, and IsFixed3e528 is false. Its mobility lookup43054 reads XlsChar column22, which is7 for rows1/2/5; their AI is neither3,4,nor7. Thus no flag8 from78b56. Column3 is0 for all three, so42188 and78b70 add no flag0x80. No manager+44 designation means no special flag2/0x12. This proves these fresh mob flags, not every player construction/restore path or every mob row. Existing base defaults remain HP override+4fc=0, AI override+6b4=-1, level1, and no slave ownership; first ordinary map mode does not perform the variant row remap.

Safe-zone is precise:3e4dc requests map attribute at actor cell bytes+2a/+2b with layer argument0, regardless of actor runtime layer.3d1bc reads the upper byte of that layer's16-bit cell; an invalid query returns1. Imported IS_SAFEZONE_ATTR at175250 resolves to3e444: safe iff(attr &0x10)!=0 AND(attr &0x09)==0. Do not test only0x10 or infer safety from room/NPC names. Invalid attribute1 is not safe.

Player contact result is LAST processed live target, not maximum or OR:902c2 initializes sl=0;90360 replaces sl with each virtual170 result. Skipped null/dead targets leave it unchanged.903a2..903ac passes the final sl to virtual15c, or0 when no target was processed. An earlier success followed by a final failed receive therefore passes0. Huygens independently closed virtual170=41870: failed receive0, successful ordinary1, successful critical2 (418b4..418c0/41920). Preserve ordered traversal for both RNG consumption and this result boundary. No change to modes1/3 collector preference is established here; the first Sword Knight mode0 does not use their single-target preference path.

Implementation checks: player1x1 versus rows1/2 2x1; overlapping ordinary actors use the last installed pointer; multi-cell dedup per scan; two successive contacts may revisit; last result sequences[2,0]->0 and[0,2]->2; no processed targets->0; safe attributes0x10=true,0x11/0x18=false; fresh mob group2/flags0/status-empty versus player group1. This append records disassembly/table verification only, not builds, tests or live combat parity.

## Ordinary first-map gold, death animation and world ordering closure — 2026-09-08

Read-only binary/retail follow-up for Huygens. Direct handoffs sent to thread01a080db-9e64-71d2-882c-a0bd4062d75a. No code edits, builds, tests or runtime actions. Addresses below supersede the earlier unresolved corpse-duration quantity and “reaction_counter” interpretation.

### Gold0x7c494

Outer death phase0 calls gold0x7c494 at0x7c624 BEFORE EXP0x7b7ac at0x7c62a. Slave/AI6 exclusions precede both. Gold independently requires attribution0x40a28, map-mode helper!=5, and !training. The odd player-pointer branch0x7c4a8–0x7c4b4 accepts nonnull immediately; do not invent a player-alive requirement for gold by borrowing EXP's gate. Null-player behavior is not a supported ordinary session.

Let B[i]=XlsBalance column0,row i; L=unsigned mob byte+0x4cf.0x7c548–0x7c54e computes base=L*B[0x17].0x7c55a–0x7c574 takes exactly one original RNG draw R(2*B[0x18]+1), subtracts B[0x18], and passes that signed percent to0xa9d8c(base,percent,true). Gold=base+that adjustment. If virtual+0x1e0(-1)==4,0x7c4e0–0x7c4fe REPLACES gold with0xa9d8c(gold,B[0x154],true). It does not add another base. Only gold>0 queues: player+0xcdc+=gold; mob+0x6f4=gold; mob+0x6f0=13 (0x7c500–0x7c51e). Preserve ARM wrapping arithmetic and existing stat_percent_adjust's signed minimum-unit rule; this is not floating percentage rounding.

Retail B[0x17]=2,B[0x18]=5,B[0x154]=300. At L1, R(11)0..4 gives1 gold,5 gives2,6..10 gives3. This is a distribution, not deterministic per-kill gold. Mob level provenance is0x7c120 ->effective level0x7b648 ->LOW BYTE store0x7c14a. Virtual1e0 is0x7997c, reading XlsChar column1; rows1/2/5 have0/1/0, hence no variant4 multiplier. Their normal initial column7 levels are1. Preserve later explicit level overrides; don't hardcode1 for all respawns/contexts.

### Resource mapping and exact death clips

Graphic ID comes from the map's20-byte placement u16+0, copied into actor+0x1c by0x8c270–0x8c27c. It is distinct from XlsChar row+14 and XlsChar columns4/5/10. Independently decoded all sections of maps002/004:

| Map / rows | Graphic / asset | Embedded PZA section | Action count | Death entries per direction |
| --- | --- | --- | --- | --- |
|002 /1 Mukaka,2 Mukuku|1 /char/001.pzx|header offsets16,5832,7063; PZA starts7063|20|4, hold bytes1,1,1,7|
|004 /5 Watering|2 /char/002.pzx|header offsets16,1509,2028; PZA starts2028|24|10, all hold bytes1|

Only four standalone retail .pza files exist, all player classes. Mob PZA is embedded: use PZX header u32+12; bound by nearest greater section offset or EOF; prepend PZA magic to the section for the existing general lib.rs::PzaResource parser. Do not use animation_player::PzaResource's104-action-only restriction. Embedded header has class byte, u16 action count, count+1 offsets, stored compressed length, zlib payload; entry layout remains8 bytes. Existing general parser supports variable action counts and empty action slots.

0x880f4 resolves ordinary kind<=5 action*4+original direction (unless the resource has exactly one animation, then0). Action4 selects16,17,18,19. char001 image indices are respectively[33,33,33,33], [34,34,34,34], [7,7,7,7], [25,25,25,25]. char002 indices are[37,38,39,26,26,14,15,14,12,14], [28,29,30,20,20,6,7,6,4,6], [34,35,36,22,22,10,11,10,9,10], [31,32,33,17,17,2,3,2,0,2]. Reuse each entry's offsets/flags; image indices alone omit presentation data.

### Reaction4 is movement state, not a countdown

Death callback0x7c680–0x7c6a4 requests virtual194(action4,lastAttacker,mode2 for nonslave,direction=-1). Mob wrapper0x7ab0c applies its existing guards then calls0x40754 and0x46070.0x40754 at0x4077c–0x407a0 commits action4 through virtual50=0x886a4, loop=false, choosing direction through the attacker-aware direction helper when an attacker exists. Thus death facing need not equal pre-hit facing.

0x460ca writes reaction kind4 into actor+0x4e0. Mode2 becomes32 at0x46134. Signed speed table0x16d3b1[action4]=8; requested travel is reduced by current arrangement-position discrepancy at0x461ea–0x461f6.0x4626c calls0x45ab0; collision, remaining travel, current movement and speed modifiers remain part of that path. Do not substitute a32px teleport or assume4 updates universally.

Bias is concrete for this ordinary reaction:0x45bfa–0x45c00 sees reaction>0 and branches0x45ff8;0x46006–0x4600c writes animation state+3=0. The alternative terrain/movement branch can write4 at0x45c42, but positive death reaction bypasses it. Both listed action4 clips therefore sum10 animation ticks with bias0 and one-shot playback.

Character update0x441d0 advances animation before movement/death work. Moving byte+0x179 invokes virtual78=0x45ab0 at0x442ca–0x442e6. Its tail0x45f90–0x45fb4 refuses ordinary stop while reaction>0, action3/4 and animation incomplete. Once movement's stop path permits,0x45fd2–0x45fe4 calls virtual138=0x429cc; that resets movement and writes reaction=-1 at0x42a6a. Mob phase1 then requires reaction<=0 AND0x877dc(false). Virtual19c=0x44bbc is a DIFFERENT reset used by zero-damage mob receive0x7abbc; it is not the ordinary death-completion callback. Source must own actual movement completion; the lifecycle's reaction_counter input should be supplied this signed reaction state, never decremented as a timer.

0x87d0c ->virtual60 ->0xcae04 now closes corpse timing: for each animation record, sum max(1,unsigned record+8)+signed animation-state+3, across unsigned animation count+0x14. This is a sum of durations, not current frame index or wall-clock time. It differs from cad34's u8-wrapped effective per-frame stepping for unusual biases, so don't replace it with that stepping formula generally.0x7c6f8–0x7c710 installs phase3 duration=max(10,sum>>1), interval1,elapsed0. For these two bias0 clips sum10 gives10 corpse ticks. Character0x43a50 calls0x47558 on death state BEFORE mob death callback; it advances elapsed on eligible updates. Phase1 completion, phase2 timer installation and phase3 expiry are distinct callbacks, one phase per mob update. Under uninterrupted ordinary movement completion by clip completion, phase0 at updateN permits phase1->2 atN+10, phase2->3 atN+11 and finalization atN+21. This is a conditional schedule, not a universal fixed death timeout; pauses, guard suppression and movement state can delay it.

### Actual outer update order

GameState0x52be4 invokes ObjectMgr0x8dba4 BEFORE map update0x52bf0 (then particle update described in ptc-loader evidence). ObjectMgr first rebuilds occupancy across groups0..2: nonnull live actors invoke virtual90(false) at0x8dbdc–0x8dc12. Then the player pointer is updated through0x882a4 at0x8dc16. If world/global+0x112c>1,0x8dc32–0x8dcc2 walks groups0,1,2 in ascending list index, updates each actor through0x882a4 at0x8dc4e, skipping the already-updated player. Deletion paths compact and retry an index.0x882a4 retains its visibility/resource/update gates, then invokes actor virtual+c at0x882f8–0x882fa.

Therefore ordinary player contact can lethally hit a mob during the player update and that mob queues phase0 gold/EXP LATER IN THE SAME world update. Player pending flush has already run by then; newly queued rewards cannot flush until the next eligible player update. Later animation gating may delay it further. Preserve occupancy rebuild-before-player and insertion/group order, not arbitrary entity hash order. Global112c<=1 skips the other-actor update pass; don't run mob timers unconditionally in every renderer callback.

### Fresh EXP bonus and progression context; fairy boundary

0x8ffe8 decodes player+0xd40. Only signed low16>0 enables a bonus; signed high16 selects0x65d34's five-ID lookup into B[0xa7+index], unknown ID=>0. Fresh constructor path0x951f0 calls0x903f4;0x9042c–0x90446 writes the encoding key from0xb90ec into d3c and19 subsequent words d40..d88, i.e. all decoded ZERO. Thus fresh active packed EXP bonus0 is source-proven.0x957d0/0x957f4–0x9581a restores d40 from serialized player record+0x20 on load; Continue is not automatically zero. Setter0x8e77a–0x8e784 writes these packed entries atd3c+index*4, so later item/buff changes must be modeled or declared unsupported rather than silently retaining fresh context.

Player progression gate0x92f74 returnsfalse in mode0 below B[0x9c]=60, mode1 below B[0x9d]=90, and mode>1. At the respective threshold it returns true and has additional pending reset/dialogue side effects (0x92fe6–0x93054); it is not merely a universal level99 gate. Fresh level1/mode0 therefore permits EXP queueing. Preserve unsupported end-mode transitions rather than copying only its bool forever.

Fairy branch0x7b94e–0x7b968 tests actual object-manager+0x10 pointer; if present it calls0x4c3e4(max(1,award>>1)) then0x4c50c(mob runtime level). It remains independent of the player's progression suppression. This pass does NOT establish universal fresh fairy absence or all fairy construction transitions. A future engine may expose known/declarative fairy presence and return an ordered request event for an unmodeled present fairy; it must not emit one unconditionally or claim false as original fact without presence provenance. No inferred full bars, unspent points, fairy stats or invented saved modifiers were added.

### Knock direction / integration boundary follow-up

Huygens asked whether current player-facing can supply push direction. No:0x4610c–0x46116 calls attacker's virtual48; both mob/player vtable relocations1787dc/178f58 identify CMvBattleObject::GetAttackDir0x3d354, which returns stored committed attack direction+0x180. Use that captured direction for ordinary player hits, not a later held/facing input. An explicit direction operand overrides it; with no attacker,0x46118–0x4612a uses the inverse-direction lookup of mob facing (preserves-1). Animation-facing selection is separate:0x40754 calls0x3ca04(target,attacker,0,true,4), which uses footprint/map geometry then0xaa2b4; equal absolute-axis components return-1 at0xaa322, so “face away from player” is not a universal substitute.

Travel input is32-abs(aligned_axis-current_axis): for direction1/3 use tileX*16+virtual14 arrangement and signed pixel+0x2c; otherwise tileY*16+virtual18 and signed pixel+0x2e (0x461a2–0x461f6). Speed input is8 for reaction4 before supported movement modifiers.0x45ab0 also quantizes requested travel at0x45c80–0x45c9e, calls0x3fd58 for collision-derived distance0x45cc0, subtracts the quantization discrepancy0x45cc4–0x45cd0, and starts via virtual134 at0x45d0e. Already-moving+179 takes a separate continuation path. Equivalence of this complete startup/collision path to the current native shared movement solver is not established by this bounded audit. Keep external reaction-completion input until that solver equivalence is proven; animation completion alone cannot honestly clear reaction4. This limitation was sent directly to Huygens with the concrete direction/alignment inputs.

## Hit presentation45660: exact RNG recipe and procedural line lifecycle (2026-09-08)

Read-only recovery for Huygens/parent. This is an implementation specification, NOT an implemented renderer or runtime verification. The following corrects the tentative description of recipe argument2 as an additive mode: it is actor group/layer2. These radial effects are kind11 procedural white lines, not PZF sprites and not PTC emitters.

### Entry and graphics option

45660 reads CGsSingleton<CMvGraphics>::ms_pSingleton through import17511c, then signed word+8. Zero returns at45682. Values<=1 skip the radial branch at456c4; values>1 execute it. Its critical argument is narrowed to u8; ANY nonzero value selects critical, not only1. There is no nominal-positive check inside45660. Shared45810 invokes it at45a62 when the attacker exists and target status21 did not reject the receive; incoming damage<=0 skips only the earlier reflect/leech block. Therefore an accepted shared zero-damage receive can still consume the radial RNG. Player override91510 has its separate earlier nonpositive rejection; do not bypass that override. Attackerless shared receives bypass presentation. The reaction/show flag passed as45660's fourth argument gates the subsequent3f160 callback at457bc, not radial creation.

Options apply38cdc copies SIGNED option byte+4 into Graphics+8 unchanged at38d56..38d64. Reset38d7c writes byte+4=3 at38d94, and calls apply at38e80. Constructor38eea..38ef4 resets the option block at application+24. Thus fresh original value is3. Values2 and3 both take this hit-FX branch, but setting2 is not an exact claim about the original default or other graphics effects. The proven mapping is raw saved option+4 -> Graphics+8; UI text labels for each raw value remain untraced. Proposed core input: explicit original graphics_effect_level:i32, default3 only for the recovered fresh-options context; replay loaded option values rather than infer them from renderer readiness.

### Recipe and mandatory random consumption

R is the shared gameplay generator bba0c. For quality>1:

1. shift=2+R(3) at4571a. This is a shared initial radial-offset exponent, NOT a random particle count.
2. Repeat exactly5 times for normal,6 for critical (457ae..457ba). Per iteration consume IN ORDER: angle=R(360) at45728; budget=(critical?90:50)+R(critical?91:51) at4574e; length=11+R(critical?12:6) at4575c or457ea; thickness=1+R(critical?5:3) at45766.
3. Construct one line using all four values. No intervening acceptance roll. Total direct radial consumption is21 normal or25 critical, including presentation after a zero-damage shared receive. The loop precedes original low-damage R(10) application44e04, and follows reflection/leech/special-designation processing. A renderer that cannot yet display a line must still produce/consume this recipe in that order. Do not additionally consume these draws inside rendering or replayed display refreshes.

Before the radial loop,456d4 can request a separate kind8 authored effect through8c7b8 when the passed attacker appearance/class identifier is greater than-1. Its sprite/resource mapping is separate from the line recipe; do not substitute this identifier for a radial sprite. The bounded kind11 path8c654 has no pool exhaustion/visibility/capacity predicate controlling the caller's draws: each iteration's four draws precede the call, factory8bcec dispatches kind11 via8bd7c->8c0ca, performs direct zero-filled allocation0x6c, then48130->4810c->88038. Its ordinary base initialization, integer division, field setters, identity registration and coordinate setup do not add RNG. Allocation failure is an exception/failure path, not a proven graceful skip or a different requested particle count. Proposed support boundary is normal successful original construction; no claim of heap-failure emulation.

### Exact integer positions and fields

Let H=signed actor halfword+3a plus virtual+64, except embedded table-loader virtual+1c(-1)==6 contributes0 instead of virtual+64. Mob virtual64=87950->87934 returns negative signed current PZF frame+10 (top offset), or0 for no current frame. Player virtual64=97440 returns signed cached byte+6ba. Do not substitute full decoded bitmap height. Original actor position uses signed16 world+2c/+2e.

SIN100 is afcec, COS100(a)=SIN100(90-a) atafd20. SIN100 normalizes negatives by adding360, negates the180-degree-reflected value for angles>180, and reflects angles>90 through180-angle. Quarter-wave table at16e778 is exactly:

```text
0,2,3,5,7,9,10,12,14,16,17,19,21,22,24,26,28,29,31,33,34,36,37,39,41,42,44,45,47,48,50,52,53,54,56,57,59,60,62,63,64,66,67,68,69,71,72,73,74,75,77,78,79,80,81,82,83,84,85,86,87,87,88,89,90,91,91,92,93,93,94,95,95,96,96,97,97,97,98,98,98,99,99,99,99,100,100,100,100,100,100
```

The values reach100, not128. Use integer shifts, not floating-point sine:

```text
x = worldX + ((COS100(angle) << shift) >> 7)
y = worldY - (H >> 1) + ((SIN100(angle) << shift) >> 7)
life = max(1, trunc_signed(budget / length))
```

Right shifts are arithmetic; factory stores x/y as16-bit coordinates.8c654's stack delta is0x34: incoming stack arguments are budget,length,thickness,0x00ffffff,group2. Its quotient is budget/length; budget is not per-tick velocity. Constructor stores+58=initial life and+24=i16 remaining.47dd4 stores+5c=i16 angle,+5e=i16 length,+60=i16 length,+62=i16 thickness,+64=0x00ffffff. Thus+5e is current line extent, and+60 is per-update extent increment. Fresh alpha byte+68 is0 from zero allocation. Group2 goes to original object byte+5; no draw-mode2 assignment occurs.

### Update and rendering

Kind11 vtable1771d4 has update slot+c=4864c and draw slot+10=48384. Generic882a4 admits kinds10..13 despite resource row-1. Under the ordinary unpaused update path it decrements positive remaining halfword+24 FIRST at882e8..882f2, invokes the specific update, then refreshes screen coordinates87968 (world minus camera, narrowed16-bit). Both generic and specific routines have the existing application+ c8 -> byte24 / script-manager+c pause gate; preserve those inputs rather than advance on display refresh.4864c updates only while original IsAlive3d220 reports remaining!=0: extent=i16(extent+length); alpha=u8(48+trunc_signed(207*remaining/max(initialLife,1))). No per-update RNG. At remaining0 it does not extend or update alpha; draw48384 also rejects not-alive. Original manager removal/free timing is outside this bounded recipe; a host can cease drawing at zero without claiming that final memory cleanup was reproduced.

Draw48384 computes dx=(signed extent*COS100(angle))>>7, dy=(signed extent*SIN100(angle))>>7. Origin is the particle's fixed screen position, subtracting its own signed height offset+3a from y. For j=-floor(thickness/2) through floor(thickness/2), inclusive, draw origin to origin+(dx,dy), adding j to x when dx<dy, otherwise to y. The comparison is SIGNED dx<dy, not abs(dx)<abs(dy). Inclusive count is2*floor(thickness/2)+1, so even requested thickness produces an extra line. The origin remains fixed while the endpoint extends. ARGB is(ubyte alpha<<24)|0x00ffffff.48384 calls ae714, which performs BeginAlpha, SetForegroundColor, line rasterizationadbac and EndAlpha. BeginAlpha6eba0 skips alpha setup for alpha0/255 and uses the alpha backend otherwise; this is not PZF additive mode2. Exact canvas line raster/blend backend parity remains a renderer integration task, not permission to invent additive semantics.

Proposed implementation: core emits a small deterministic HitLineRecipe containing group, origin, angle, shift/budget/length/thickness and initial life, using the shared RNG synchronously during receive. Parent maintains its exact line state on eligible object ticks and renders after world actor ordering appropriate to group2. Existing PTC scheduling/storage infrastructure can be reused only as infrastructure; PTC image spawning, random sampling, motion and blend semantics do not match this kind11 object. Supported high-quality recipes must consume the21/25 draws even before this native line producer is ready. Tests should verify seed endpoints, zero-damage shared receive versus rejected player receive, quality0/1 versus2/3, signed LUT/quadrants, thickness2=>3lines, lifetime quotient and decrement-before-extension, pause nonadvance, no RNG on redraw, and no additive-mode interpretation. No source edits/builds/device operations were performed for this evidence.

## Ordinary aligned death knock movement and facing closure — 2026-09-08

Read-only ARMv7 recovery for Huygens/parent, using disasm-thumb-range.py against z3-armv7.thin (SHA256 a8255f4f26d80f32f208906e41f517fb4e9591be9e4ff8b9e76930f81055da82). This extends the earlier knock-direction/integration-boundary follow-up: the bounded startup, displacement and stop recipe is now closed; equivalence to native movement/occupancy remains an integration requirement. No engine code, tests or device execution accompanied this evidence.

### Strict supported context and dispatch

The closed ordinary example is a non-slave ordinary mob death reaction4/action4, one-cell footprint, in-bounds aligned initial position (arrangement discrepancy0), initially not moving, requested travel32, explicit speed8, cardinal committed push direction, runtime layer1, slowdown byte+0x6bc=0 and additive movement bytes+0x3e/+0x3f=0. Movement admission and eligible actor updates must actually succeed. Static collision closure below additionally requires unoccupied destination attributes, no actor+0x1c0 bit0 override and AI getter!=16. These are explicit predicates, not claims that every first-map spawn or every live tick satisfies them. Larger footprints, already-moving startup, nonzero slowdown/additives, dynamic occupied cells, runtime layer2/bridge paths and exceptional admission/status contexts must retain their own recovered inputs or remain unsupported.

Mob vtable address point0x178794 resolves virtual+0x134 (word0x1788c8=0x40a5d) to movement initializer0x40a5c; virtual+0x150 (0x1788e4=0x408e1) to0x408e0 collision eligibility; virtual+0x1b8 (0x17894c=0x42af5) to admission0x42af4; virtual+0x138 to stop/reset0x429cc; virtual+0x78 to0x45ab0. A boolean returned by0x45ab0 is not itself a reaction-complete flag.

Death callback0x7c680–0x7c6a4 requests virtual+0x194(action4,lastAttacker,mode2,direction=-1); mob wrapper0x7ab0c invokes0x40754 then0x46070.0x460ca stores reaction4 at+0x4e0, mode2 yields32 at0x46134, and signed table0x16d3b1[action4] supplies8. Travel is32 minus the absolute arrangement-axis discrepancy at0x461a2–0x461f6; the bounded aligned example has discrepancy0.0x4626c calls0x45ab0 with face=-1 and the resolved push direction. Attacker-present push uses virtual+0x48=GetAttackDir0x3d354, the committed byte+0x180, not later input/facing. Explicit direction overrides it; attackerless direction uses inverse current facing at0x46118–0x4612a. Animation facing is separately resolved below.

### Admission and same-call startup

0x45afe calls virtual+0x1b8; rejection returns false at0x45fec. Positive+0x4e0 is preserved; nonpositive reaction becomes0 at0x45b08–0x45b14. Supplied face=-1 resolves to current+0x44, and pushdir=-1 to that face.0x45b3e invokes0x40070; positive reaction exits its relevant terrain branch at0x400bc–0x400be without ordinary turning/ice startup. This does not prove existing+0x6bc is zero.

For an initially stationary actor, positive reaction bypasses action-walk startup at0x45b4e–0x45b56. Speed is upper-capped at16 at0x45b80–0x45b8a. Continuations pass speed=-1 and reuse signed+0x3c when nonzero (0x45b94–0x45b9e). Explicit startup speed8 with+0x3c==0 clears+0x3e/+0x3f and stores8 into+0x3c/+0x3d at0x45bb0–0x45bc6. The slowdown path applies+0x6bc to positive speed with a floor of1; the vector below assumes slowdown0. Positive reaction bypasses ladder bias (0x45bfa–0x45c00), writes animation-state byte+3=0 via0x45ff8–0x4600c, and reaction4 skips the reaction3 trajectory branch0x45c46–0x45c76.

Stationary startup rounds requested travel upward to a16px multiple at0x45c80–0x45c9e, then0x45cc0 calls0x3fd58(direction,roundedTravel,reserve=true,currentCellX,currentCellY,offset0,finalFlag0).0x45cc4–0x45cd0 subtracts abs(roundedTravel-originalTravel) from permitted travel; aligned32 incurs no subtraction. Even permitted distance0 passes the positive-reaction gate0x45cf2–0x45cf8 and calls virtual+0x134 at0x45d0e.

Initializer0x40a5c accepts positive reaction even with distance0 (0x40a68–0x40a6e to0x40aac).0x40a7a–0x40ab4 establishes+0x179=1, +0x48=pushdir, +0x22=1, +0x4d8=u8(max(distance,0)), +0x4d4/+0x4d5=current cell and+0x4dc=0. Startup then continues directly into movement at0x45d1c: the first displacement occurs in this same call, not a later synthetic startup tick.

### Forward collision scan and exact static terrain boundary

For aligned32,0x3fd58 scans forward strips at distances1 then2, each16px. All transverse footprint cells in each strip must pass; the first failing strip ends the scan (0x3ff40–0x3ffb0). The one-cell case therefore permits exactly0,16 or32px. Positive reaction bypasses0x88588, which is called only when+0x4e0==0 at0x3feee–0x3fefe. Each strip cell calls virtual+0x150=0x408e0 with collision checking enabled and the forward distance.

0x408e0 uses import0x175298, CMvMap::IsOutRangeMap(direction,x,y,distance), and reads current/target GetMapAttrib from raw layer0. For non-player ordinary object type4, target safe-zone helper0x3e444 rejects `(attr & 0x19)==0x10`; target ladder helper0x46da8 rejects `(attr & 0x25)==4`. The ordinary runtime-layer1 path calls IS_MOVABLE_ATTR(false), import0x1752e0 to0x46e1c. It first checks KNOCKBOUND_CRASH_ATTR, import0x175290 to0x46dc4 (bits0x01 and0x08), then bit0x01; its ordinary result requires bit0x01 clear. This helper does not independently reject occupancy bits0xc0.

After ordinary terrain acceptance, enabled collision checking returns the inverse of0x3fc54. Terrain failure has exceptional actor+0x1c0 bit0 and AI-getter==16 overrides; those are excluded here. Runtime layer2 follows a distinct current-bridge/bridge/upstairs path and is not closed by this layer1 recipe. Do not silently substitute the native merged movable-attribute predicate, which includes occupancy bits, for the original terrain helper.

Dynamic helper0x3fc54 checks bounds and destination attributes. IS_OCCUPY_ATTR0x46df4 tests `(attr & 0xc0)!=0`. If clear, there is no dynamic obstruction and no object scan. If set,0x3fc54 invokes0xad70c with projected pixel position and camera; failure is blocking. It then uses0x8a6dc(actor,direction,distance), scanning the forward footprint edge with0x88e64's one-occupant-per-cell pointer and selecting the first nonnull occupant. No target, self, or a different runtime layer does not obstruct; another same-layer occupant blocks. The complete meaning/parity of0xad70c and dynamic reservation remains unclosed. Occupied cells require an explicit original-equivalent collision callback or unsupported result; neither all-overlap selection nor a guessed universal collision boolean is justified. Static unoccupied layer1 cells are decidable from bounds, raw attributes and the explicit ordinary exclusions above.

### Remaining distance, signed carry and deceleration

0x45d1c reads remaining byte+0x4d8; positive reaction uses signed carry+0x4dc, otherwise carry0. If+0x22==0 and remaining>0, it returns true without displacement. Remaining0 enters stop handling regardless of+0x22. With+0x22!=0 and remaining>0,0x45d52–0x45d72 computes candidate=effectiveSpeed+signedCarry, starts step=remaining, and replaces step with candidate only when candidate>0 AND remaining>candidate.0x45d74–0x45d7e caps step at16. Do not replace this with max(1,candidate): a nonpositive candidate leaves step=remaining before the16 cap.

The extra0x3fbe8 check at0x45d88–0x45dc6 occurs only when BOTH stored origin cell X differs from current X AND stored origin cell Y differs from current Y. This is AND, not OR; straight cardinal movement retains one coordinate and bypasses that recheck.0x881a0 applies directional pixel movement, including retained additive+0x3e/+0x3f values; those are zero in the bounded example.0x45de0–0x45dee stores remaining=max(0,remaining-step). Positive reaction decrements the carry at0x45e04–0x45e08, storing u8(oldSignedCarry-1).0x47330 IncreaseMovingCnt runs at0x45e16 and cycles+0x4db according to0x42774; this is not an independent fixed-duration death timer.

The resulting bounded displacement vectors, counting the initial startup call, are:

- Permitted32, speed8, slowdown0, initial carry0: **8,7,6,5,4,2px**, six displacement calls.
- Permitted16 with the same inputs: **8,7,1px**.
- Permitted0: no displacement, but reaction/moving state still initializes and waits for the stop condition.

After a displacement,0x45e0c branches to0x46026 without testing the stop condition again. Thus a final step that reaches remaining0 does not clear the reaction in that same call, even if the animation has already completed. These are per-admitted-call vectors, not guaranteed wall-clock schedules; pauses, admission, prior movement and modifiers remain actual inputs.

### Animation scheduling and actual counter clear

Character update0x441d0 advances the bound actor+0x14 animation state before movement. Its held-frame path0x443d4 to0x44248 sets+0x22=1 for types0..5 when+0x179!=0 and+0x4d8!=0, even without a frame change. Ordinary death movement therefore continues during the Mukaka clip's7-tick hold; it is not driven only by animation-frame changes. Existing world/modal/status admission gates still apply. Moving actors invoke0x45ab0 at0x442ca–0x442e6 with speed=-1, reusing+0x3c.

On a call entering with remaining0, reaction4 bypasses reaction2/3 collision-chain handlers at0x45e1e–0x45e24 and reaches0x45f90. Positive reaction with action3/4 and incomplete0x877dc(false) returns false at0x45fec, preserving movement and reaction. Once animation is complete,0x45fd2–0x45fe4 invokes virtual+0x138(1)=0x429cc.

0x429cc first updates height via virtual+0x14c and handles reserved/current occupancy.0x42a3c–0x42a72 clears+0x4db, +0x179, +0x3c/+0x3d/+0x3e/+0x3f, +0x4d8, +0x22, +0x4d4/+0x4d5, +0x4dc and+0x26/+0x27; it sets+0x48=-1 and+0x4e0=-1. The dead actor skips the alive-only arrangement correction at0x42a86, so this does not justify snapping the corpse through0x42ab0.

Automatic ordinary completion therefore means: an admitted movement call enters with remaining0, sees the required animation completion, and performs the actual stop/reset. Neither four elapsed ticks nor animation completion alone is sufficient.0x45ab0 can return true after displacement or stop, and false while waiting for animation; inspect lifecycle state rather than treating its bool as completion. Mob death phase1 can then observe reaction<=0 AND0x877dc(false). The previously recovered phase2/corpse timer remains a separate later stage.

### Facing helper0x3ca04 and action-setter fallback

0x40754 calls0x3ca04(dyingActor,attacker,0,true,4) for death animation facing. Attackerless0x40754 uses prior facing without that helper; a null target inside0x3ca04 returns-1. The helper reads both actors' cell coordinates, footprint widths/heights and map dimensions. Initial signed gaps are dx=dyingX-attackerX and dy=dyingY-attackerY. For each axis it considers footprint edge gaps, replacing the current gap only when the replacement has strictly smaller absolute value; equal magnitude retains the earlier signed gap.

For axis positions A/B, footprint sizes wa/wb and mapSize: lowerA=A-floor((wa-1)/2), upperB=min(B+floor(wb/2),mapSize). The first candidate is lowerA-upperB if lowerA>=0, otherwise upperB. Preserve that negative-lower-edge branch literally; it is not a license to simplify it to a clamped subtraction. The second candidate is min(A+floor(wa/2),mapSize)-max(B-floor((wb-1)/2),0). Each candidate is considered with the strict absolute-magnitude comparison. The final gaps feed0xaa2b4(dx,dy,0,true), selected by the stack argument4.

For the bounded in-bounds one-cell context, the gaps reduce to the initial coordinate differences. Equal absolute components return-1 at0xaa322, without RNG. Otherwise dominant x chooses West3 when dx>0, East1 otherwise; dominant y chooses North0 when dy>0, South2 otherwise. This faces toward the attacker and is independent of the committed knock direction. Action setter0x886a4 resolves direction-1 at0x886c8–0x886d4 to existing facing when it is not-1, otherwise South2. Do not add a random tie or nearest-target rule. Larger-footprint/border behavior must retain the edge-gap arithmetic above rather than extend the one-cell shortcut by assumption.

### Bounded integration handoff

Supply admission, alignment, prior movement, retained speed/additives/slowdown, runtime layer and collision context explicitly. For the closed stationary aligned layer1 path, scan the forward strips, initialize even at zero allowed travel, execute the first step immediately, preserve signed carry and remaining distance, and enter stop only on a later call already at zero. Stop requires the animation gate and performs counter/reaction cleanup; death phases remain separate. The static collision recipe is closed, while dynamic occupied-cell viewport/reservation and layer2 equivalence remain explicit unsupported boundaries. The detailed closure was sent to parent for Huygens, and parent confirmed relay; this document is the durable source handoff.

## Kind11 line backend: RGB565 alpha, clipping and raster coverage — 2026-09-08

Read-only follow-up to the procedural hit-line recipe. Re-decoded0x48384,0xae714,0x6eba0/0x6ebc8,0xaee3c,0xadbac,0xacdcc and attribute helpers against z3-armv7.thin. No code edits, builds, simulator or device actions. Arithmetic examples below are calculated from the recovered instructions, not live screenshots. Halley owns the pure lifecycle/endpoints; this section addresses the parent's destination-dependent renderer.

### Call order and retained alpha state

Kind11 draw0x48384 emits each thickness-offset line through0xae714 at0x4840c. That wrapper calls BeginAlpha at0xae730, SetForegroundColor at0xae73c, raster0xadbac at0xae74a, then EndAlpha at0xae756. Each parallel line gets this complete sequence; do not batch a thick shape into a different coverage/blend primitive.

BeginAlpha0x6eba0 does nothing when graphics word+0x38==2. Otherwise it extracts alpha=ARGB>>24; ONLY alpha1..254 writes backend attribute4 at0x6ebbe–0x6ebc2. Alpha0 and255 both leave the previous backend alpha unchanged. EndAlpha0x6ebc8, unless the same word==2, writes attribute4=255 and attribute5=0 (0x6ebd4–0x6ebe4); it does not restore a stacked previous alpha. Attribute setter0xd7030 selector4 stores a word at backend+0x20; selector5 stores backend+0x2c. Backend initialization0xd6ef0 sets alpha255 at0xd6f10–0xd6f14, and graphics constructor0xad35a initializes graphics additive byte+0x44=0.

Thus, under the ordinary initialized/non-format2 state and between completed ae714 calls, input alpha0 and255 both rasterize with alpha255. Input alpha0 is NOT transparency, and neither endpoint means a separate opaque shortcut here. If preceding external state installed a different alpha, input0/255 inherits it for the first line; subsequent EndAlpha resets255. Preserve or explicitly bound that state dependency rather than globally interpreting ARGB alpha0 as transparent. The graphics+0x38 format classification is distinct from additive byte+0x44; neither is a PZF raster opcode.

SetForegroundColor0xaee3c treats input<0x10000 as already-packed native color. Otherwise it extracts RGB bytes, ignores the high alpha byte and converts via0xd66e0: ((R>>3)<<11)|((G>>2)<<5)|(B>>3). It writes attribute1/backend+0x14. Kind11's0x00ffffff or alpha-prefixed white therefore becomes0xffff in both cases. Alpha0 does not zero the foreground color.

### Exact ordinary blend and distinct additive branch

0xadbac reads attribute1 at0xadc26–0xadc38 and attribute4 at0xadc3e–0xadc44. Alpha is narrowed to its low byte a; complement is low-byte bitwise NOT, i.e.255-a (0xadc4c–0xadc52). It reads graphics byte+0x44 independently at0xadc30. For byte44==0 and a!=0, each stored RGB565 channel is:

```text
Rout = (Rsrc*a + Rdst*(255-a)) >> 8
Gout = (Gsrc*a + Gdst*(255-a)) >> 8
Bout = (Bsrc*a + Bdst*(255-a)) >> 8
pixel = (Rout<<11) | (Gout<<5) | Bout
```

R/B are5-bit channels; G is the FULL6-bit channel(mask0x3f). X-major implementation0xadd02–0xadd72, Y-major0xade68–0xadedc. Products are combined BEFORE shifting. This divides by256, not255, and uses destination weight255-a, not256-a. Do not substitute CoreGraphics source-over, floating RGBA blending, a PZF channel operation, or a green-bit-clearing RGB555 helper.

The raw rasterizer's a==0 branch instead stores foreground directly (0xadd84–0xadda4 /0xadee8–0xadf0c). That branch is reachable through explicit backend state0; it is NOT what ordinary input ARGB alpha0 does through BeginAlpha. Raw a255 has no opaque bypass: white gives channels30,62,30 =>0xf7de, independent of destination. White over white with any nonzero a also produces0xf7de due to total weight255. Raw a0 writes0xffff.

If graphics byte44!=0,0xadc70–0xadcec /0xaddd8–0xade58 instead performs channel-saturating ADDITION: min(channelMax,D+((S*a)>>8)), with maxima31/63/31. Raw a0 then contributeszero and preserves destination. This is a real separate line-backend branch; the kind11 producer does not set it, and the ordinary constructor initializes it false. Do not turn on additive blending merely because these objects are hit sparks, nor assume the byte cannot be changed by other graphics state.

Calculated white-line vectors for the ordinary nonadditive raw raster backend:

| Raw backend a | destination0x0000 | destination0xffff | destination0x07e0 |
| --- | --- | --- | --- |
|0|0xffff|0xffff|0xffff|
|1|0x0000|0xf7de|0x07c0|
|48|0x2965|0xf7de|0x2fc5|
|128|0x7bef|0xf7de|0x7fcf|
|254|0xf7de|0xf7de|0xf7de|
|255|0xf7de|0xf7de|0xf7de|

For ae714 input alpha0/255 with normal prior state, use the raw255 row, not the raw0 row. Overlapping lines blend repeatedly in call order, including overlapping pixels from the inclusive thickness expansion.

### Clip before raster, including point behavior

0xadbc8 first calls0xacdcc with mutable integer endpoints. If ORIGINAL dx==0 ANDdy==0,0xacdf2–0xacdf6 rejects immediately: a zero-length line draws no pixel, even inside the clip. The active inclusive clip is surface signed16 fields+0x48/+0x4a for left/top and width/height+0x4c/+0x4e, giving right=left+width-1,bottom=top+height-1.0xad750 later forms the RGB565 address with2*x and the surface's y-offset/row stride. Draw against the destination world canvas, not a standalone RGBA layer with later alpha compositing.

Axis-aligned lines use direct inclusive interval rejection/clamping at0xace18–0xaced8. For both deltas nonzero,0xaceda–0xacfa8 clips a signed16.16 parameter interval initially[0,65536], processing left,right,top,bottom in that order. For each boundary(p,q): (-dx,x0-left),(dx,right-x0),(-dy,y0-top),(dy,bottom-y0), compute r=trunc_signed((q<<16)/p). If p<0, reject when r>tExit, otherwise tEnter=max(tEnter,r). If p>=0, reject when r<tEnter, otherwise tExit=min(tExit,r). Endpoints become originalStart + ((delta*t +0x8000)>>16), arithmetic right shift. Retain32-bit intermediate wrapping if implementing the exact machine contract; don't substitute float clipping and then claim identical pixels.

A nonzero original line clipped to a single point can still draw that point: the backend does not repeat the original zero-length rejection after clipping. Clip-first rounding changes the line's subsequent raster phase; rasterizing the unbounded original line and discarding outside pixels is not guaranteed equivalent.

### Raster coverage / tie policy

0xadbd2–0xadc22 obtains the clipped starting pixel, abs(dx),abs(dy), signed horizontal pointer step and signed row step. It chooses X-major when abs(dx)>=abs(dy), else Y-major. The major loop draws inclusively through major distance, i.e. major+1 stores. No antialiasing, fractional endpoint coverage, caps or stroke joins occur.

Both branches use unsigned-magnitude16.16 slope=floor((minor<<16)/max(major,1)), a minor progress accumulator initialized-32767, and a virtual minor counter0. Before each store, if accumulator>(minorCounter<<16), advance the pointer one SIGNED minor step and increment minorCounter. Then add slope; store the pixel and advance one signed major step unless at the final iteration. The source encodes the virtual counter as the initial minor coordinate plus positive progress even for negative physical direction; preserve signed pointer direction separately. Equivalent bounded-coordinate sample rule is minorProgress(i)=floor((i*slope+32768)/65536), major index i=0..major. Use X-major on a tie.

For example unclipped(0,0)->(2,1) stores(0,0),(1,1),(2,1); reversing endpoints stores(2,1),(1,0),(0,0). Direction changes tie coverage, so don't sort endpoints to canonical order or replace this with a platform line primitive. Preserve the producer's original endpoint order and repeated thickness-line order.

Minimum renderer policy: retain explicit normal graphics state (format!=2, additive=false, prior alpha255), execute source clip and inclusive fixed-point coverage for every returned line, convert white toRGB565, blend against the current RGB565 destination with the channel formula, then reproduce EndAlpha's reset. If exposing other graphics states, carry them explicitly. Test original point rejection versus clipped point, both major axes and all direction signs, reversed tie cases, inclusive clip edges, alpha0/255 retained-state behavior, white-on-white rounding, full green6-bit preservation and overlapping lines. These are recommended renderer tests; no code/tests were modified in this read-only pass.

## Larger first-map facing, occupied viewport and arrangement offsets — 2026-09-08

Follow-up disassembly against the same ARMv7 binary closes the prior one-cell facing and occupied viewport-predicate boundaries. This supplies implementation inputs; it does not assert native occupancy reservations or current renderer camera/surface state already match the original. No engine code changed.

### Arrangement: odd dimension8, even dimension15; push-axis equality

Mob/player vtable relocations0x1787a8/0x178f24 resolve virtual+0x14 to CMvCharacter::CalcArrangeOffsetPosX0x3e4b4;0x1787ac/0x178f28 resolve virtual+0x18 to CalcArrangeOffsetPosY0x3e840. X calls virtual+0x88 for width, tests bit0 at0x3e4c0, returns15 for even width and8 for odd (0x3e4c6–0x3e4c8). Y calls virtual+0x8c and identically returns15 for even height,8 for odd at0x3e84c–0x3e854. Neither returns0 for width/height1.

Existing body-size evidence gives player and Watering1x1, Mukaka/Mukuku2x1. Consequently their arrangement positions are respectively `(16*cellX+8,16*cellY+8)` and `(16*cellX+15,16*cellY+8)`.0x461a2–0x461b6 selects X for push directions1/3, Y otherwise.0x461b8–0x461e6 computes that cell-axis*16 plus the virtual arrangement offset, narrows it to signed16, then reads signed16 actor world+0x2c or+0x2e.0x461ea–0x461f6 subtracts the absolute difference from requested32. Thus exact32 travel requires equality on the push axis; a stricter two-axis aligned admission is a host limitation, not this source predicate. Cell-origin world coordinates do not qualify: width1/height1 at the origin requests24; width2 at its horizontal cell origin requests17. This is a conditional arithmetic result, not a claim that original map placement actually uses cell origins. Do not silently move native spawn coordinates merely to make the bounded32 case apply.

### Full footprint facing and first-map simplification

0x3ca04 was re-read through0x3cbb8. It uses unsigned actor cell bytes+0x2a/+0x2b, virtual+0x88/+0x8c dimensions, and world+0x214 map descriptor word+0xc/+0x10 bounds (0x3ca5e–0x3ca72). For each axis initialize gap=A-B, where A is dying actor, B is attacker. Compute candidates in this order, accepting each only if its absolute value is STRICTLY smaller than the currently retained gap:

```text
lowerA = A - ((sizeA - 1) >> 1)
upperB = min(B + (sizeB >> 1), mapSize)
candidate1 = lowerA >= 0 ? lowerA - upperB : upperB
candidate2 = min(A + (sizeA >> 1), mapSize)
             - max(B - ((sizeB - 1) >> 1), 0)
```

Shifts are arithmetic. The lowerA<0 branch really leaves upperB positive; preserve it. Upper clipping uses mapSize itself, not mapSize-1. X candidate1/strict comparison is0x3ca74–0x3cab4, candidate2 is0x3cab6–0x3cafa; Y equivalents are0x3cafc–0x3cb4c and0x3cb4e–0x3cb96. This closes arbitrary supported positive footprint dimensions without a guessed center/radius approximation.

For actual in-bounds Mukaka/Mukuku2x1 dying actors versus a player1x1: dx starts A.x-B.x; if dx<0 it becomes dx+1, otherwise remains dx. dy remains A.y-B.y. Watering1x1 retains both raw gaps. This asymmetry follows the positive-side extra cell in width2. For example A=(10,10), B=(12,11): Mukaka gaps(-1,-1) tie, whereas Watering gaps(-2,-1) face East. A=(10,10), B=(11,10): Mukaka gaps(0,0) tie, whereas Watering faces East. With B=(9,10), Mukaka retains dx=1 and faces West. These are source-arithmetic golden cases, not executed runtime tests.

0x3cb98–0x3cba6 selects0xaa2b4(gapX,gapY,0,true) for argument4.0xaa2ec–0xaa326 compares absolute components: equal=>-1, larger X=>West3 for positive X/East1 for negative X, larger Y=>North0 for positive Y/South2 for negative Y. No RNG.0x886c8–0x886d4 action commit resolves-1 to existing facing, or South2 if existing facing is also-1. Animation facing remains distinct from knock direction.

### Occupied-cell viewport is inclusive point containment

0xad70c builds two TGXRECT values and calls import0x175944 (literal0xad74c plus PC0xad740+4), resolved by otool -Iv to GsCollision(TGXRECT&,TGXRECT&)0xaec60. It is not a sprite visibility test, a distance test, or a hidden graphics callback.0xaec62–0xaecb4 interprets all rectangle coordinates/extents as signed16, widens additions, and accepts touching edges: `A.x <= B.x+B.w && A.x+A.w >= B.x`, with the same inclusive conditions for Y. A zero-size rectangle is accepted when its point is on an edge.

Caller0x3fcb0–0x3fcfc passes r1=packed projected point, r2=0 (zero width AND height), r3=signed world+0xf2 cameraX, and stack argument=signed world+0xf4 cameraY. At0x3fcbe/0x3fcd2 it reads signed direction-pair table0x16d2dc, bytes `(0,-1),(1,0),(0,1),(-1,0)`. The exact point is:

```text
px = i16(u16(actor.worldX) + directionDx * distance)
py = i16(u16(actor.worldY) + directionDy * distance)
viewX = i16(world.cameraX_f2)
viewY = i16(world.cameraY_f4)
viewWidth = i16(Graphics.word48)
viewHeight = i16(Graphics.word3c + Graphics.word4c)
inside = viewX <= px && px <= viewX + viewWidth
      && viewY <= py && py <= viewY + viewHeight
```

CRITICAL unit detail: this pixel projection multiplies by distance unchanged, with NO factor16. The same distance passed to0x8a6dc/0x88e64 offsets occupancy CELLS. Do not repair the original's mixed units by projecting16*distance pixels. It projects the actor world anchor, not the particular transverse cell being checked, and adds no footprint width, sprite size, actor height or arrangement offset.0x3fd00 returns blocked when this test fails, before looking for a live occupancy pointer. Tests should cover each inclusive edge, one pixel outside, signed16 narrowing, and distance1/2 versus an invented16/32 projection.

### Viewport field provenance and host inputs

The object is CGsGraphics singleton (import0x175150 at the caller), not CMvGraphics effects-quality state.0xad72a–0xad73a constructs width from low16 of Graphics+0x48 and height from low16 of the word sum+0x3c plus+0x4c.0xacda0 refreshes dimensions:0xacdb2–0xacdc4 reads Graphics+8 screen-buffer pointer, its surface pointer at+0, surface width word+0 into Graphics+0x48, and surface height word+4 minus screen-buffer annunciator-height word+0x44 into Graphics+0x4c. Initialization0xad29c repeats this at0xad320–0xad332. The symbol CMv-independent CGcxScreenBuffer::SetAnnunciatorHeight0xaebdc stores its input at screen-buffer+0x44 and resets the clip using surface height minus that value.

Graphics initialization0xad350 stores an incoming stack operand into Graphics+0x3c at0xad366–0xad36a, before0xad29c/0xacda0. This pass does not invent a semantic label or universal zero default for that operand. Parent can supply the resulting original logical `viewWidth` and `viewHeight`, along with the actual original-equivalent world camera origin; this is sufficient for the predicate without emulating graphics internals. Physical display pixels, scaled UIKit bounds and a current clip rectangle are not automatic substitutes. This helper reads no clip rectangle. Determining whether a particular host viewport is equivalent, or recovering all callers/defaults of the+0x3c initialization operand, remains separate from the now-exact containment formula.

### Occupancy lookup order, larger edge scans and correction to evaluation order

0x408e0 first checks bounds, current/target attributes and non-player safe-zone/ladder exclusions. If enabled, it evaluates0x3fc54 at0x40986–0x4099a BEFORE the layer-specific movable-terrain helper at0x4099c onward. The earlier section's wording “after terrain acceptance” describes the final logical conjunction, not instruction evaluation order; retain this correction if callbacks have observable reads. Accepted ordinary terrain ultimately returns occupancyResult XOR1 at0x409f0–0x409f6.

0x3fc54 tests occupied bits via0x46df4; clear bits return unobstructed. Set bits require the viewport predicate, then0x8a6dc(actor,direction,distance).0x8a6f4–0x8a726 forms left=x-((w-1)>>1), top=y-((h-1)>>1). The direction table at0x8a72a selects North: start(left,top), width w,height1; East: start(x+(w>>1),top), width1,height h; South: start(left,y+(h>>1)), width w,height1; West: start(left,top), width1,height h.0x8a756–0x8a792 scans rows then columns, adding the direction*distance through0x88e64, and returns immediately on the FIRST nonnull pointer at0x8a77e/0x8a794. For Mukaka2x1, N/S check two cells left-to-right; E/W one cell. Watering1x1 checks one in every direction.

0x88e64 applies direction*distance at0x88e82–0x88e96, rejects out-of-range through0x88d8c, translates to occupancy-grid coordinates through0x88d30, and returns exactly cell+8 at0x88ec8–0x88edc.0x3fd14–0x3fd28 then returns unobstructed for null, self or a different signed runtime-layer byte+5, blocked for another same-layer pointer. It does NOT continue scanning after the first pointer happens to be self or another layer. A later same-layer actor behind that first pointer cannot be substituted by a nearest/all-overlap/filter-first search. Reuse the already recovered original registration/rebuild ordering and one-occupant-per-cell resolution, including last registered ordinary actor winning; this helper does not independently check occupant HP/alive or general combat target eligibility.

These results remove the unknown meaning of0xad70c and the larger-footprint facing limitation. Remaining host obligations are original-equivalent occupancy construction/reservation, world camera/logical graphics extents, movement admission and the already declared special/layer2 contexts. They are not reasons to hardcode viewport success, one-cell footprints or zero arrangement offsets. Both urgent viewport/facing and arrangement handoffs were sent to parent for relay to Huygens.

## Original graphics viewport initialization and camera origin — 2026-09-08

The previously unknown Graphics+0x3c initializer operand is concretely ZERO in the game construction chain.0x5d07c allocates0x54 bytes;0x5d086 sets r1=0,0x5d08e stores0 as the fifth stack argument,0x5d090 copies0 to r2,0x5d092 establishes r3=1, and0x5d094 calls0xad4ac. That wrapper forwards the fifth argument at0xad4b2–0xad4c0 to0xad3f8;0xad44c–0xad45c forwards it to0xad350;0xad366–0xad36a writes Graphics+0x3c=0. This is setter-chain evidence, not allocation-based inference.

The dimension refresh0xacda0 sets r1=0 at0xacda8, loads the Graphics+8 screen-buffer pointer, and calls import0x175924 at0xacdb0. Literal0xacdc8 plus PC0xacdaa+4 resolves that import to CGcxScreenBuffer::SetAnnunciatorHeight0xaebdc. It explicitly writes screen-buffer+0x44=0 before0xacdb2–0xacdc4 caches surface width into Graphics+0x48 and surface height minus annunciator height into+0x4c.0xad374 executes this refresh after initialization0xad29c. Thus for the original480x320 surface, Graphics+0x48=480, +0x4c=320, +0x3c=0 and occupied-cell viewport extent is exactly480x320. No HUD strip is subtracted. The later0xad382 call is import0x17591c SetClipRect(null), not another annunciator setter.

Surface dimensions themselves originate from0xd72f8: if absent it invokes0xd88e0 and0xd8898 for platform dimensions and passes them to0xd70e8, which stores width/height at surface+0/+4 (0xd70fa–0xd70fc). Therefore this result is specifically the requested480x320 runtime, not an assertion that the graphics abstraction hardcodes those dimensions for every platform. It must not use expanded UIKit dimensions as the original combat viewport.

World camera+0xf2/+0xf4 generation is also concrete.0x69f10 calls the axis setters0x69e78 and0x69ec0. With W=Graphics+0x48, H=Graphics+0x3c+Graphics+0x4c, cols/rows from world+0x214 descriptor+0xc/+0x10:

```text
cameraX = i16(max(0, min(targetX - (W >> 1), cols*16 - W)))
cameraY = i16(max(0, min(targetY - (H >> 1) + 1, rows*16 + 1 - H)))
```

The upper clamp precedes the lower clamp, so maps smaller than the viewport produce0. Y's two+1 terms are explicit0x69ed6 and0x69edc; do not use a generic symmetric center clamp.0x69ea8/0x69ef8 store the signed16 camera fields, set changed byte+0x104 when differing, and derive cell-cull bytes+0xf0/+0xf1 as max(0,(signedStoredCamera-15)>>4). These cull bytes are not the pixel camera origin consumed by0x3fc54.

0x6bf98 reads world+0x14 camera-target actor. When nonnull,0x6bfce–0x6bfd8 passes signed actor world+0x2c/+0x2e to0x69f10. Its type0..5/+0x17b/status0x2a branch at0x6bfaa–0x6bfcc can skip this follow update; do not erase that exception. Null target retains the existing origin. Fixed camera0x69f2c converts cell operands to cell*16+8 before0x69f10; parent already owns script-target selection/restoration. Player placement path0x92b08–0x92b12 also initializes camera from player signed world coordinates. This establishes camera semantics, not a live numeric origin for an unspecified map/tick or proof of all camera scheduling gates.

Parent integration can now supply original logical W480/H320 and the original-equivalent f2/f4 from these setters, independently of expanded presentation. The occupied viewport predicate remains inclusive through cameraX+480/cameraY+320, with signed16 projected point and the previously documented unscaled distance operand. Handoff sent to parent for Huygens; no engine edits, builds or device actions.


## Mob receive override and reaction startup boundary — 2026-09-08

Bounded read-only follow-up for Huygens; Gauss owns nonlethal AI. Re-decoded original receive0x7ab8c, reaction wrapper0x7ab0c, shared startup0x46070, reset0x44bbc and attack-result routing0x41870. No code changes.

At0x7aba2–0x7abb6, AI getter virtual178 equal4 writes actor+0x6b4=1. Other AI values do not take this write. At0x7abba, the test is damage==0, NOT damage<=0: exactly zero invokes virtual19c=0x44bbc before shared receive.0x44bc0–0x44bc8 writes reaction+0x4e0=-1 and calls0x44b38, which creates a presentation object through0x8c8bc, sets its byte+0x3f=5 and halfword+0x24=9. This reset does not itself clear actor moving+0x179, stop its animation or commit action0. The presentation object's9 is not an actor hurt cooldown. Negative damage takes the same override branch as positive damage: if embedded table loader virtual1c(-1)==6,0x7abe4–0x7abea writes actor+0x4c=13 and+0x50=RGB565(255,255,255). Otherwise that branch changes neither field.

0x7abec–0x7abfe forwards nominal damage, attacker, low-byte critical and all three trailing inputs unchanged into0x45810 (the final two narrowed to bytes). Override mutations precede shared status21 rejection. Shared0x431e4 called by receive removes status4, and removes status1b only when actor+0x4eb==0 (0x431e8–0x43210). Presentation0x45660 is radial/effect work, not a generic hurt-action commit. Therefore do not assign action3 simply because receive ran.

For an actual reaction request,0x7ab0c rejects in order IsDoNotKnockStatus(), IsResKnockDown(requestedMoveType), IsFixed(), then IsHatching() only when virtual28 IsAlive() is true. Import identities confirmed with otool -Iv:0x17523c,0x175248,0x175244,0x175708 respectively. When admitted,0x7ab58–0x7ab6e calls0x40754(target,requestedAction,attacker) BEFORE0x46070(target,requestedAction,attacker,mode,explicitDirection). Keep these guards explicit; accepting damage does not imply accepting knock.

Startup0x46070 has another ordering-sensitive gate: global byte4 values0x82/0x88 with existing reaction>0 return at0x462a4, after the wrapper has already called0x40754. Otherwise existing reaction<=0 invokes virtual138(1), virtual9c(), virtuala4() at0x460a6–0x460c4; existing positive reaction bypasses those initial resets.0x460ca writes requested reaction; reaction==-1 goes to its special tail. Nonnegative ordinary requests clear+0x6b8 and call virtual9c()/virtuala4() again at0x460d2–0x460ea. Preserve call ordering rather than replacing all cases with an unconditional constructor reset. Explicit direction wins; otherwise attacker virtual48 committed attack direction is used, or inverse current target facing when attacker absent. Nonnegative mode becomes mode*16 pixels; negative mode selects the signed reaction-indexed distance table (0x4612e–0x4613e). Speed is separately reaction-indexed at0x46142–0x46146. The existing movement closure supplies immediate movement and stop mechanics; reaction is not a decrementing duration.

Crucial integration boundary:0x418b2 calls target receive first. Only a nonzero result and enabled trailing knock flag dispatch attacker virtual158(target,critical,explicitDirection) at0x418c8–0x418d6. The base KnockProcWhenAttack0x47114 is a no-op; use the actual player override, not that base function and not an invented universal action3/mode. A failed receive has a separate attacker-kind5 branch at0x418da–0x4191c; it is not ordinary human-player success handling. This bounded follow-up does not claim the player's virtual158 selection policy is closed. Resolve that override before choosing a nonlethal action/mode; AI scheduling remains Gauss's scope.

## Nonlethal mob reactions and AI0/2 basic attack cadence — 2026-09-08

Read-only source handoff; no engine changes. This closes the ordinary receive wrapper, player reaction selection, concrete mob crash getters and basic cooldown. Complete autonomous pursuit/special-skill behavior and reaction2/3 collision-chain/trajectory parity are not asserted by the basic path.

### Receive versus subsequent reaction selection

Mob receive virtual+0x190=0x7ab8c forwards to shared0x45810 at0x7abfe. Before that, AI getter4 sets override+0x6b4=1 (0x7abb0–0x7abb6); zero nominal damage calls virtual+0x19c=0x44bbc, which stores reaction+0x4e0=-1 and invokes0x44b38. Nonzero damage with loader LoadType6 sets presentation word+0x4c=13 and color at+0x50. AI0/2, LoadType0 do not take either exceptional positive-damage branch. Shared receive retains the already recovered status21 rejection, attribution, reflection/leech RNG, presentation RNG, low-damage reroll and HP write ordering. Positive nominal input returns success; success alone does not imply the target survived.

For player attacks,0x418b2 invokes receive before0x418c8–0x418d6 calls attacker virtual+0x158=0x94428 when the caller enables knock handling.0x9443e–0x94448 rechecks target alive AFTER HP application; dead targets skip this nonlethal callback. Critical selects reaction3 directly via0x94506/0x944ea, without the normal selection rolls. For noncritical, player byte+0x17d NONZERO selects reaction1 at0x9444c–0x94452/0x944ee. When that byte is zero, initial rate pair is Balance[0x66+class] for reaction3 and Balance[0x62+class] for reaction2.0x94470's combo predicate replaces them with Balance[0x6e+class]/Balance[0x6a+class]; otherwise0x94492's predicate can replace them with Balance[0x76+class]/Balance[0x72+class]. These predicates must use the existing recovered combo context; this section does not assign new names or assume first-combo membership. Loaders are0x8eac0/0x8eae8,0x8ea70/0x8ea98,0x8ea20/0x8ea48 respectively.

0x944a6–0x944ae modifies the first rate through stat32 helper0x3f6f0 with percent=true. Active GameUI+0x1130 adds Balance[0xbb] via0x8e9cc; ordinary inactive mode adds nothing. Consume1+R(100) at0x944d0: rate>=roll selects reaction3. Only if it fails, consume1+R(100) at0x944dc: secondRate>=roll selects reaction2, otherwise reaction1. Even zero rate consumes its eligible roll.0x944f0–0x94502 requests victim virtual+0x194(reaction,player,travelMode=-1,explicitDirectionFromCaller). Fresh shipped Balance pairs, classes0..3: default first[5,10,20,15], second[0,5,15,10]; first override first[60,60,60,60], second[20,20,30,30]; second override first[60,60,30,50], second[40,20,10,20]. These were directly decompressed from the shipped XlsBalance.zt1 GXL records, not guessed chances.

### Mob reaction admission, action and default travel

0x7ab0c rejects in order: IsDoNotKnockStatus (import0x17523c), IsResKnockDown(reaction) (0x175248), IsFixed (0x175244), then alive AND IsHatching (0x175708). The IsResKnockDown helper0x3e688 only rolls when alive and reaction<=2; it reads embedded loader+0x2c and rejects if value>=1+R(100), even when the value is zero. Mob loader addresspoint0x178998+0x2c=0x798e0 thunk to0x798e8, reading XlsChar column6, raw offset25. Shipped rows1/2 resistance40, row5 resistance30. Reaction3/4 bypass this particular resistance roll; other guards still apply. IsDoNotKnockStatus0x3e754 includes its imported predicate plus statuses0x29,0x20,0x21; no guessed status labels/defaults are supplied.

After admission,0x40754 chooses facing with0x3ca04 and commits action3 for reactions1/2, action4 for reactions3/4, loop=false.0x46070 stores reaction, cancels basic/skill channels, and chooses default travel when mode=-1 from signed table0x16d3ac: reaction1=7,2=16,3=48,4=32. Signed speed table0x16d3b1:1=7,2=8,3=10,4=8. Explicit nonnegative travel mode becomes mode<<4. Push direction, arrangement discrepancy and collision follow the previously recovered source. Reaction1 additionally checks0x87b20 at0x460ec–0x460fc. Reaction3 runs two body-size-indexed trajectory RNG draws at0x46224 and0x4623c and initializes0x87b98; reactions2/3 have extra movement-stop collision-chain handling. Do not apply the pure reaction4 displacement/completion model to all nonlethal reactions.0x46070 also has global-mode0x82/0x88 behavior for an already positive reaction. Those exceptional branches remain explicit contexts until implemented from their own source.

### Concrete basic contact getters and first-map data

Mob embedded-loader addresspoint0x178998 has crash1 slot+4=0x79c24 thunk to0x79c2c; crash2+8=0x79bcc to0x79bd4; crash3+0xc=0x79b74 to0x79b7c. Ordinary getters read XlsChar columns11/12/13 respectively. Their skill-active matching branch uses other getters and remains outside ordinary basic contact. Gap+0x10 at0x1789a8 relocates to default LoadCrashGap0x470b8=1.0x42d40–0x42d90 passes these values to shared0x42bb4; original GXL getter0xba514 sign-extends type0 bytes (0xba57a), despite native typed raw accessors exposing u8.

Direct shipped XlsChar.zt1 rows1/2: shape column10/raw30=73, crashes raw32..34=[1,255,255], thus signed[1,-1,-1]. Row5: shape55, crashes[-1,-1,-1]. Shared0x42bb4's frame0/1 alias and terminal normalization still apply; do not label all mobs terminal-frame hitters.0x79a60 uses checkOnly=false and ordinary mode1/current-facing collection through0x3ced4. A remembered target can take0x44848 first; full parity retains that branch. Returned live targets use0x4390c(scale100), element0x41fe4, critical0x417b4, final0x3f800, then virtual+0x170 receive transaction. Target null/dead aborts that loop rather than being a fabricated successful contact. The AI6-specific post-scan0x7954c branch is irrelevant to AI0/2.

### Basic cooldown and decision ordering

Mob AI virtual+0x100=0x7ae58 is reached from0x7a870–0x7a878 only when actor+0x179==0 and enabled byte+0x20!=0, after shared character update0x441d0 and the mob's pause/global/live gates. Its ordered decisions include0x78ff0,0x42da0, virtual+0x74 reset, virtual+0x124=0x7a084,0x790c0,0x7adf8,virtual+0x114=0x79cfc, acquisition/status checks, then helpers+0x11c/+0x120/+0x118, skill+0x108, basic+0x104 and movement+0x110. Early handled results suppress later decisions. This is not a per-render unconditional attack loop.

Basic decision0x7a174 rejects0x78d4c's qualifying skill-weight sum>99, nonpositive virtual+0xd0 range, dead actor and passive bit+0x1c0&2. For AI0, a last-attacker pointer+0x138 clears that passive bit at0x7a1a4–0x7a1b4, and AI0 requires either last-attacker or candidate+0x6c at0x7a1d0–0x7a1dc. AI2 skips that dependency. Range virtual+0xd0=0x799e4 calls0x430a4 (XlsChar column21, raw44; rows1/2/5=5), adds status0x2b signed payload if present, and adds4 when positive and last-attacker exists. It resolves shape+stat26 and uses0x3d084 to choose attack-facing/collect targets; that routine tries candidate/last-attacker facing first, then permitted remaining cardinal directions in0,1,2,3 order, not nearest-distance guessing. A successful basic decision calls virtual+0x188=0x7ace4.

0x7ace4 first checks virtual+0x1b4=0x42fbc. That admission rejects basic-active+0x17a, dead, passive bit2, imported do-not-attack predicate, moving+0x179 and actions3/4. Actions0/1 are eligible; other actions require status0x2a or0x877dc(false). After admission,0x78f50 rejects new launch while+0x6e8!=0. At zero, ordinary AI0/2 loads XlsChar column20 through0x78f00, stores+0x6e8 and returns1. Rows1/2/5 raw42 u16 are all24. Status0x29 can percent-scale this value at0x78f26–0x78f46; absent that status it remains24. AI3's alternate+0x6ec timer is separate.

On launch0x7ad18–0x7ad28 commits action2, then0x3e970 records attack direction+0x180, arms+0x17a/+0x17d via0x3c24c and clears previous-contact+0x6be. If cooldown blocks launch,0x7ad00–0x7ad16 returns TRUE for LoadType!=6, including the first-map ordinary LoadType0: the decision is handled without a new attack animation. Do not equate that return with a committed attack.

Cooldown decrement0x7a87a–0x7a88e runs AFTER the AI attempt, once per otherwise eligible live mob update, only when+0x6e8!=0 AND+0x17a==0 AND+0x17b==0. Therefore24 is eligible inactive updates, not24 wall-clock ticks from attack start. Startup arms+0x17a, so its new timer does not decrement on that same update. Preserve shared character animation/contact/cancellation order on the terminal update; do not independently expire activity from a synthetic timer. A prior positive+0x6d8 is another AI-blocking state decremented by0x7a154–0x7a166; skill state+0x6d0 has its own path. Full approach/return-home, acquisition exceptions, skills and all modifier initialization are separate support predicates, not implicitly closed by the ordinary basic launch/cooldown evidence.

Detailed handoffs were sent to parent for Huygens. Tests proposed for integration: cooldown24 stays fixed during activity; blocked request returns handled without recommit; decrement after decision; AI0 passive/last-attacker transition versus AI2; signed crash getters and row1/2 versus row5; critical skips selector RNG but not independent receive RNG; failed first normal rate consumes second; mob resistance40/30 consumes its own roll for reactions1/2; lethal target skips nonlethal callback. No tests or engine edits were performed here.


## Player hit reaction selector, resistance and reaction3 trajectory — 2026-09-08

Read-only closure requested by Huygens; no AI or code edits. Player addresspoint0x178f10+0x158 contains0x94429, resolving actual override0x94428. This supersedes the previous unresolved player-selection boundary.

### Contact routing and selector

Basic contact0x9033a–0x90350 calls virtual170=0x41870 with trailing arguments(true,-1,true): load attack-effect selector, explicit direction=-1, enable knock.0x41894 invokes attacker virtual164 only for the first flag; the last flag gates virtual158 after target receive returns nonzero. Receive happens first, including its damage/presentation RNG.0x9443a–0x9444a then rejects null or no-longer-alive target before selection RNG: a lethal accepted receive does not run this nonlethal selector. Critical is the low byte of incoming r2. ANY nonzero critical takes reaction3 directly through0x94506–0x94508, without selector RNG.

For noncritical hits,0x9444c reads exactly player byte+0x17d. This is CONTACT-ARMED, not an equipment/unarmed flag. Basic arm0x3c24c writes+0x17a=1,+0x17d=1; cancel0x3c294 clears both. Frame gate0x42caa–0x42cb2 with checkOnly=false clears+0x17d when current frame reaches/passes the terminal contact frame BEFORE interval filtering and target processing. Use the live post-gate latch at the point each target is processed; do not snapshot its pre-gate value or infer it from weapon state. If it remains nonzero, select reaction1 immediately with no selector RNG. A critical bypasses this latch branch.

When noncritical and contact-armed==0, initialize rate3=B[0x66+class] and rate2=B[0x62+class] via0x8eac0/0x8eae8. If IsLastBasicCombo(comboByte) is true, replace with B[0x6e+class], B[0x6a+class] via0x8ea70/0x8ea98. Otherwise, if IsFinalComboRange(comboByte), replace with B[0x76+class], B[0x72+class] via0x8ea20/0x8ea48. Import slots0x1757c8/0x1757a0 confirm these predicates; equality and greater-than are distinct (boundary PCNew col1-col2). Then rate3=S(player,stat0x20,rate3,true) at0x944a6–0x944ae. If global byte+0x1130!=0, add B[0xbb] via0x8e9cc at0x944c6; rate2 is not passed through this modifier step. Draw R(100)+1 at0x944d0 ALWAYS in this branch. If roll<=rate3 select3; only on failure draw R(100)+1 at0x944dc, selecting2 if roll<=rate2, otherwise1. Do not merge these independent conditional rolls into a cumulative threshold or skip a zero/100 threshold draw.

Retail XlsBalance values (class0..3), decoded from zt1/GXL: ordinary rate3=[5,10,20,15],rate2=[0,5,15,10]; last-basic rate3=[60,60,60,60],rate2=[20,20,30,30]; final-range rate3=[60,60,30,50],rate2=[40,20,10,20]; B[0xbb]=10. These are table evidence, not permission to hardcode caps/modifiers or assume global1130.

All selected paths invoke target virtual194(target,reactionKind,player,mode=-1,explicitDirection) at0x944f0–0x94502. IMPORTANT correction to loose earlier action wording:0x40774–0x407a0 maps REACTION1/2 to VISUAL ACTION3, and REACTION3/4 to VISUAL ACTION4; playback is one-shot. Reaction3 can use visual action4 while the mob remains alive. The existing reaction guards and separate visual-facing versus committed push-direction policies still apply. Negative mode selects raw signed distance table0x16d3ac=[0,7,16,48,32] and speed0x16d3b1=[0,7,8,10,8] for kinds0..4. For ordinary mob type4 no player-only distance adjustment applies; arrangement discrepancy, movement modifiers, collision and startup remain actual inputs.

### Target guard RNG and fresh ordinary rows

0x7ab0c calls IsDoNotKnockStatus BEFORE IsResKnockDown, then IsFixed, then alive-only IsHatching. IsDoNotKnockStatus0x3e754 first calls IsDoNotMoveStatus0x3e718 (status4,0,2,0x20,0x21), then tests0x29,0x20,0x21. Preserve the earlier receive status-removal order; these are the statuses at reaction time. No selector RNG is undone when a later target guard rejects.

IsResKnockDown0x3e688 checks target IsAlive; dead or requested reaction>2 returns false without RNG. Otherwise loader virtual2c(-1) supplies threshold, then it ALWAYS draws R(100)+1 at0x3e6b0 and returns threshold>=roll. Even threshold0 consumes the roll. The mob embedded loader is addresspoint0x178998 (constructor0x79744–0x7974c); slot2c at0x1789c4 contains0x798e1. Thunk0x798e0→0x798e8 reads XlsChar COLUMN6 for current raw row (0x79906). Retail rows1/2 threshold40, row5 threshold30. This is direct percent, without an added attacker subtraction or another stat helper. Reactions1/2 therefore have one resistance roll if the prior status guard passes; reaction3 has none.

IsFixed0x3e528 is true if virtuald4(-1)==0 or AI in{7,4,3}; otherwise false. Mob virtuald4=0x43054 reads XlsChar column22 plus status0x2b signed payload+6. Fresh rows1/2/5 column22=7 and AI0/0/2, so false absent that status. IsHatching0x7c75c requires AI15 AND visual action5; these rows do not satisfy it. These default predicates do not cover subsequently altered AI/status context.

### Reaction3 startup and vertical update

After wrapper admission and0x46070 startup gates, reaction3 at0x461fa enters trajectory initialization BEFORE movement0x45ab0. Loader virtual24(-1) selects XlsChar COLUMN4: embedded slot0x1789bc=0x79915, thunk0x79914→0x7991c reads column4 at0x7993a. It is NOT column5. First draw at0x46224: magnitude=table0x16d3e8[index]+R(table0x16d3d8[index]+1). Second draw at0x4623c: angle=table0x16d3c8[index]+R(table0x16d3b8[index]+1). Tables for indices0..3 respectively: magnitude base[5,5,3,3], magnitude range[2,2,1,1], angle base[25,20,0,0], angle range[5,5,5,5]. Retail rows1/2 index1 => magnitude5..7,angle20..25; row5 index0 => magnitude5..7,angle25..30. Both consume R(3) THEN R(6), preserving order. Invalid/unrecovered indices must not silently alias an ordinary row.

0x46258 calls0x87b98 on actor+0x1a4, storing time+4=0, parameter+8=0, gravity+0xc=98, magnitude+0x10 and angle+0x14. At0x45c46–0x45c74, each admitted movement call with reaction3 invokes0x88470 with zeroed output locals; returned true writes its Y output's low16 directly to actor height+0x3a, false writes0. This is direct height assignment, NOT accumulating Y as displacement or integrating a continuous parabola.

0x88470 returns false immediately if magnitude<=0. Otherwise increment time FIRST. Compute signed32 Xnumerator=magnitude*COS100(angle), Ynumerator=magnitude*SIN100(angle)-gravity*time; X=truncSigned(Xnumerator/10),Y=truncSigned(Ynumerator/10), using0xafc3c(10,1)=10 and signed division. Original SIN100 table is0x16e778, reached by0xafcec; COS1000xafd20 delegates to SIN100(90-angle). Use original integer table, not host floating rounding. If Xnumerator>0 but X==0, draw R(50) at0x884e8 and set X=1 only for roll0, otherwise0. Then independently if Ynumerator>0 but Y==0, draw R(50) at0x88510 and set Y with the same rule. These conditional draws are ordered X then Y, even though this caller only uses Y. If final Y>0 return true; otherwise reset via0x87ba8→0x87b98(magnitude0,angle0,param0,gravity98), return false.

If initial0x45ab0 returns false while reaction remains positive,0x46278–0x46292 reinitializes trajectory using stored magnitude unchanged only when==1, otherwise arithmetic-right-shift1; stored angle retained, time reset0, gravity98. This fallback is not conditional solely on reaction3. Startup can already have performed the first vertical update before this fallback. Do not infer that any movement false means animation complete or that all blocked reactions skip trajectory RNG. Existing reaction-specific collision-chain handlers and shared completion gates remain in force; this section closes selector, resistance and trajectory arithmetic without introducing a corpse/hurt timeout.

## Ordinary reservation writes, preplayer rebuild and death reset lifecycle — 2026-09-08

Source: `z3-armv7.thin` SHA256 `a8255f4f26d80f32f208906e41f517fb4e9591be9e4ff8b9e76930f81055da82`, decoded with `disasm-thumb-range.py`. Scope: ordinary object type 4, ordinary footprint padding zero, existing first-map collision/admission context. Special NPC/flying/status/AI exceptions below must remain explicit. No engine implementation changed.

### Preplayer rebuild clears pointers, not raw attributes

`8dba4` clears the ENTIRE 16-byte-per-cell occupancy pointer/metadata allocation: `r0=manager[+9c]`, `r1=0`, `r2=u8(manager+98)*u8(manager+99)<<4`, `memset` at `8dbd6` (operands `8dbb2..8dbd4`). This is not a raw map-layer attribute clear. It then visits groups 0..2 and each group's list order (`8dbdc..8dc12`); nonnull actors must pass virtual +28 IsAlive (`8dbe4..8dbec`) before virtual +90(false) (`8dbee..8dbf8`). Player update follows at `8dc14..8dc16`.

Mob virtual +90 is `406e4`, calling `8b70c` with the false clear flag and zero width/height overrides. `8b70c` requires both actor bytes +20 and +21 nonzero (`8b71e..8b732`). It starts from current cells +2a/+2b (`8b81c..8b82a`), substitutes reserved +26/+27 ONLY when BOTH reserved bytes are nonzero AND moving byte +179 is nonzero (`8b82c..8b830`, `8b734..8b74e`). It registers ONE selected footprint, not a union of current and destination. Width/height come from virtual +88/+8c; row-major cell writes call `8b5d8` (`8b750..8b7fe`). No AddAttrib call occurs in this registration path.

Consequently a dead reaction-4 actor is skipped by this rebuild: its previous pointer reservation does not survive the next preplayer memset. Raw layer occupancy bits are a separate store and are NOT erased by this routine. Do not rebuild raw attributes from this alive-only pointer pass, and do not re-register dead actors merely because reaction +4e0 remains positive. This statement is bounded to the shown update routine, not a claim that map load/unload never resets raw layers.

### Immediate startup reservation transaction

`3fd58`: permitted travel <=0 exits without reservation writes (`3fff2..3fff6` -> `40062`). For permitted >15, reservation distance becomes permitted>>4 (`3fff8..3fffe`); ordinary aligned 16/32 travel therefore reserves 1/2 cells. The ordinary zero-offset path skips the extra `4001c` call. Nonzero offset is a distinct additional operation, not folded into this bounded path. Reserve=false skips the ordinary write call at `40022..40024`.

Reserve=true calls `3e858` at `40026..4004c`, with source current cell +2a/+2b, chosen direction, permitted cell distance and mask: object type 0 uses 0x40, other types including ordinary 4 use 0x80. Returned destination halfwords narrow into actor reserved bytes +26/+27 (`40050..4005e`). These writes happen during startup, before displacement; later actors in the same sequential update observe them.

`3e858` first invokes actor virtual +1c(source,mask,set=false,width=0,height=0) at `3e870..3e88a`, then zeros its output point (`3e88c..3e890`). Only afterward does it require IsAlive OR signed reaction word +4e0 >0 (`3e894..3e8a4`). Thus dead reaction 4 is eligible for the destination write. Direction -1 preserves source; otherwise signed cardinal direction times distance supplies the destination (`3e8b6..3e8d6`). It invokes virtual +1c(destination,mask,set=true) at `3e8de..3e8f6`. No RNG is added by these writes.

### Raw bit and pointer operations are distinct and not owner-checked

Mob virtual +1c=`40404` (address point `178794`, Thumb pointer `40405`). For SET only, actor +1c0 bit 0x01 suppresses the write unless AI getter equals 16; otherwise delegates to `8832c`. Clear does not have that suppression. Ordinary type 4 virtual +24=`407d0` returns padding zero at `40822`; type-3 expansion is outside this scope.

`8832c` uses footprint getters unless explicit nonzero dimension overrides, centered origin `x-((w-1)>>1), y-((h-1)>>1)`, clipping negative origin by shrinking dimensions. It uses facing +44 for set, previous +45 for clear with fallback +44; directional expansion contributes zero in the ordinary padding-zero context. Row-major set calls `87ec8`; clear calls `87e6c`.

Clear `87e6c` requires a map layer, then DelAttrib(layer0) at `87e9c`, then `8b5d8(clear=true)` at `87eb0`. Set `87ec8` requires virtual +40 AmIFlyNpc false, actor +20 nonzero, and a map layer; AddAttrib(layer0) at `87f0e`, then `8b5d8(clear=false)` at `87f22`. Neither operation imposes an IsAlive test. The caller-specific gates remain relevant.

`46f9c` AddAttrib and `46fe8` DelAttrib bounds-check layer/cell, then `46ee4` ORs the mask into the HIGH BYTE of the 16-bit layer cell; `46ef4` ANDs that byte with the inverted mask. Flattened index is y*mapColumns+x. These raw bits have no actor identity or reference count.

`8b5d8` ordinary type-4 clear sets pointer cell+8=0 and clears object-type bits in cell word0 at `8b61a..8b630`, WITHOUT comparing the existing pointer with the actor being cleared. Ordinary set writes cell+8=actor and ORs object-type bits at `8b66c..8b6b0`. Kind9, type4/AI10, kind6 and bounds branches must not be generalized into ordinary behavior. Pointer-grid word0 type bits are not the raw layer 0x40/0x80 attributes. Overlapping actors can overwrite pointers or clear another actor's cell; an owner-checked or refcounted replacement would change this source behavior.

### Reset order and dying actors across updates

`429cc` first has its status/action preparation (`429d2..429f4`), then makes these explicit-coordinate virtual +80 calls:

1. CLEAR reserved +26/+27 at `42a02..42a0a`.
2. CLEAR origin +4d4/+4d5 at `42a16..42a1e`.
3. SET current +2a/+2b at `42a2a..42a32`.
4. ONLY THEN clear movement state (`42a3c..42a72`): +4db,+179,+3c..+3f,+4d8,+22,+4d4/+4d5,+4dc,+26/+27 become zero; +48 and reaction +4e0 become -1.

Virtual +80=`40b14` selects mask 0x40 for type0, otherwise 0x80, and delegates to virtual +1c. Its explicit reset coordinates bypass automatic current/reserved selection. There is no alive guard on this footprint transaction. The IsAlive test is later (`42a7e..42a86`), before subsequent position snapping; dead actors skip that later snap.

Therefore reset can insert a dead actor's current pointer footprint during the SAME update when its ordinary set gates pass. The next `8dba4` rebuild removes it and does not re-register it. Likewise death startup can reserve immediately despite dead HP because `3e858` accepts positive reaction. Preserve this phase ordering for multiple dying actors: rebuild once; process source-ordered mutations against the shared live occupancy state; do not reuse one immutable preplayer snapshot for every subsequent actor, and do not retain dead pointer reservations across rebuilds. Raw attributes must retain their independently ordered clear/set lifecycle.

Bounded integration checks: entire pointer-grid zeroing; alive-only single-footprint re-registration; either reserved coordinate zero falls back to current; dead positive-reaction startup writes; later actor sees earlier writes; non-owner clear semantics; reset reserved-clear/origin-clear/current-set before counter clear; dead final-set visible until next rebuild. No claim here closes special AI/status/flying contexts or all autonomous AI behavior.


## Source FX H: packed PZF frame top to renderer origin — 2026-09-08

Read-only original ARM closure; no renderer/code edits. Earlier selector/resistance/trajectory findings were relayed directly to Huygens. This section closes the parent renderer's frame-top input.

Mob virtual64 at0x1787f8 contains0x87951.0x87950 obtains the animation through virtual60, then0x87934: null animation returns0; otherwise current index is unsigned byte[animation+8][0], decoded entry is animation+0x10+12*index, and that entry's first word points to the decoded PZF frame.0x87946 reads SIGNED HALFWORD frame+0x10,0x8794a negates it. This is hexadecimal+0x10 (16 decimal), not packed frame byte10 and not a bitmap dimension. Use the current action's PZA entry image/frame reference to choose the PZF frame; do not treat PZA cursor index as the global PZF index. This accessor does not add PZA entry dx/dy.

Decoded packed-frame extent builder0xcca28 operates on24-byte decoded piece records (piece array frame+8, count frame+0xc). Each piece's signed origin is+4=x,+6=y, matching packed7-byte record fields image:u16,dx:i16,dy:i16,effectCount:u8 decoded at0xca830/0xca84a/0xca85c. At0xccaaa–0xccac4 the builder takes minimum signed x/y; top begins30000 and is narrowed to16bits after each minimum.0xccaec stores this top to frame+0x10. The image virtual24 dimension callback at0xcca62–0xcca6a contributes to right/bottom extent, not the minimum top. Effects, transformed raster dimensions, nontransparent-pixel bounds and the packed bounds-prefix rectangles do not participate in this minimum. For valid ordinary coordinates, top=min(piece.dy), including every piece in record order. Exact unusual-coordinate emulation retains the30000 sentinel; do not assume an unbounded minimum if all dy>30000.

Zero pieces with allocated array explicitly yields all extents0 at0xccacc–0xccade. Null piece array leaves existing top unchanged while clearing width/height (0xcca32–0xcca46); normal construction initializes top0 at0xccff4. Missing animation contributes0 in the accessor; do not invent bitmap-height fallback for absent metadata. Alternate16-byte piece builder0xcbf34..0xcc000 performs the same min-origin algorithm, storing top at0xcbff8. The packed24-byte implementation is also reached through wrapper0xcd14c→0xcca28, with direct calls at0xcd150/0xcd8dc.

Minimum correct renderer input for an ordinary mob is frameTop from parsed PZF pieces, then virtual64=-signExtend16(frameTop). FX helper0x45686..0x456b0 computes H=signExtend16(actor+0x3a)+virtual64, EXCEPT embedded loader virtual1c(-1)==6 contributes0 instead of virtual64. Use signed height; do not clamp H or substitute texture height. The prior critical radial recipe places its origin using actor worldY-(H>>1), with source arithmetic shift, while individual generated lines subsequently retain their own fixed particle origin. Example calculated from the algorithm: piece dy values[-31,-12] and actorheight6 give top=-31,virtual64=31,H=37,H>>1=18, irrespective of either bitmap's height or transparent rows.

Player virtual64 is different:0x97440 returns signExtend8(actor+0x6ba). Cache initializer0x90466 writes0.0x9013e–0x90152 selects the current decoded frame through the supplied animation, reads ONLY its low top byte at+0x10, negates and stores the lowbyte to+0x6ba. Thus cache=signExtend8(u8(-u8(frameTop))); preserve byte wrap and its actual refresh point, not a continuously recomputed mob-style signed16 height. This source distinction matters for player-target effects and layered player resources. No new retail asset vector is claimed: a targeted char001/002 file lookup in the current guest-package tree found no matching filenames; the numeric example above is synthetic arithmetic evidence.

## Reaction stop-chain empty-scan boundary and reaction1 alignment — 2026-09-08

Read-only bounded follow-up for Huygens, separate from Gauss AI. Reaction1 startup0x460ec–0x460fc calls0x87b20(target,&target.cell). It returns true ONLY when signed pixelX equals cellX*16+virtual14 arrangement AND signed pixelY equals cellY*16+virtual18 arrangement (0x87b42–0x87b66), without RNG. False skips to0x46296; earlier visual/reaction/reset changes have already occurred. It is not a walkability test.

At remaining0, reactions2/3 enter0x45e28. Signed height<=0 AND animationcomplete skips the chain; otherwise create a fresh pointer list and call0x88998 with inverse VISUAL facing (0x45e5c–0x45e74), not inverse committed pushdir. Cardinal dispatch table0x889b8 sends directions0/1/2/3 to0x88a34/0x889fe/0x88a68/0x889ca. Let Lw=(width-1)>>1,Rw=width>>1,Lh=(height-1)>>1,Rh=height>>1 and actor cell(x,y). The pre-query strips are: north start(x-Lw,y-Lh),width entries x++; east start(x+Rw,y-Lh),height entries y++; south start(x-Lw,y+Rh),width entries x++; west start(x-Lw,y-Lh),height entries y++.

Each strip point then passes through0x88960→0x888c4 with distance1, which ADDS another directional footprint half extent plus1: north y-=Lh+1,east x+=Rw+1,south y+=Rh+1,west x-=Lw+1. Thus final query strips are north y-2*Lh-1,east x+2*Rw+1,south y+2*Rh+1,west x-2*Lw-1, retaining the transverse starts/counts above. This literal double-extent composition must not be replaced with a guessed immediate perimeter for larger footprints. One-cell case is the expected adjacent single cell. Valid cardinal direction is required; do not generalize the unchecked direction lookup to-1.

0x88988 calls0x88e64(point,dir=-1,distance1), which performs viewport admission0x88d8c and coordinate transform0x88d30: subtract global bytes+0xf0/+0xf1, add signed manager bytes+0x9a/+0x9b; require coordinates within manager byte dimensions+0x98/+0x99. Accepted cells read pointer at manager+0x9c +16*(localY*width+localX)+8 (0x88ed0–0x88edc). Each nonnull pointer is appended in strip order;0x88998 itself does not apply alive/type/self filtering or draw RNG. The later caller filters null,self,dead and reaction/type contexts beginning0x45e80.

A fresh list with every actual query returningnull proves the empty branch and consumes no chain-processing RNG; viewport-rejected queries likewise returnnull under this accessor. Merely seeing empty terrain or no actor at the mob's center does not prove that condition. Supply the original viewport/layer occupancy representation or a verified equivalent. If a pointer is found and the occupied chain implementation is unavailable, expose that unsupported state before pretending it is empty or omitting downstream RNG. The bounded empty-case closure does not claim the occupied chain's damage/reaction transaction is implemented.

## Initial ordinary mob placement writes raw occupancy — 2026-09-08

Read-only binary closure, same `z3-armv7.thin` and decoder as above. YES: ordinary enabled mob placement explicitly writes raw layer-0 mask0x80 before the first `8dba4` rebuild. This follows a placement transaction, not an inference from pointer presence.

Existing map provenance remains `6ece4..6ed06` -> `8d038` -> ordinary type4 factory `8bcec`. Factory `8c330..8c336` first calls coordinate setter `87ab8`, then `8c33a..8c350` invokes mob virtual+70(record,true)=`7c364` (addresspoint178794+70 contains7c365). `87ab8` -> `87994`/`87a00` and their cell setters `879d8`/`87a44` update world/current/previous coordinates only; those coordinate setters contain no AddAttrib or pointer registration.

`7c364` sets facing from record byte2 low2 bits, calls `7c120` when initialize=true (`7c38c..7c38e`), then initializes height. `7c120` calls virtual+6c(true,true) at `7c168..7c174`; target `87b70` writes actor+20=1,+21=1. Placement `7c3a8..7c3c0` then calls virtual+74=`42f14`, with facing, r2=1, r3=1, stack X=record byte4,Y=record byte5. This forced path performs its action/reset preparation and reaches `42f60..42f70` -> `88308`, retaining those two explicit cell coordinates and third boolean.

`88308` computes set flag as actor+21==0 ? 0 : (incoming r3 &1), at `8830c..88316`, then invokes virtual+80 with the explicit record X/Y at `8831a..88326`. Mob +80=`40b14` chooses mask0x80 for object type4 (`40b4e..40b5c`), then virtual+1c=`40404` -> footprint iterator `8832c` -> per-cell `87ec8`: AddAttrib(layer0,0x80) then pointer write, under the previously documented nonflying/enabled/map-layer and +1c0/AI gates. Footprint is the original width/height centered around record cells, not merely one coordinate and not inferred from sprite overlap.

There is a subsequent removal branch: record byte19 (+0x13) nonzero reaches `7c416..7c432`, disables actor through virtual+6c(false,false) and invokes virtual+80(false,-1,-1), clearing its selected footprint. A LoadType4/global+758==-1 probabilistic branch at `7c3d4..7c40c` can set record byte19 before this test; do not apply that branch to ordinary LoadType0 without its source predicate. Previously decoded map002 Mukaka/Mukuku and map004 Watering records all have byte19=0, and their ordinary LoadType0 context avoids this LoadType4 exception. Thus those supported placements retain the explicit initial0x80 footprint writes, subject to later actor/script operations.

Integration consequence: start from decoded ZT1 attributes and replay source-ordered supported placement writes, including any subsequent hide/clear operation. Then maintain the separately recovered reservation/reset mutations. Do not synthesize0x80 from arbitrary pointer-grid entries or repeat placement AddAttrib during the alive-only rebuild. Preserve overlapping-write/clear semantics; these stores are not owner/refcount protected. This appendix closes ordinary mob placement only; it does not claim NPC/player/special factories share this exact initializer or close later script visibility changes. No code edits or runtime tests.

### Title dispatcher correction and native implementation (2026-09-08)

The earlier object/map-bus interpretation of 8ad64 is superseded. `otool -Iv` resolves GOT175768 to CMvTitleMgr::LoadConditionType,175748 to LoadSubType,175734 to LoadCompleteValue,17574c to LoadRewordItemTID,175774 to LoadItemQulity. Direct helpers8e14c..8e1f8 all fetch table16 (XlsTitle): columns0 condition,1/2 subtypes,3 threshold,4 rewarditem,5 quality. ba514 reads signed byte/halfword/int according to the authored column type. The clamp0..4 at8af70..8af7c is item QUALITY, not quantity. Temporary item construction uses5eadc(itemTID,1,1), then6758c grant, then8aaf0 presentation. The latter opens a modal throughab544 and writes manager+184=15 at8ad34; it is not a pure notification with proven absence of host side effects.

8ad64 returns-1 immediately when the script stack count is nonzero and its last pointer is nonnull (8ada4..8adb8). This is a handled skip, never an event to replay after the script ends. Otherwise scan indices0..47 in order, statei32 at manager+4+8*i and countu16 at manager+8+8*i; skip exactly state1. Single subtype A!=-1,B==-1 matches exact target then increments wrappingu16 and compares SIGNEDi16 count to signed threshold. Both subtypes-1 use target>=threshold, except kinds11/12 count events; kind1 only supports the single-target branch. Kind9 tests inclusive A..B; kind5 tests each map completion flag in inclusive A..B (ID0 means current map in the source). All other nonsingle encodings ignore the event. Every satisfied record is marked1 before item grant/presentation, and scanning continues after each reward; return is the LAST satisfied index, or-1. Raw mob row goes to title kind3 before normalized quest dispatch; no title counter aliases quest counters.

Implemented in native-port/src/titles.rs with explicit supplied48-record state, validated XlsTitle definitions, signed/wrapping operations, script-top skip and synchronous per-row reward callback. Host reward callback must implement grant then presentation before returning. Correction from6758c: successful grant synchronously dispatches title kind1 at67764, then quest kind4 at67846. The C dispatcher therefore allows nested reward-callback title dispatch and holds no Rust reference to title state across that callback; it must not destroy the session. Map predicate is host-supplied and must resolve ID0 to the current map. Missing callbacks reject before mutation. No engine ownership, save format, automatic map reset, modal UI or title-item inventory semantics are claimed by this module. Constructor89000 writes the title vtable then memset(base+4,0,0x180) at89022; wrapper89030 calls it. This proves all48 records zero at construction, now exposed by TitleProgression::new. Timer+184 is outside that memset. Existing-record initialization remains explicit for restore; McClintock's following section closes allocation/save/teardown provenance. Parent owns bridge wiring.


## Title records: construction, persistence and synchronous reward grant — 2026-09-08

Read-only follow-up coordinated with Nietzsche (titles.rs/tests owner) and Huygens (engine owner). No code edits. Nietzsche independently found the constructor; the following closes its surrounding allocation and persistence paths.

0x89000 calls singleton constructor through GOT0x17575c at0x8900c, installs TitleMgr vtable through0x175740 at0x8901c, then memset(manager+4,0,0x180) at0x89022. Wrapper0x89030 calls it. These384 bytes are48 records of8bytes, including each state word and counter storage; all are zero for fresh construction. It does NOT include manager+0x184 presentation timer. Actual manager creation0x53018–0x5303c allocates0x188 bytes, zeroes ALL0x188 bytes at0x5302e, then invokes0x89030. Thus that allocation path also initializes timer+0x184 to0, independently of the constructor's narrower clear. Do not extrapolate timer-zero to arbitrary raw constructor calls.

Persistence is explicit and symmetric.0x89d00 receives(manager,stream), then calls0xac9e0(stream,manager+4,0x180) at0x89d0e to READ the record block.0x89d14 calls0xaca00(stream,manager+4,0x180) at0x89d22 to WRITE it. Load caller0x51862–0x51884 resolves TitleMgr singleton at GOT0x1753d0 and calls0x89d00; save caller0x51a42–0x51a4c resolves the same singleton and calls0x89d14. Preserve all48 state/count records across save/continue, including partial counters and completed states; do not recreate zeros on load or map change. This is raw record-block persistence, not serialization of the presentation timer. The native port can use a validated structured format but cannot infer old-save title progress from absent data.

Teardown caller0x51d38–0x51d46 resolves the same singleton, null-checks it, and invokes deleting destructor virtual4. TitleMgr destructor0x8e2d8 calls singleton destructor then delete; singleton teardown0x8e284–0x8e296 clears its global pointer. This identifies manager lifetime independently of actor/map lifetime. A focused direct/GOT cross-reference trace found constructor wrapper used at0x5303c and record read/write wrappers at0x51884/0x51a4c; no title-record map-reset store is established. Minimum policy: zero on proven fresh-manager initialization, restore on Continue, retain across ordinary maps. The exact higher-level creation/teardown entry-mode labels remain bounded by their callers; do not label every menu navigation a fresh manager.

Title reward caller0x8af60 constructs a one-unit item with0x5eadc;0x8af70–0x8af7c clamps authored XlsTitle quality to0..4 and stores it into temporary item+8.0x8af80–0x8af9a calls0x6758c(inventory,item,7,false,true,true,false). Here r2=7 is the grant context operand, r3=false disables item reprocessing0x5e5c4 (0x6762a–0x6762e); the three trailing booleans are read at0x6759e,0x675b2,0x675a2 respectively. Keep these exact operands instead of assigning generic quantity/quality meanings to the context7.

0x6758c first handles special item-ID comparison-tag assignment for0x388..0x38a and0x3a3..0x3ba only when signed item byte5<0 (0x675ae–0x6761c), before optional0x5e5c4. Actual inventory insertion calls0x672d4 on inventory+4 at0x67668, with item, output slot initialized-1, second trailing flag, and remaining operands(0,lastTrailingFlag,-1). On insertion success,0x67740 checks the SECOND trailing boolean. If true (as title caller supplies),0x67750 calls0xb6a30, then0x67754–0x67764 synchronously calls TitleMgr0x8ad64(event1,signed itemTID). After optional acquisition presentation controlled by first trailing boolean and context,0x67838–0x67846 dispatches QuestMgr0x9a4d8(kind4,itemTID), potentially followed by0x4f9cc. The return is the output inventory slot at0x6787c. Failure routes retain their distinct presentation/return behavior; do not claim a successful grant merely because the title callback ran.

CRITICAL host callback consequence: successful title-item insertion can synchronously reenter TitleMgr event1 BEFORE the outer title dispatcher resumes. Do not hold a Rust exclusive borrow across a C callback capable of this reentry; preserve live per-record commit ordering and use a deliberate reentrant bridge design. The source title caller does NOT inspect0x6758c's return:0x8af9e–0x8afa2 immediately invokes0x8aaf0 reward presentation even when insertion failed. Do not silently convert this into atomic inventory-plus-title rollback or suppress presentation on failure while claiming source parity. Nietzsche was directly notified of this reentrant callback path while retaining implementation ownership.


### Title grant insertion and full-bag boundary

0x6758c calls0x672d4(inventory+4,item,&slot,true,false,false,-1) for the title caller's flags. Slot starts-1.0x672d4 computes the item's bag through0x64f18, then branches on0x5e450 stackability. For a nonstackable one-unit item,0x67470–0x67492 obtains a free slot: itemTID<2000 uses0x64824(bag); IDs>=2000 use0x65118/0x6499c special selection.0x64824 scans the active bag slots in ascending order, treating signed quantity byte+4==0 as empty, returning bag*48+index. Successful one-unit insert copies ALL28 item bytes at0x674c2–0x674d0 and stores slot through output at0x674d4–0x674da. It does not re-create the item or discard its authored quality.

If no free slot,0x6749a calls0x66328. This is NOT eviction: only bag4/5 below capacity table0x16db14[bag] can call AddBagSlot(bag,1) through GOT0x175628 at0x6634e, then retry0x64824. Capacities table[48,48,48,48,48,12]; ordinary bags0..3 cannot autoextend on this path. If retry returns-1, committing mode=true takes0x674e0 false without an item copy. Do not silently overwrite an occupied slot or drop the title reward onto the map.

For stackable items,0x67332 searches a compatible stack via0x652fc; capacity is existing stack space(99-currentQuantity) plus99*freeSlots (0x6734e–0x6736a). If insufficient, the same constrained AddBagSlot path is tried before failure. Existing-stack versus new-slot selection is at0x673aa–0x673fa;0x5e744 adds quantity and0x67416–0x67430 recurses for remainder, capped99 per recursive input. Title items are constructed with quantity1; generalized multi-stack partial mutation/recursive failure is not an atomic guarantee. Preserve actual compatibility helper semantics rather than matching only itemTID.

For the title context7 with first trailing flagtrue, insertion false enters0x6788c. Context7 maps its failure-presentation selector to0 (only contexts0/1/6 maptrue). Ordinary itemTID<2000 formats message resource0x76 through0x676ce–0x676ec, displays through0x545ac at0x6773a, then returns-1 via0x67882. It does not run the success TitleMgr/QuestMgr notifications. The outer title dispatcher still retains state1 and calls reward presentation0x8aaf0 regardless of this result. Thus expose grant outcome for host reporting, but it cannot retroactively reject/rollback title completion. Titles state, inventory mutation and presentation are deliberately different source outcomes.

### Native title inventory helper — 2026-09-08

inventory::ItemInventory::grant_title_item constructs one unit through existing source-backed ItemInstance::from_definition, writes clampedquality asLE16 atitem+8, and performs sourcecontext7 insertion without5e5c4 rerandomization. Special IDs388..38a/3a3..3ba optionally resolve comparisonbyte5 from XlsChargeItem(table20) col0, matching675ae..6761c; missing requiredtable rejects before mutation. All48retailtitle rewards are724..771 and do not require that branch. Nonstack insertion copiesall28bytes tofirstactivequantity-zero slot; stackable oneunit matches category/itemID and updatesexistingquantity without replacingexistingquality.66328 permitsgrowth onlybags4/5;693c4 AddBagSlot clamps unsignedbyte increment between source arrays(min18, max48/48/48/48/48/12), then64824 rescans active slots. No dormant item is overwritten to forcegrowth. Fullordinarybags do not grow; fullcapacity produces Ok grant withslotNone and stillreturns the constructeditem foroutertitlepresentation. Invalid data/unsupportedbag produces separate Err before insertion. This helper does not synthesize callbacks or presentation: host handles successful b6a30/title1/acquisitionnotice/quest4 order, failuremessage, and unconditional outertitlepopup. Three inventorytests cover everyauthoredtitlequality/fullrecord, bag4growthtocap/failure/noeviction, and ordinaryfullbag/stackrecord preservation. Existing inventorytests lived in combat.rs; new tests/inventory.rs avoids overlapping combat ownership.


### Title achievement presentation closure: 0x8aaf0 (2026-09-08)

Read-only source/retail-asset trace for parent UIKit; Nietzsche retains title grant helper ownership. No code, engine, UIKit, build or device changes. This is a modal asset-backed achievement panel, not a timed toast.

**Strings and item identity.** At0x8ab7a/0x8abce StringMgr selector1 is passed to0x69928, followed by0xba678 indices30/31. Loader0x695f0 uses filename table0x177c10: entries0/1/2 are StrPopup/StrCODE/StrHelpTitle. Therefore use **data/StrCODE.zt1**, not StrPopup: row30 is `!cFFFFFF!CComplete hidden mission`; row31 is `!cFFFF00!CAcquired New Title!`. These are exact shipped English GST strings, independently zlib-decoded after the eight-byte wrapper and read via its u16 offset table. Preserve inline center/color controls; caller base colors are respectively RGB(8,130,239) and RGB(255,168,0), but the embedded controls request white/yellow. The reward name comes from item helper0x5ed54, formatted with literal0x1588f4 `!cFFFFFF%s`; no achievement description or title-row name is separately printed here. Icon is the same granted item:0x5e54c -> first word of returned piece, followed by0x5e088(item,popupImage) for item palette/style.0x5e54c selects item resource through0x5dfd0, frame through0x5df18, then piece max(signed0x5dd84(item),0) through0xb90dc. Reuse the item resolver; do not substitute a generic trophy or assume title-row ID is an icon index.

**Skin and exact logical placement.**0x8ab30 calls0xab544(kind1,text=NULL,sound40,width240,height95,flag1,0,0,0).0xab544 obtains common resource record+0xa0, **com/Popup.pzx**, and delegates0xaae50. Let W=display+0x48, Y=(display+0x3c+display+0x4c-95)>>1 and X=(W-240)>>1; shifts are signed arithmetic. At nominal480x320 with display offset0, X=120,Y=112. Retain original coordinates in the logical canvas.

| Element | Source / original placement |
|---|---|
| Panel top |0xaafcc onward, Popup PZF5 at((W-276)>>1,Y-23). |
| Panel middle |PZF6 at((W-276)>>1,Y+4*i), i=0..22 inclusive for height95. |
| Panel bottom |PZF7 at((W-276)>>1,Y+90). |
| Header |0x8ab9c..0x8abb6, text type4 at(X+4,Y+5), dimensions232x20, StrCODE30. |
| Achievement line |0x8abf0..0x8ac0c, text type4 at(((W-236)>>1)+4,Y+25), dimensions228x95, StrCODE31. |
| Item icon |0x8acxx, image type7 at(signed16(unsigned16(N)-10),Y+43), dimensions-1,-1; N=(W-measuredItemNameWidth)>>1. |
| Item name |0x8acxx, text type4 at(signed16(unsigned16(N)+10),Y+45), dimensions236x95, white formatted name. Measure original font at global+0x40 through0xbc7fc; retain actual font metrics rather than guessed centering. |
| Sole button |0xab12c branch, type3 at(X+((240-85)>>1),Y+70), dimensions85x20. Both normal/pressed image pointers come from Popup PZF8 piece0 via0xb90dc; button flags byte5=8. Selected button halfword popup+0x22=0. No cancel button is constructed. |

Independent current-format PZF decode of Popup.pzx (PZF section0x35, class0x31,15frames): frames5/6/7/8 each contain one piece, no effects, dx=dy=0, raw image11/12/13/14 respectively. Image section0x203 uses local palettes. Independently decoded and visually inspected these four images in memory: raw11=276x23 ornamental dark top; raw12=276x4 dark repeat strip; raw13=276x19 ornamental bottom; raw14=84x19 blue slanted **OK** button with baked white text. Button hit dimensions85x20 are not bitmap dimensions84x19. The chrome constructors receive85x20 too, but **do not resize the skin to these values**: CGsUIPopupFrame::Draw0xb87ac calls stored PZF virtual+0x10 at its signed x/y and ignores width/height. Nominal rendered panel spans x102..377,y89..220, with button at197,182. This is the source skin, not root achievement PNG artwork.

**Timing and synchronous behavior.**0x8aaf0 saves the current controller (selector saveCurController at0x8ab18), constructs the popup inline, installs callback0x8a9b5/contextTitleMgr at popup+4/+8, clears popup timer via0xbad64 at0x8ad1e, and invokes imported `CMvGameState::SetPause(bool)` stub0x144d30 with true at0x8ad2e vicinity. It finally stores15 to TitleMgr+0x184 (0x8ad34), then returns. Grant/presentation construction happens synchronously in the title completion call; it does not wait for OK or postpone the actual inventory grant until dismissal. Earlier recovered grant/reentrancy order still applies.

TitleMgr update0x8a7a4 decrements+0x184 only while positive; caller0x562fc invokes it before the pause/update flag branch0x56300. Thus15 is **15 manager updates of input lockout**, not seconds and not auto-dismiss duration.0x8a9b4 returns-1 immediately whenever this counter is nonzero, leaving panel/controller/pause intact. Once zero, it calls0xb6a30 at0x8a9ca, which synchronously destroys/removes **all** popup objects and clears their timer. If low16(callback event)==0 and ScriptMgr+0xc<=0, it calls SetPause(false); otherwise it preserves pause. It then sends restoreController and returns-1. Generic keyboard dispatch0xb7f12..0xb7f1a passes `(0x30000|selectedButton)` and invokes callback inline; popup manager0xb74dc..0xb74f2 removes the top popup only for a return other than-1. Therefore callback's-1 after self-removal is intentional: do not double-pop or dereference destroyed popup/context objects afterward. The original timer-driven kind3 setup0xab3c8..0xab3d2 is not taken by this kind1 panel.

Minimum integration: present exact two localized strings plus granted item name/icon in original Popup5/6/7/8 skin; pause world, save/restore controller, retain an update-count input guard, dismiss explicitly through the callback policy above, preserve script-owned pause. Keep numeric title granting synchronous/reentrant and presentation separate from grant success as recovered earlier. Do not add an automatic timeout, a second button, title description, trophy icon, or fabricated font metrics. Input-device-specific touch routing and sound40 asset filename were not separately closed in this bounded pass; the call's numeric sound argument is proven, not a guessed sound name.


### Authored title item icon and palette closure: items724–771 (2026-09-08)

Read-only follow-up to0x8aaf0. Checked current native inventory before tracing: ItemDefinition exposes name/category/type_code/item_subtype and raw_record; XlsItem already exposes unknown_0(column0), item_subtype(column1), item_category(column7), unknown_8(column8), unknown_9(column9). No item-specific image resolver was found in the searched native Rust/source paths. Existing generic PZX/PZF decoding remains usable. Existing mpl.rs::MplFile is a generic header-word view and does **not** resolve these four source palette variants; do not interpret its flattened palette_bytes as the selected icon palette.

**Exact recipe for all48 authored items: `dynamic/ItemIconComm.pzx`, PZF frame6, piece=XlsItem[column0,itemID], raw bitmap48+piece; palette variant=XlsItem[column1,itemID] from `dynamic/ItemIconComm.mpl`.** Every raw image48..59 is14x14. All authored variants are0..3. This palette selector is independent of the title grant quality written to item+8.

Source chain:

-0x5dcd4 reads XlsItem column9;0x5dd08 compares to-1;0x5dd1c permits unrestricted items or checks current player class otherwise. All724..771 have column9 byte255, sign-extended to-1 by the original table getter, so these authored icons are class-independent. All also have category(column7)=4 and type(column8)=9.
-0x5df6c dispatches category4 through jump-table entry0x5df96 to0x5dfa6; type9>2 selects dynamic resource index22 at0x5dfc2.0x5dfd0 returns resource manager dynamic table+0x10, record stride12,index22, record+4. Filename table base0x21c2a8,index22 slot0x21c300 contains0x15947c `ItemIconComm`; shipped files are under dynamic/, not com/.
-0x5df18 accepts category4 via mask0x13 at0x5df44; type9>2 returns9-3=6 at0x5df5e..0x5df62.0x5dd84 reads column0 then narrows signed8;0x5e54c clamps negative piece to0 before0xb90dc. All authored column0 values are0..11, so no clamp changes them.
-Retail ItemIconComm.pzx embedded PZF offset6122(0x17ea), class0x01,8frames. Frame6 has12 pieces: indices0..11 map in order to raw48..59, every piece(dx,dy)=(-6,-6), no effects. **For this title popup only, do not apply those piece offsets:**0x5e54c returns the piece record;0x8aaf0 dereferences its first word and constructs image type7 with the bitmap pointer. CGsUIPopupImage::Draw0xb8dee..0xb8e0a draws that bitmap via virtual+0x14 at popup image x/y directly. Thus use the earlier popup icon position N-10,Y+43 as the raw14x14 bitmap origin. Drawing the whole PZF6 would draw all12 icons superimposed and is incorrect.
-0x5e088 calls0x5ddc0(column1,signed8); if negative, no palette override. Otherwise0x61798 stores selected resource PZX manager at image+0x24, change-palette object at+0x20, selector at+0x48; optional32-byte mapping argument isNULL here.0xb8dbc..0xb8dda invokes0xbd13c(paletteObject,selector) immediately before drawing.0xbd13c chooses runtime palette-array entry(selector+1), installs palette pointer/count into shared palette state and clears its ownership byte. Slot0 is the saved original palette; the public selector0 therefore selects MPL variant0, not the original default palette.
-Palette loader0xbd1b8 saves original palette/count in slot0 at0xbd24c..0xbd258;0xbd262..0xbd298 decodes each variant and installs it into subsequent slots.0xc63b8 reads count byte and, for high-nibble format3, copies count*2 RGB565 bytes. In this shipped MPL: byte0=0x30, byte1=4; four LEu32 offsets atbyte2 are18,129,240,351, final end=462(file length). Each111-byte record starts with count55 followed by55 LE RGB565 values. Hence palette[v] is exactly file[offset[v]+1 .. offset[v]+111]. No zlib, no extra fifth offset/sentinel, no RGB888 conversion required before RGB565 decoding. Source clears/replaces shared palette before each image draw, so cache by both bitmap ID and variant if pre-rendering assets.

ItemIconComm.pzx SHA256 `eb49ca263635b32898e7e801eaeb56377bd44471295f404e672b07398951b9a2`; ItemIconComm.mpl SHA256 `60fcc09caeb1003aafa22b2ae8e5f068ee0523b98ebaf144162363e74302cd83`. Independently decoded the shipped XlsItem rows, PZF pieces, raw image dimensions, and all four MPL record boundaries. No code/build/device work.

All rows below share asset ItemIconComm, frame6. Piece/raw/palette are literal table/asset findings:

| Item ID | Item name | Piece | Raw bitmap | MPL variant |
|---|---|---|---|---|
| 724 | Newbie Hero | 0 | 48 | 3 |
| 725 | Divine Hero | 0 | 48 | 0 |
| 726 | Immortal Divine Hero | 0 | 48 | 1 |
| 727 | Apprentice Miner | 1 | 49 | 0 |
| 728 | Expert Miner | 1 | 49 | 1 |
| 729 | Apprentice Cook | 1 | 49 | 3 |
| 730 | Expert Chef | 1 | 49 | 0 |
| 731 | Mister Chef | 1 | 49 | 1 |
| 732 | Crazy Collector | 1 | 49 | 2 |
| 733 | Bourgeoisie | 2 | 50 | 3 |
| 734 | Super Customer | 2 | 50 | 1 |
| 735 | Potionholic | 2 | 50 | 0 |
| 736 | Skill Maniac | 2 | 50 | 0 |
| 737 | Iron Body | 2 | 50 | 3 |
| 738 | Fairy Fan | 2 | 50 | 1 |
| 739 | Murloc Killer | 3 | 51 | 3 |
| 740 | Frog Killer | 3 | 51 | 3 |
| 741 | Gargoyle Hunter | 3 | 51 | 0 |
| 742 | Alien Hunter | 3 | 51 | 0 |
| 743 | Dwarf Slayer | 3 | 51 | 1 |
| 744 | Devil Slayer | 3 | 51 | 1 |
| 745 | Exorcist | 3 | 51 | 0 |
| 746 | Septi Slayer | 3 | 51 | 1 |
| 747 | Miner Golem Slayer | 3 | 51 | 2 |
| 748 | Basilisk hunter | 3 | 51 | 0 |
| 749 | Shaman Slayer | 3 | 51 | 1 |
| 750 | Absolute Destroyer | 3 | 51 | 2 |
| 751 | Friend of Dark Merchant | 0 | 48 | 0 |
| 752 | Infinite Trainee | 0 | 48 | 1 |
| 753 | Arena Regular | 0 | 48 | 2 |
| 754 | Labyrinth Master | 5 | 53 | 0 |
| 755 | Friendly Foreigner | 5 | 53 | 2 |
| 756 | Midgard Explorer | 5 | 53 | 0 |
| 757 | Novice Fighter | 6 | 54 | 3 |
| 758 | Gladiator of Blood | 6 | 54 | 0 |
| 759 | Legendary Gladiator | 6 | 54 | 1 |
| 760 | Weakling | 7 | 55 | 0 |
| 761 | Clear Minded | 7 | 55 | 1 |
| 762 | Super Lucky Guy | 8 | 56 | 2 |
| 763 | Midas | 8 | 56 | 1 |
| 764 | ZENONIA Lover | 9 | 57 | 0 |
| 765 | ZENONIA Maniac | 9 | 57 | 1 |
| 766 | Apprentice Refiner | 10 | 58 | 3 |
| 767 | Expert Refiner | 10 | 58 | 0 |
| 768 | Master Refiner | 10 | 58 | 1 |
| 769 | Apprentice Combiner | 11 | 59 | 3 |
| 770 | Expert Combiner | 11 | 59 | 0 |
| 771 | Master Combiner | 11 | 59 | 1 |

### Readiness world-disable refinement (2026-09-08)
Direct50190..50306 re-read: positive quest3/8 result sets player+db8=1; player virtual28 then optional imported call with1 if false. At50274/5027e/50288 invokes89ed4 for signed object kinds11,8,4 in that order, flagfalse. 89ed4 loops allthree world arrays+6c/+70 atstride16, in list order, compares signedbyteobject+4, calls virtual6c(false,false), then virtual80(false,-1,-1). This is not merely marker refresh. Shared87b70 proves virtual6c writes both bytes20and21 to suppliedarguments. Mob40b14 resolves unspecified footprintcells from26/27whenbyte179nonzero, else2a/2b; calls virtual1c clearingmask80(nonplayer) or40(player). Thus ordinary native implementation must disable visible/update state AND clear the reserved footprint when moving, otherwise currentcell. Existing death-drop sets actor.visiblefalse but still needs later death progression, so do not globally equate invisible with disabled. A distinct update-enable state or explicit readiness-disabled set is necessary. Source type11/8 entities/attachments and type5savebit4 remain unmodeled in current ordinary native path; playeralivebranch avoids the unresolved revive-like imported call only when actuallyalive. These findings change next implementation; no unsupported visual-only readiness action was markedhandled.

## Lethal hit during an existing same-direction recoil — 2026-09-08

Simulator PID4294 reached HP0 on map4 record2 during the rapid-attack preview, then combat support became4; the actor remained action3/frame2/death phase1. ordinary_reaction_plan rejected any existing movement. Source 4609e–460a4 skips the stop/reset branch when reaction is already positive in the ordinary global mode; 460c6–460ca replaces the reaction. 45c76–45c7e skips new movement allocation/collision reservation while moving. 45b80–45bca uses explicit reaction speed for this call but retains the prior nonzero speed field for subsequent -1 calls. 45d1c onward consumes retained remaining distance and signed carry.

Native death startup now follows current animation/movement advancement, preserves an ongoing same-direction ground recoil reservation/distance/speed/carry, uses explicit8 for the death-start step, and switches to action4. A regression exercises old speed7, remaining20, carry-1: current recoil advances6; death startup advances6 at explicit8/carry-2; remaining8, retained speed7, carry-3. Rewards queue once and finalization occurs once. Changed-direction, airborne and exceptional global-mode restarts remain unsupported.

## AI0/2 basic attack closure: 0x3d084, dispatcher order, mob knock and player receive chain — 2026-09-08

Read-only Thumb closure for the mob basic-attack integration, decoded with `disasm-thumb-range.py` against `z3-armv7.thin` (SHA256 a8255f4f26d80f32f208906e41f517fb4e9591be9e4ff8b9e76930f81055da82). All addresses reproducible; the implementation follows in engine.rs/combat.rs.

### 0x3d084 target/facing resolution (full contract)

`0x3d084(attacker, outDirection*, shape, targetMode, resetFlag)` returns the collected target count and writes the committed direction through `outDirection`:

- `maxTargets` passed to every inner 0x3ced4 call is `(targetMode==1 || targetMode==3) ? 1 : 0` (0x3d096–0x3d0b0, stored to the call stack at 0x3d0f4/0x3d12c/0x3d168).
- Preferred target is `*(attacker+0x6c)` (first collected slot) when nonnull, else `*(attacker+0x138)` (last attacker) (0x3d0b6–0x3d0c0). When the preferred target is null the count starts 0 and the out fallback below runs; when nonnull it must pass virtual+0x28 IsAlive (0x3d0c2–0x3d0cc).
- Alive preferred: `0x3ca04(attacker, preferred, 0, 1, 4)` supplies the facing; -1 falls through to the facing fallback; otherwise `*out = face` and `0x3ced4(attacker, shape, targetMode, face, maxTargets)` runs (0x3d0ce–0x3d0f8).
- Facing fallback after a failed/absent preferred attempt: keep the current `*out` when != -1, otherwise the signed facing byte+0x44 is stored to `*out`; a -1 facing skips collection entirely (0x3d102–0x3d134).
- `resetFlag==0` (player request path): ALWAYS restores `*out` to the caller's original value at 0x3d13c, and when last-attacker +0x138 is nonnull calls `0x3d050(attacker)` — which zeroes +0x60/+0x64/+0x68, memsets the 0xc8-byte target list at +0x6c, clears +0x138, writes target count +0x178=0 and cached shape +0x164=-1 (0x3d050–0x3d080) — then returns the count.
- `resetFlag!=0` (mob basic path passes 1 at 0x7a1f8): the restore/reset block runs only when the count is 0; then, while the count is nonpositive, directions 0,1,2,3 are tried in order, each skipping the direction currently in `*out` (0x3d156–0x3d180), and the first collection with count>0 commits `*out = dir` and returns it. Exhausting all four returns the final nonpositive count.
- 0x3ced4 records `remembered = *(attacker+0x6c) ?: *(attacker+0x138)` into +0x134 BEFORE clearing the list, then caches shape +0x164 and byte count +0x178 (0x3cee0–0x3cf42).

Mob vtable slot +0xb4 (target-mode getter) is the RELOCATED `CMvBattleObject::GetAttackHitTargetType` (reloc 0x178848) at 0x3d364, which returns the constant 1. Player slot +0xb4 is 0x90bf0->0x8ec5c (XlsPCAction column7) as previously documented. Therefore every mob basic collection uses target mode 1 with the 0x3d084 single-target cap.

### Mob basic decision 0x7a174 (exact)

1. `0x78d4c` skill gate: for skill slots 0..2 it reads a slot id (0x78d18, -1 ends), a nonzero weight (0x78ce4) and accumulates `0x78cb0` values; sum>99 returns true and blocks the basic decision. No RNG.
2. `mob->virtual[0xd0](-1)` range must be > 0. Mob getter 0x799e4: XlsChar column21 + signed status0x2b payload + 4 when positive and last-attacker exists (previously documented).
3. AI getter virtual+0x178: when it returns 0 (AI0) and last-attacker +0x138 is nonnull, passive flag byte+0x1c0 bit2 is cleared (0x7a1a6–0x7a1b4).
4. IsAlive virtual+0x28 must hold; passive bit+0x1c0 bit2 set rejects (0x7a1b8–0x7a1cc).
5. AI getter again: when 0 (AI0), BOTH last-attacker +0x138 and first target slot `*(+0x6c)` being null rejects. AI2 skips this dependency (0x7a1d0–0x7a1dc).
6. Shape getter virtual+0x1cc(-1) (XlsChar column10 + stat26): -1 rejects.
7. Target mode = virtual+0xb4(-1) = 1. `count = 0x3d084(mob, &dir, shape, 1, resetFlag=1)`.
8. Accept iff `ai==3 || count>0` (0x7a204–0x7a214). When `ai==4`, override +0x6b4=1 before launch (0x7a216–0x7a21e).
9. Return `mob->virtual[0x188](dir)` = launch 0x7ace4. The basic decision itself consumes no RNG.

Launch 0x7ace4: shared admission 0x42fbc first. `0x78f50` returns true when cooldown +0x6e8 is zero AND loads XlsChar column20 into +0x6e8 (0x78f00; status0x29 percent-scaling when present). Nonzero return commits: `virtual+0x50(2, dir, 0, 0)` action2 commit then `0x3e970(mob, dir)` which records attack direction +0x180, arms +0x17a/+0x17d via 0x3c24c and clears previous-contact +0x6be. When 0x78f50 returned 0 (cooldown active) the launch returns true for embedded LoadType != 6 (0x7ad00–0x7ad16) — handled, no animation.

### Dispatcher 0x7ae58 order, acquisition and RNG

Order (each nonzero result suppresses later steps): `0x78ff0`; `0x42da0`; `virtual+0x74(1,-1,-1,1)` reset; `virtual+0x124=0x7a084`; `0x790c0`; `0x7adf8`; `virtual+0x114=0x79cfc`; acquisition/status block; helpers +0x11c(0x40b74)/+0x120(0x7a988)/+0x118(0x79c7c); `+0x108=0x79e50` skill; `+0x104=0x7a174` basic; `+0x110=0x799fc` movement; then virtual+0x10c when action word +0x4e4 is 1 or 5. Status 0x23 or 3, word+0x6c8!=0, or a target-flag r6 set by the status block (statuses 0x1b/0x1c on the acquired target or the imported predicate) jump directly past all decisions to the +0x4e4 tail.

Acquisition (0x7aedc–0x7aef0): when AI != 0 OR passive bit clear, `r4 = virtual+0xa8(1,1,0, stack1,1,1)` = 0x3c2dc. 0x3c2dc uses the alive last-attacker when present; otherwise `0x3be0c` -> `0x3bcd8` scans the character-manager group list for the first candidate that is nonnull, not self, alive, SAME signed runtime layer byte+5, signed type+4 in 0..5 (mode1), passes attacker virtual+0xb0 eligibility with the supplied mode, and satisfies `0 < |dx|+|dy| <= cap` with cell coordinates +0x2a/+0x2b. The cap is `sl = max((mgr+0x3c + mgr+0x4c) >> 4, (mgr+0x48) >> 4)` (0x3bd0a–0x3bd1c); those manager fields are camera/viewport-derived but their exact producers were not traced — the native engine must supply this cap explicitly. Acquired target (0x3c388–0x3c394) is APPENDED to the mob's target list by `0x3bb94` because the first stack argument is 1 — this is what satisfies AI0's `*(+0x6c)` candidate requirement on later updates. When the mob IS the script-designated actor, 0x793bc(mob, mgrField+8) runs and the update returns; otherwise the designated actor is appended when `mob->virtual[0xb0](designated, 1)` accepts (0x7aef2–0x7af30).

Aggro (0x41bd4): for every nonnull acquired target, when AI getter != 14 and the mob is not a slave (virtual+0x3c), `R(100)+1` is ALWAYS drawn (0x41bfe–0x41c08); rolls >20 continue into HP-ratio comparisons that can set anger bits +0x6bb bit2/bit4 with presentation. So each AI update that acquires a target consumes exactly one draw. `0x7a988` (+0x120) draws R(100) only for AI==5 specials after further gates — no draw for AI0/2 (0x7a9a0–0x7a9c8). `0x78ff0`, `0x42da0`, `0x790c0`, `0x7adf8`, `0x79cfc`, `0x40b74`, `0x79c7c`, `0x40cdc`, `0x79e50`, `0x799fc` and the basic decision/launch contain no direct RNG on the ordinary path.

### Mob attacker post-receive: virtual+0x158 = 0x7b034

Mob vtable address point 0x178794 slot +0x158 = 0x7b035 (file slot 0x1788ec). `0x7b034(attacker, target, critical(u8), direction)`: null target or target failing IsAlive AFTER HP application returns; AI getter 9 returns; AI getter 6 first requests `target->virtual+0x194(3, attacker, -1, direction)` unconditionally, then continues. Non-AI6: critical != 0 goes straight to the armed selection; critical == 0 checks the embedded loader LoadType (virtual+0x1c of attacker+0x188, arg -1): LoadType 6 also goes to the armed selection, otherwise `R(100)+1` is drawn and roll<=50 requests reaction1, else reaction2 (0x7b10a–0x7b116; no sound on this path). Armed selection (0x7b096): attacker byte+0x17d nonzero requests reaction2, zero requests reaction3, then plays sound 0x19 via 0xa2654 with direction -1. LoadType0 ordinary rows are != 6.

### Player victim: 0x41870 dispatch and receive chain

0x41870(target, damage, attacker, critical, stack: effectSelector, 1, 1) resolves the effect selector through target virtual+0x164 when stack arg1 is nonzero (else -1), calls target virtual+0x190 (=0x91511 for the player), maps the result to 0 (rejected) / 1 (accepted noncritical) / 2 (accepted critical), and when the LAST stack flag is nonzero calls attacker virtual+0x158(target, critical, directionArg) on acceptance. Rejected receives take the type5-only attacker branch (ordinary mob type4 does nothing) and always run attacker virtual+0x148 afterwards.

Player receive override 0x91510: byte +0x4eb nonzero continues regardless of damage; otherwise damage <= 0 is a reject. Script-stack count (singleton +0xc) > 0, or action halfword +0x40 equal 3 or 4, reject through `virtual+0x19c()` (=0x44bbc reaction reset) returning 0. Accepted: attacker nonnull scales `damage = P(damage, B[0x15e])` via 0xa9d8c unless B[0x15e]==100; when the player action is 0 the player commits action3 through virtual+0x50(3,-1,0,0) BEFORE 0x45810; then forwards (damage, attacker, critical, effectSelector, 1, 1) into shared 0x45810. 0x66d7c (UI feedback helper) runs when attacker is null.

Shared 0x45810 RNG with attacker present: status0x21 reject first; last-attacker +0x138 update unless attacker flags+0x1c0 bit0x80; reflect branch ALWAYS draws `R(100)+1` (0x458bc) when nominal damage > 0 and triggers on `B[0x33]=30 >= roll` with `S(target,31,damage) - damage > 0`; HP-leech branch (last stack flag nonzero, damage > 0) ALWAYS draws `R(100)+1` (0x4592e) before its bank check (attacker decoded banks +0x2d0/+0x400); SP-leech draws `R(100)+1` (0x459a6) only after the +0x2d4/+0x404 decoded sum proves > 0. When the TARGET is the GameScriptMgr-designated actor (manager+0x44), one more `R(100)+1` is drawn (0x459ec) with mode-gated presentation. Ordinary fresh mobs/players have zero leech banks and are not designated, so the mob->player transaction consumes exactly the reflect and HP-leech draws. Presentation 0x45660 then 0x44ddc application (1..10 reroll `1+R(10)`), bounded SetHP, and zero HP invokes 0x3fbb0. Positive damage with attacker present additionally calls target virtual+0x148(0,1) (mob: relocated UpdateStatusByPassiveSkill; player: 0x96ee8) and 0x45810 returns the positive-nominal success flag.

### Player victim reaction wrapper 0x94324 (slot +0x194 = 0x94325)

Guards in order: imported no-arg predicate nonzero returns; reaction 1 or 2 (`(u32)(reaction-1) <= 1`) returns WITHOUT any state change — ordinary noncritical mob hits therefore produce NO player reaction; skill-active +0x17b returns; reaction3 consults an imported (player, 3) predicate; GetLiftObject triggers 0x8e3fc(player,-1). Facing: attacker present uses `0x3ca04(player, attacker, 0, 1, 4)` with fallback to facing byte+0x44 and the inverse-direction table; attackerless uses signed +0x44. Reaction3/4 then run a jump table committing a visual action through virtual+0x50 and finally call shared startup `0x46070(player, reaction, attacker, mode, direction)` (0x943fc–0x94408). The exact per-reaction visual action table bytes at 0x943bc remain unresolved (TBB target arithmetic ambiguous in linear decode); the player displacement/recovery of reaction3 is an explicit unsupported boundary — the request itself, its RNG and its admission are fully specified.

### Player cached +0x6ba frame-top refresh (0x90110)

0x90110 is an animation-state installer (calls the PZX-manager import, then 0x4762c(this+0x18c, mgr, animation, r3, three stack args)) that afterwards refreshes the cache: index = animation state byte[state+0], decoded entry = animation+0x10 entries + 12*index, `+0x6ba = u8(-(u8)decodedFrame[0x10])` (0x9013e–0x90152). It is referenced by four file vtable slots (0x1780d4, 0x178360, 0x1785ec, 0x178b04; the 0x178878 slot is relocated to IsQuestNPC and overwrites the file value). Cache initializer 0x90466 writes 0. Native refresh point: whenever the player's action/animation commits, from the committed animation's current frame top byte.

### Implementation boundary

Supported bounded context: fresh ordinary rows 1/2/5, AI0/2, non-slave, no statuses, group2, stationary (no movement decision), no script designation, LoadType0, graphics quality gate explicit. Mob->player transaction order per accepted contact: hit gate R(10000), mob attack sample, scale100, defense, element skipped for element 255 (a real element id 0..3 remains unsupported — probability source 0x3eb44 unproven), critical R(10000) with B[0x82]=85 and floor 0, stat17/18 zero banks, player receive gates + P(damage,80) (B[0x15e]), reflect + HP-leech R(100) draws, radial presentation 21/25 draws gated by graphics quality with player H = height + signExtend8(+0x6ba), 1..10 reroll, HP write, death phase 0 via 0x3fbb0, then 0x7b034 knock selection (R(100) only for noncritical LoadType0), then 0x94324 admission (reactions 1/2 dropped, reaction3 event-only movement). Off-proven-path items left unsupported: mob skills, movement/approach decisions, mob walking, reaction3 player displacement, element probabilities, acquisition cap manager-field provenance, 0x94324 visual-action table bytes.

## Original dialogue/font rendering (2026-09-08)

Read-only recovery of the original bitmap-font pipeline from z3-armv7.thin plus the shipped font assets. Analysis scripts and extracted assets live in /tmp/font-re/ only (ft2 byte-grid renderers, BL/B.W scanners, literal-pool scanners); no source file was modified. VA-to-file-offset is VA-0x1000 throughout. All BL targets below were found with a verified Thumb BL decoder (checked against the known `bl 0xbbcfc` at 0xbd0cc) because linear Capstone sweeps desync on embedded literal pools.

### Asset inventory (ios-launcher/Zenonia3.z3pkg -> Payload/zenonia3.app/font/)

| file | bytes | header (w,h) | bpg = ceil(w*h/8) | glyphs | contents |
|---|---:|---|---:|---:|---|
| synGak9_11.ft2 | 6348 | 9,11 | 13 | 488 | Korean jamo composition set + 5 extras |
| eunjicute_bold_6_12_2.ft2 | 848 | 6,12 | 9 | 94 | ASCII 0x21..0x7E |
| eunjiedge_bold_6_11.ft2 | 848 | 6,11 | 9 | 94 | ASCII 0x21..0x7E |
| synGulimAsc5_11.ft2 | 660 | 5,11 | 7 | 94 | ASCII 0x21..0x7E |
| exB9_11.ft2 | 249 | 9,11 | 13 | 19 | small numeric/symbol set (purpose unconfirmed) |

Each size is exactly `2 + glyphs*bpg` (+2 trailing bytes `01 03` in synGak9_11, unexplained). Every file starts with two bytes (width, height) matching the filename suffix. These are the only font-like assets in the package (5 x .ft2; no font PZX/MPL). Glyph bitmaps are 1bpp, row-major, MSB-first within each byte, `bpg = ceil(w*h/8)` bytes per glyph, glyphs packed back to back after the 2-byte header. Byte-verified renders: synGak glyph 0 decodes as ㄱ, glyph 1 as ㄲ, glyph 228 as ㅣ, glyph 229 as ㅏ; synGulimAsc glyph 0 is `!`.

### ft2 section layouts (from the engine's own loaders)

Loaders are virtual methods reached through the CGcxBitmap vtable at 0x17a8bc (slots: +0x0 = 0xbc491 LoadISOSection, +0x8 = 0xbc445 LoadExtSection, +0x10 = 0xbbb75 ParseFont, +0x18 = 0xbc4f9 LoadEngSection; typeinfo name "10CGcxBitmap" at 0x159a60). That is why none of these have direct BL callers.

- **Eng/ASCII section** (LoadEngSection 0xbc4f8, called for the shipped ASCII fonts): `[w][h][94*bpg glyph bytes][optional 0x61-byte advance table]`. Sets Ext fields [0x66]=w, [0x67]=h, [0x28]=data+2, [0x72]=bpg. Capacity must be >= 94*bpg+2 (0xbc524-0xbc53a). When capacity == 94*bpg+0x61 exactly, [0x2c] = pointer to the 97-byte per-character advance table (used as `table[char-0x20]`, read at 0xbc8e0 with #-0x20 index); the shipped 94-glyph files are exactly 2+94*bpg, so [0x2c] stays 0 and advance falls back to [0x66]+hspace. Char height [0x70] = max([0x70], h).
- **Ext/Korean section** (LoadExtSection 0xbc444): `[w][h][glyphs]` -> [0x68]=w, [0x69]=h, [0x30]=data+2, [0x73]=bpg; capacity check `>= 19*bpg+2` (0xbc468-0xbc47c).
- **ISO8859 section** (LoadISOSection 0xbc490): `[w][h][95*bpg][1 signed first-char-offset byte]` -> [0x6c]/[0x6d]/[0x34]/[0x6e], and [0x6f] = byte at data+2+95*bpg (used as `DrawISO8859_1_Font` char index adjust). No shipped file uses this form.
- **ParseFont 0xbbb74** (returns bool; args this, data, capacity): if data[0..2] == "BFT" (0x42 0x46 0x54) it takes fields from data[3..8] (type byte [0x74] = data[3], w [0x64] = data[4], h [0x65] = data[5]; when data[3] bit7 clear also data[6..8] -> [0x77]/[0x78]/[0x79]; type 2 sets [0x75]=1 else 0x10; type 4 -> [0x75]=2, type 3 -> [0x75]=0xff; sub-byte depth [0x76] = 0x10, or 6 when bit7 set). Otherwise (raw ft2) it sets [0x74]=1, [0x64]=data[0], [0x65]=data[1], [0x76]=2, [0x77]=12, [0x78]=7, [0x79]=4, [0x75]=0. Then bpg = ceil([0x64]*[0x65]/8) -> [0x71], pitch [0x18] = [0x64]+[0x76], and for the Korean case (low byte of data[3] != 0xff) computes component block offsets r8 = 19*[0x77], r6 = 21*[0x78], r5 = 27*[0x79] in bpg units, then allocates a composition cache via operator new (0xd7838) of size `(capacity_arg - [0x76]) - 2350*bpg` when the arg path applies (0xbbca8-0xbbcb0 uses `movw r2, #0x92e` = 2350, the KS X 1001 syllable count) and stores it in [0x14]; [0x70] = max([0x70], [0x65]); [0x1c]/[0x20]/[0x40] become cache sub-pointers spaced by r8/r6/r5 (+0x15/+0x28 paddings at [0x3c]/[0x44]).

For raw synGak9_11 the derived layout is therefore: glyphs 0..227 = choseong (19 initials x 12 rows, blank padded), 228..374 = jungseong (21 x 7), 375..482 = jongseong (27 x 4), 483..487 = five extra glyphs (punctuation-like renders), then 2 trailing bytes. 19*12 + 21*7 + 27*4 = 483 = exactly the component count the parser derives from (12,7,4); the ASCII fonts use 94 glyphs = chars 0x21..0x7E (classification at 0xbca5e: `char-0x21 <= 0x5d`).

### CGxBFont field map (blit/parser consumers)

| offset | meaning | writer |
|---|---|---|
| 0x10 | screen context ptr {+0 width, +0xc bpp(0x10/0x20), +0x10 fb base, +0x44 y offset} | 0xba7dc returns global+8 |
| 0x14 / 0x18 | composition cache base / pitch (w+[0x76]) | 0xbbb74 |
| 0x1c / 0x20 / 0x40 | cache sub-pointers for cho / jung / jong OR blocks | 0xbbb74 |
| 0x24 | current composed glyph row pointer (blit src) | DrawText |
| 0x28 / 0x72 / 0x66 / 0x67 | Eng base / Eng bpg / Eng w / Eng h | 0xbc4f8 |
| 0x2c | optional Eng per-char advance table (97 bytes) | 0xbc4f8 |
| 0x30 / 0x73 / 0x68 / 0x69 | Ext base / Ext bpg / Ext w / Ext h | 0xbc444 |
| 0x34 / 0x6e / 0x6c / 0x6d / 0x6f | ISO base / bpg / w / h / signed first-char offset | 0xbc490 |
| 0x48 / 0x4a / 0x4c / 0x4e | clip left / clip top / clip width / clip height (i16/u16/i16) | setter ending 0xbc43c |
| 0x58 | text color, RGB565 | 0xbbabc |
| 0x64 / 0x65 / 0x71 / 0x18 | parse w / h / bpg / pitch | 0xbbb74 |
| 0x6a / 0x6b | hspace / vspace | 0xbba68 / 0xbba48 |
| 0x70 | char height = max of loaded sections | loaders |
| 0x74..0x79 | format type + composition factors (raw: 1,0,2,12,7,4) | 0xbbb74 |
| 0x7c | per-string ctype/base table ptr used in DrawText | engine |
| 0x80 | optional native (CGxFontIOS/CALayer) text object; 0 = bitmap path | engine |

### Draw call chain with addresses

1. Dialogue popup: `CGsUIPopupText::GetViewLineCnt(CGxBFont*)` 0xb8f84 = (i16)[this+0xc] / (GetCharHeight 0xbba88 ([0x70]) + GetVSpace 0xbba60 ([0x6b])) via the ARM integer divide thunk 0x1422f0. Plane object draw 0xb8250 calls the global function pointer at 0x1782FC (currently 0x71361 -> 0x71360, a popup-state/script switch, [this+4]==6, 26-case TBH at 0x71384) which reaches the text layer.
2. `CGxBFont::DrawText` 0xbc7fc (19 direct BL callers across the UI: 0x4f608, 0x55a6a, 0x59bb8, 0x5d574, 0x60e54, 0x77ea6, 0x78114, 0x81ef6, 0x8ac40, 0xa7a14, 0xa9f1e, 0xaaa48, 0xad672, 0xb1422, 0xb1440, 0xb18e2, 0xb1904, 0xb195e, 0xb5264). If [0x80] != 0 it delegates to the native layer virtual+0x2c (0xbc822-0xbc83c). Measure mode is arg==-1 (0xbc878, strlen via 0x14545c at 0xbc89c). Per char: ASCII 0x21..0x7E advances by [0x2c][char-0x20] when present else [0x66]+[0x6a] (0xbc8d6-0xbc8f0, 0xbca5e); EUC-KR double-byte chars go through a 7-way function-pointer jump table (pool 0xbc7e0-0xbc7f8: 0xb5e0f, 0xb5da6, 0xb5dd9, 0xb5d28, 0xb5cf8, 0xb5d59, 0xb5ca2) that classifies the lead byte via a signed-byte table (`ldrsb [tbl+hi]` at 0xbc6cc) and composes. Wrap/width accumulation and clip test at 0xbc940-0xbca58 (returns total width; optional out params [sp+0x58]/[sp+0x5c]).
3. Composition (inside DrawText, 0xbc722-0xbc7be): memset one cache row (bpg bytes at [0x24], 0x145234) then OR three component bitmaps into it via helper 0xbba90 (args: this, srcPtr, shift; loops `dst[i] |= (src[i] | carry<<8) >> shift` building sub-byte-aligned rows): cho from `[0x30] + bpg*(19*cho + sub)` -> cache (0xbc744-0xbc756), jung from `[0x1c] + bpg*(21*jung + sub)` (0xbc75e-0xbc77a), jong from `[0x20] + bpg*(27*jong + sub)` with jong index read as a signed byte from `[0x40][idx]` (0xbc784-0xbc7a6). Because the component bitmaps occupy disjoint columns, OR produces the composed syllable.
4. Blit `0xbbcfc(this, x, y, width, stack{height, glyphPtr})`: bails if [0x10] null; 0xba7dc gives the screen context; draw origin y+[ctx+0x44]; clip vs [0x48]/[0x4a]/[0x4c]/[0x4e] including partial top/bottom row clipping that advances the source bit pointer (`ip = shift&7`, `sb = 8-ip`, `r8 += width*clippedRows>>3`, 0xbbd40-0xbbd58); full skip when the glyph rect misses the clip rect (0xbbd70-0xbbd8a). Pixel loop (0xbbdca-0xbbe18 for 16bpp, 0xbbe32+ for 32bpp): per set bit writes `[0x58]` (RGB565) to `fbBase + ([ctxWidth]*row + x)*bpp/8`, advancing the 1bpp source with `lsl ip,#1` and a byte reload when the shifted bit walks out. Transparent (zero) bits leave the destination untouched. This is the same occupied-pixel primitive family as the PZF raster handlers in pzf-raster-modes-20260907.md, but keyed by a 1bpp mask instead of a color key.
5. Color: `SetTextColor` 0xbbabc stores RGB565 into [0x58]; with a native layer attached it converts to 8888 (`(r&0xf800)<<8 | (g&0x7e0)<<5 | (b&0x1f)<<3 | 0xff000000`, 0xbbaca-0xbbae8) and calls layer virtual+0x18. `GetTextColor` 0xbbaf4 mirrors this. Shadow/outline text has a dedicated wrapper at 0xbbe8c selected when [0x0c]/[0x38] are set (0xbc83e-0xbc85c); it re-blits offset copies (same blit, adjusted x/y).

### Character to glyph mapping

- ASCII (Eng fonts): glyph index = char - 0x21 (0x21..0x7E -> 0..93), verified by the DrawText range check at 0xbca5e and by the rendered `!"#$%&` sequence at glyph 0 of synGulimAsc5_11.
- Korean (synGak9_11): two-byte EUC-KR/CP949 syllable code; the engine decomposes to (cho, jung, jong) component indices and renders `cache = cho_glyph | jung_shifted | jong_shifted`. The per-component fetch formulas are recovered exactly (19/21/27 factors above); the exact 2350-entry decomposition tables are engine LUTs (the signed-byte classifier at 0xbc6cc plus the [0x40] jong table) and their full byte contents were not transcribed — reproducing KS X 1002 composition arithmetic (s = (hi-0xB0)*94 + (lo-0xA1), then standard cho/jung/jong decomposition) is the implementation-side equivalent and must be validated against rendered glyphs.
- The ObjC news-banner code at 0x25100 maps font file names to types by suffix: hasSuffix "9_11.ft2" (pool 0x250f0 -> 0x15848c), hasSuffix "cute_bold_6_12_2.ft2" (pool 0x250e8 -> 0x158498), else a 4-char ".ft2" compare (0x159a70). These are the ONLY references to the font path strings; no pool word, MOVW/MOVT pair, or relocation points at 0x158480/0x158494/0x1584b4 exactly, so the code path that opens a specific ft2 by full path was not located. A 5-slot font manager with per-slot vtable+4/vtable+0x14 reset calls exists at 0x48ef8/0x48f18 (same family as GetMPLFilePath 0x48e28 / GetPZXFilePath 0x48e74).

### CGxFontIOS (native alternative path)

`IGxFont` vtable 0x17b3f0 (only D0/D1 slots, 0xd51e5/0xd51cd); `CGxFontIOS` vtable slots 0x17b358-0x17b398, externally relocated to GetFontSize 0xd5065 (+0x10), GetTextColor 0xd51ad (+0x18), GetCharWidth 0xd5045 (+0x1c), GetCharHeight 0xd5055 (+0x20), SetHSpace 0xd5069 (+0x34), SetVSpace 0xd5071 (+0x38), GetHSpace 0xd5079 (+0x3c), GetVSpace 0xd5081 (+0x40); the local (non-relocated) slots hold the real draw implementations 0xd4971/0xd4a31/0xd4799/0xd4061/0xd4071/0xd4771/0xd43cd/0xd4029/0xd3ffd. GFColorIOS (0xd5088) wraps UIColor. This is the layer-based text path that [CGxBFont+0x80] selects; the bitmap path above is the original low-level renderer used when the layer pointer is null. Which UI surfaces used which path was not determined.

### Proposed minimal font.rs decoder (mirroring native-port/src/mpl.rs structure)

MplPalettes establishes the house pattern: `parse(&[u8]) -> Result<Self, Error>` with byte-exact validation, no allocation beyond the decoded payload, and an internally tested pure-Rust struct. The equivalent font module needs:

1. `pub struct Ft2Font { width: u8, height: u8, bpg: usize, glyphs: usize, data: Vec<u8>, kind: Ft2Kind }` where `Ft2Kind` is `Ascii94` / `KoreanJamo { cho: usize /*19*12=228*/, jung: usize /*21*7=147*/, jong: usize /*27*4=108*/, extra: usize }` / `Numeric19`. `parse(bytes)` validates: len >= 2, `len == 2 + glyphs*bpg` for the observed files (reject trailing garbage other than synGak's documented 2 trailing bytes), mirroring mpl.rs's offset validation style.
2. `fn glyph(&self, index: usize) -> Option<&[u8]>` returning the bpg-byte 1bpp cell (row-major, MSB first) — the decode is trivial; correctness comes from the index mapping (ASCII `c - 0x21`; Korean composed on demand).
3. `fn char_width(&self, c: char|u16) -> usize`: ASCII `[0x66]` fixed (94-glyph files carry no advance table) plus hspace; Korean cells `[0x68]` (9). Expose `char_height` ([0x70] semantics = max section height) and hspace/vspace fields to reproduce GetViewLineCnt line math at 0xb8f84.
4. `fn compose_syllable(&self, euc_kr: [u8;2]) -> [u8; bpg]`: decompose via KS X 1002 arithmetic, then `OR` the three component cells (bit-OR is exact because components occupy disjoint columns; no shifting needed inside a cell since all three components share the same 9x11 grid and their file cells are already grid-aligned — the engine's shift path 0xbba90 only exists to support sub-byte caching, not because the assets need it).
5. `fn draw_into_rgb565_canvas(canvas, x, y, cell: &[u8], color: u16, clip: Rect)`: reimplementation of 0xbbcfc semantics: per set bit write `color` (RGB565) to the canvas pixel, skip zero bits, respect the clip rect including partial first/last rows (the engine clips whole rows off the source before blitting; the native compositor can equivalently clip at pixel level), 16bpp target matching the existing canvas_rgba pipeline. Shadow/outline = N offset draws of the same cell before the primary draw (0xbbe8c wrapper), exact offsets still to be measured from that function.
6. Wire-in point: the existing RGB565 world canvas (see "RGB565 world integration, 2026-09-08" above) can host dialogue the same way; the font draw is an occupied-pixel primitive over the same canvas, ordered with the existing piece compositor.

Testing vectors available now: glyph cells can be diffed byte-for-byte against /tmp/font-re renders (e.g. synGak glyph 0 bits = rows `#####....` then column 4 vertical; synGulimAsc glyph 0 = `!`); blit behavior vectors: zero bits preserve destination; color [0x58] is written verbatim (no blending) in the 16bpp path; clip-rect miss draws nothing; partial top clip advances the source bit pointer by `width*clippedRows` bits.

### Open items

- The full-path ft2 loader (which manager slot loads which file, and from which UI state) was not located; only the ObjC suffix matcher ties names to types. Static init of the font manager slots is the next trace target.
- The engine's exact cho/jung/jong decomposition tables (LUT bytes around 0xb5ca2-0xb5e0f and the [0x40] jong table populated by the parser) were not transcribed; KS X 1002 arithmetic must be validated against rendered syllables (e.g. 가 should OR glyphs 0, 228+? and jong-none).
- Shadow/outline offsets in 0xbbe8c and the [0x75]/[0x76] BFT-variant semantics for types 2/3/4 are only partially decoded (no shipped asset uses the BFT form).
- exB9_11's consumer (19 glyphs, likely digits) is unconfirmed; hud-number-renderer.asm is the likely counterpart.

### Title popup sound closure: sound 40 plays at construction through CMvSoundMgr (2026-09-08)

Read-only closure of the open "sound40 asset filename / play timing" item from the 0x8aaf0 presentation section. No code, build or device work.

0x8ab30 calls 0xab544(1, NULL, 40, 240, 95, 1, 0, 0, 0); the third argument (r2, kept in r6) is the sound request. 0xab544 delegates construction to 0xaae50 and checks its return at 0xab578: on -1 it returns 0 immediately without any sound. On construction success, 0xab5c6 tests `r6 > -1` and 0xab5cc..0xab5de loads the singleton through GOT0x175124 — `otool -Iv`: `__ZN12CGsSingletonI11CMvSoundMgrE13ms_pSingletonE` — and calls 0xa2654(soundMgr, 40, 0) with stack word -1. Therefore the sound is requested once, synchronously, during popup OPEN (after the popup object exists, before 0x8aaf0's timer clear/SetPause(true)/lockout=15 tail at 0x8ad1e..0x8ad34). The accept callback 0x8a9b4..0x8aa00 contains no sound request: its calls are exactly 0xb6a30 (clear all popups + timer), 0xba6a8 + CMvGameState::SetPause stub0x144d30 (only when event low16==0 and ScriptMgr+0xc<=0), restoreController 0x3954 followed by objc_msgSend with selref0x197b88 = `restoreController`, then return -1. Sound id 40 plays on show only; nothing on OK.

Request chain: 0xa2654 computes request = sound*10 + uxtb(flag) = 400 (0xa265a..0xa2662), calls 0x9974(request, sound, flag), and stores the id at soundMgr+0x14 only when flag!=0 (not here). 0x9974 aborts when a global byte read at 0x997c..0x9986 is nonzero; divides request by 10 (0x998a..0x9994) to recover id 40 with remainder 0 as the per-id variant (0x99a6..0x99ac); validates the id through 0x97b8, which linearly scans a 76-word table (literal 0x1636c0 + PC0x97c4 = **0x16CE84** in __TEXT __const) and returns index 0..75 or -0x4d. Id 40 is entry 36. The 76 entries are byte-identical to the host `soundAssetForID` list in NativeViewController.m, and 0x99f6..0x9a2e performs per-index asset lookup plus string guards and f32 volume configuration. Host mapping: id 40 -> shipped file `040.mp3` (present at the original zenonia3.app root and in the port's native-assets; the host extension rule id==31||id>99 -> .caf leaves 40 on .mp3). Port host-side action: `[self triggerNativeSound:40 looping:NO]` after the titleRewardView content is constructed and before z3_native_title_presentation_present, matching the original construction-success -> sound -> pause order.

### Title popup touch routing closure: 0xb7474/0xb7fa4, open-anim gate +0x1e, dispatch event 0x30000|selected (2026-09-08)

Read-only closure of the open "input-device-specific touch routing" item. No code, build or device work.

Popup open animation: the per-popup draw/update 0xb7730 takes the +0x1e<=5 branch (0xb7738..0xb7742) to animate elements and then adds 2 to popup+0x1e at 0xb7810..0xb7816; popup+0x1e is a signed halfword open-progress counter starting 0. Input dispatch is animated-gated twice: manager touch entry 0xb7474 and key entry 0xb74c0 both take only the TOP popup (manager+0x1c into manager+0x18 array) and only when its signed +0x1e > 5 (0xb748c..0xb7492, 0xb74d4..0xb74da). 0xb7420 is the explicit cancel entry dispatching 0xb7e04(popup, -5).

Touch handler 0xb7fa4 (popup, packed x/y halfwords): first hit-tests via 0xb792c, which iterates popup elements (popup+0x10 array, popup+0x14 count, 0xb793e..0xb795e) and matches ONLY type-3 button elements (byte element+4==3, 0xb7944..0xb7948) through the shared hit-test function pointer at 0xbe182; returns the first hit button index or -1. On a hit, 0xb8000..0xb8024 stores the index into popup+0x22 and resolves it through 0xb76f0 (walks elements counting type-3 buttons until the counter equals popup+0x22, returning that element and its index) so popup+0x22 becomes the element's +0x24 button id, skipped when that id is -1. Dispatch at 0xb8026..0xb8032 invokes popup+4 callback with popup+8 context and event `(0x30000 | popup+0x22)` INLINE, returning the callback value to the manager; a miss returns -1 with no callback. A second dispatch source at 0xb7fd2..0xb7ff4 fires when byte popup+0x35 != 0 and the point is inside x in [display+0x48-0x2b, display+0x48), y in [0, 0x2a] (top-right 43x43), forcing popup+0x22=0x17 (23). popup+0x35 has NO static initializer in 0xaae50..0xab544 (constructor stores only popup+0x24 byte at 0xaaf90 and popup+0x34=height-5 at 0xaaf9a; the object init runs through the runtime pointer at 0x1D58F8, statically 0). The corner-tap path therefore remains unresolved for the title popup and is NOT implemented host-side; the port ignores taps outside the OK rect, which is the provable subset.

Manager tail 0xb74e0..0xb74f2 (touch) and 0xb744a/0xb74a6..0xb74b2: only a dispatch return other than -1 triggers 0xbad64 (clear popup timer) + 0xb69f4 (remove top popup). TitleMgr callback 0x8a9b4 always returns -1, and on acceptance destroys ALL popups itself via 0xb6a30 first, so the manager never double-pops.

Host parity audit against NativeViewController.m (no behavioral defects found): contentTouchesBegan hit rect (197,182,85,20) equals the recovered sole-button rect X+((240-85)>>1), Y+70, 85x20 from the 0xab12c branch at nominal 480x320 (X=120, Y=112); the button element is type 3 with flags byte5=8 per the earlier 0x8aaf0 section. Ordering matches: touch -> hit test -> callback (guard first, accept second): the port's dismissal calls z3_native_title_presentation_callback whose titles.rs model checks the 15-update lockout before any action, equal to 0x8a9b8..0x8a9be returning -1 while TitleMgr+0x184 != 0. Flag composition in lib.rs folds ClearAllPopups=2, SetPause(false)=4, RestoreController=8 in titles.rs action order, equal to the original 0xb6a30 -> conditional SetPause(false) -> restoreController sequence; the port consumes bit1 by hiding titleRewardView, bit3 by resuming HUD/update flow, and preserves script-owned pause by passing script_state=scriptSceneActive?1:0 (ScriptMgr+0xc analogue, count gate per quest-progression-evidence.md line 310). The lockout decrement z3_native_title_presentation_update at runOriginalUpdate entry runs before the popup early-return, equal to TitleMgr update 0x8a7a4 invoked from 0x562fc before the pause branch; the popup +0x1e anim gate (needs 3 updates) is subsumed because both counters advance during the popup's paused lifetime (otherwise the original could never be dismissed). Touch event value: original dispatches 0x30000|0 for the sole button; the bridge's `event as u16 == 0` test makes 0x30000 and 0 equivalent for this callback, and the host now passes 0x30000 for provenance. Nested-callback order previously recovered (grant 0x6758c -> title kind1 at 0x67740..0x67764 -> quest kind4 at 0x67838..0x67846 -> unconditional outer presentation 0x8af9e..0x8afa2) is exactly grantTitleItem's sequence in NativeViewController.m; reentrant title dispatch cannot destroy the session (z3_native_titles_dispatch holds no Rust borrow across the reward callback).

## Startup flow RE: splash/menu/classes/skip (2026-09-08)

Read-only reverse engineering of the retail ARMv7 guest (`z3-armv7.thin`) startup chain plus a routing audit of both host stacks (`ios-launcher`/`src` touchHLE guest, `native-ios/NativeViewController.m` native harness). Addresses are even file VAs (Thumb bit stripped from method IMPs). Method map recovered by parsing `__objc_classlist`/`__objc_data` directly (class ro at obj+16, name at ro+16, baseMethods at ro+20); calls resolved via `__symbol_stub4` (otool -Iv), `__objc_selrefs`, `__objc_classrefs` and `__cfstring`. No code was edited.

### Guest boot chain (original binary)

`UIApplicationMain` -> `MainWindow.nib` (Info.plist NSMainNibFile; creates `Zenonia3AppDelegate` + UIWindow) -> `-[Zenonia3AppDelegate applicationDidFinishLaunching:]` 0x35c8: AdColony init, `[[RootController alloc] init]` (classref 0x198fcc), `-[UIWindow addSubview:[rootController view]]`, resolution probes (`GetResolutionData`/`isSlowDevice`/`setSizeType:`/`SetResolutionData:`), `[[EAGLView alloc] initWithLandscape:size:]` + `setMultipleTouchEnabled:` + `setCenter:` + `start`, delayed `startAnalytics`. The engine (CGsApp/CGsAutomata singletons) then drives UI screens through four RootController methods, each also writing a screen ID to RootController ivar+0xc0: `loadLogoController` 0x65d0 -> id 7, `loadTitleController` 0x6660 -> id 6, `loadMainMenuController` 0x66f0 -> id 5, `loadHtmlController` 0x6810 -> id 4. All switch views through `-[RootController changeUIController:]` 0x7bec: `[old removeView]`, `[newController view]`, `setFrame:`, store at `_currentUIController` (ivar off 0x84 via 0x182bdc), `[new insertView:self]`.

### Bar 1 — GAMEVIL splash

- `-[LogoController viewDidLoad]` 0xf120 only calls super. `-[LogoController insertView:]` 0xf290 = `[self loadAll]; [parent addSubview:[self view]]`. `-[LogoController removeView]` 0xf25c = `[self freeAll]; [[self view] removeFromSuperview]`. `-[LogoController loadAll]` 0xf180 builds the logo entirely in code: `[NSBundle mainBundle]` -> `[[UIImageView alloc] initWithImage:[[UIImage alloc] initWithContentsOfFile:[mainBundle pathForResource:@"ui_logo_gamevil" ofType:@"png"]]]` (CFSTRs 0x17bcc0/0x17b510), stores it in ivar+0x84, `[view addSubview:]`, release. No nib is involved for the logo art; `logo.gif` also ships but is unreferenced here.
- The log line "Unable to load ... LogoController view controller's view by nib, using plain UIView" comes from our fork `src/frameworks/uikit/ui_view_controller.rs:126` (`get_nib_name` finds no `Logo.nib`/`LogoController.nib`). The fallback is benign: it creates a full-screen plain UIView, and `loadAll` still runs and adds `ui_logo_gamevil.png` as a subview. `UIImageView initWithImage:`/`setImage:` (layer contents) and `UIImage initWithContentsOfFile:`/`NSBundle pathForResource:ofType:` are all implemented in `src/frameworks/uikit/ui_view/ui_image_view.rs`, `src/frameworks/uikit/ui_image.rs`, `src/frameworks/foundation/ns_bundle.rs`.
- If the logo still does not appear, the remaining suspects are order/compositing, not this code path: (a) the EAGLView (added after RootController's view in 0x35c8) may cover the logo layer or the engine may not yet have called `loadLogoController` when the white frame shows; (b) `pathForResource:` for "png" must find loose bundle files (they exist: `ui_logo_gamevil.png` is in `Zenonia3.z3pkg -> Payload/zenonia3.app/`, 6894 bytes). Diagnostic plan: log `loadLogoController`/`changeUIController:`/`insertView:` entry and the view hierarchy frame at first render; compare `[UIImage CGImage]` non-nil.
- Engine-side GL splash assets also exist for the same phase: `menu/logo.pzx` (30 frames, first frames 88x9 and 135x124 — animated GAMEVIL mark), `menu/certi.pzx` (rating cert), `menu/TeamLogo.pzx` (1 frame 106x99); engine loads them by the plain names logged at cstrings 0x1594f4..0x159510. A faithful splash = white background + `ui_logo_gamevil.png` (UIKit) with the engine PZX animation behind/instead, advancing on the engine automata's own timing (not a fixed host timeout).

### Bar 2 — Title and main menu

- `-[TitleController viewDidLoad]` 0xe8f8 calls super only. `-[TitleController loadAll]` 0xec78: `ui_title_bg.png` full-screen UIImageView; 6 frames `ui_title_logo0.png`..`ui_title_logo5.png` (CFSTR "ui_title_logo%d" 0x17bc90) as separate image views; `ui_title_touchthescreen.png` (0x17bca0) with its own frame and blinking; version label `"v%s"` (0x17bcb0) in "Arial Rounded MT Bold" (0x17b860). `startTimer` 0xe924 schedules a repeating NSTimer with selector `proc:` (0xeafc) that cycles the logo frames / blink; `touchesEnded:withEvent:` 0xe8e0 reads the tap counter at TitleController ivar+0xb0 and if >10 sets it to -1 (rapid-tap abandon of the intro animation; the engine then switches to the menu).
- `-[MainMenuController loadAll]` 0xd9f8: full-screen `ui_menu_back0.png` + `ui_menu_back1.png` chrome, then a loop (counter at sp+0x68, pair pointer sp+0x6c advancing 8 bytes, `cmp #6`) creating 6 UIButtons from the CFString pair table at **0x17610c** (12 pointers = (normal, `_click`) per button, in order): `ui_menu_newgame`, `ui_menu_continue`, `ui_menu_options`, `ui_menu_community`, `ui_menu_help`, `ui_menu_about`. Buttons get `setAdjustsImageWhenHighlighted:NO`, `setShowsTouchWhenHighlighted:NO`, are added to the view, and are wired 1:1 in order to `clickedBtn0` 0xd0f0 ... `clickedBtn5` 0xd03c via `addTarget:action:forControlEvents:` with control 0x40. An extra `ui_menu_gamecenter`/`ui_menu_gamecenter_click` button (`loadGamevilLiveBtn:` 0xd40c / `clickedBtnGameCenter` 0xcee8), a `ui_btn_gshop` button (`loadGShopController` selref), a Gamevil-points label (`ui_get_more_more_gpoints`/`ui_get_more_gpoints` 0x17bb80, "Arial Rounded MT Bold", `updateGpoint` 0xcfc0) and `startNewsBanner` 0xcca4 complete the screen; `CTitleFlashMgr` (classref 0x19907c, class at 0x1997ec) is started for the flash overlay. `ui_menu_first_reward_kor/eng` (0x17bba0/0x17bbb0) drive `clickedBtnAppFirst` 0xcd78.
- Labels: StrCODE (GST) indices 362..366 = `Continue`, `New`, `Settings`, `Help`, `Community` (our nativeStringAtIndex parity anchors; 362/363 already used by NativeViewController.m).
- Button action body: every `clickedBtnN` is three calls to the engine UI bridge **0xba704(kind, id, param)**: btn0 (New Game) = (3,0x36,0),(2,0x35,0),(3,0x35,0); btn1 (Continue) = (3,0x35),(2,0x34),(3,0x34); btn2 (Options) = (3,0x34),(2,0x33),(3,0x33); btn3 (Community) = (3,0x33),(2,0x32),(3,0x32); btn4 (Help) = (3,0x32),(2,0x31),(3,0x31); btn5 (About) = (3,0x30),(2,0x30),(3,0x30). 0xba704 stores {param,id,kind} into the queue struct at 0x21c4d0 and invokes the engine handler singleton at 0x222eb0; kind==2 additionally calls 0xbad34(0xa100, id, param); special kind 0xa801 = engine exit. Engine UI command IDs therefore run 0x30..0x36 with New Game = 0x36, About = 0x30.
- Guest coordinates already proven live (docs/DEVELOPMENT.md verified-taps): title tap-anywhere `240,160`; NEWGAME `84,194`; empty-slot OK `40,240`; knight OK `40,240`; cinematic SKIP `300,440`; dialogue advance `20,460`. These are portrait guest-space coordinates (the guest is landscape-left internally). They are consistent with a two-column menu: New Game left, Continue right, Options/Community/Help/About below (exact per-button rect assembly in loadAll uses the int table at 0x16cfb4 = {152,213, 246,213, 69,192, 31,133, 328,192, 366,133} with per-button sizes from the image `size`; treat as (x,y) anchors, exact mapping not yet proven — confirm by screenshot before hardcoding).

### Bar 3 — Settings/Options

Original main-menu "Settings" (UIKit button btn2) posts engine event 0x34; the options UI is engine-side (`CMvSystemMenu`, typeinfo 0x158444; state classes `CMvMenuState` 0x158fcc, `CMvTitleState` 0x1595c0, `CMvGameState` 0x1587d8). Persisted options live in `Documents/option.sav` (cstring 0x158454; xrefs 0x38d52, 0x39356, 0x635c6, 0x6a734, 0xad418, 0xd7948). Entry strings, StrCODE indices: SAVE 308, OPTIONS 309, HELP 310, MAIN MENU 311 (in-game/pause menu items), BGM 312, SFX 313, Vibration 314, Quality 315 (values Minimum/Low/Mid/High 325..328), Speed 316 (Slow/Fast 323/324), Sub quick slot 317, D-Pad opacity 318, Manage data 319, Anti-Aliasing 320 (explanations 321/322/387/388: AA + high/standard resolution switch, restart required). The engine's per-boot resolution negotiation seen in 0x35c8 (`GetResolutionData`/`SetResolutionData:`/`SetResolutionSaveData:`) is the same settings system.

### Bar 4 — NEW GAME class select

- Classes are rows of `data/XlsPCNew.zt1` (GXL, 4 rows x 13 cols, col0 = 18-byte string): 0 `Sword Knight` (5,2,160,12,6,10,8,...), 1 `Shadow Hunter` (6,2,140,10,12,6,8,...), 2 `Mechanic Launcher` (5,2,120,5,12,6,13,...), 3 `Nature Shaman` (5,1,100,6,5,10,15,...). Class descriptions are StrPopup 126..129 ("Tenacious melee class wielding the finest sword" / "Agile melee class ... swift claw attacks" / "Fusion long-range class firing deadly mechanical weapons" / "Mystical long-range class who uses natural magic and totem").
- Per-class engine code: `CMvPCSwordNight` (sic) 0x1591d8, `CMvPCShadowHunter` 0x1591c4, `CMvPCMechanicLauncher` 0x1591ac, `CMvPCNatureShaman` 0x159198. Per-class save keys: `NEWGAME_CHARACTER_%d` (cstring 0x158f58, index 0..3). Starter loadouts per class already recovered (quest-progression-evidence.md starting-loadout section: WoodenSword/PracticeClaw/PracticeBuster/PracticeRod via XlsDropItem row0 weapon bases 0/46/92/138).
- Per-class art: `pc/000.pza`..`pc/003.pza` plus `pc/armor/<c>/`, `pc/head/<c>/`, `pc/side_hand/<c>/`, `pc/weapon/<c>/` (pzd parts). Class-select screen resources load by plain name from `menu/`: `Title.pzx` (6 frames), `ZeroGrade.pzx` (cstring 0x159510, xref literal 0x80698 in a CMvStrMgr/sprintf text+touch menu step at ~0x80200..0x80640) — ZeroGrade is the class-select/menu preview sheet by elimination, but its exact layout role is not yet proven. New Game (engine event 0x36) enters the engine menu automata; save slot UI uses `-EMPTY-` (0x158fdc) and `%d/%d` (0x158fe4), slots persist as `Save%d.dat` (0x159004).
- Gating: no unlock gate for classes 1..3 was found in the retail data (all four rows in XlsPCNew, all four `CMvPC*` classes, all four save keys, all four `pc/NNN.pza` sets, all four starter loadouts). Treat "only Sword Knight" as a PORT limitation, not original behavior; if the shipping F2P build gated anything, it would be via the IAP/ZEN layer (`zenonia3.iap.tier*` CFSTRs 0x17bcd0..0x17bd20, `Zenonia3-IAP` keys) — unresolved, low priority. Class confirm/deny: confirm posts the same 0xba704-style engine events and the engine writes `NEWGAME_CHARACTER_%d`; deny returns to the menu automata (exact handler addresses still open).

### Bar 5 — Intro cinematics and SKIP

- Intro assets: `menu/opening.pzx` (8 frames) is the Holy War slide sheet; the intro runs as map 001's script `script/map/001_001.zt1` (decoding: op9 `set_sequence`, op22/21/20 fades, op2 branch, op11 label) with dialogue text from `script/output_dlg` — matches the dev-log target screen "Introduction - Holy War. [Outside Coelrum, Heavenly Realm]".
- SKIP availability is script-driven: opcode 10 handler 0x4e2a0 writes script+0x30 (skip target label); `CMvGameScriptMgr::IsSkipAble` 0x5b85c returns (top script+0x30 != 0). So a cinematic section is skippable only where the script opted in.
- SKIP drawing: inside the dialogue renderer 0x59878 (com/GameUI.pzx; advance indicator at 0x59d0a), after the indicator the chain 0x59d0c..0x59db0 gates on IsSkipAble, takes the CMvResourceMgr UI sheet (mgr+0x10 -> +0xac -> +8 -> +0xc -> +8 -> +0x88 frame table), builds a rect at sp+0x38 (0xccc64), offsets x by CGsGraphics+0x48 and y += 0x14 (0x59d5a..0x59d6c), picks a frame index by modulo animation (smull chain 0x59d90..0x59daa), draws via virtual+0x10 (0x59dc6). Hit test 0x3a798(rect, touch, 1) at 0x59dea against touch coords at world+0xe8/0xea (-1 = no touch -> no dispatch); on hit, 0x4fc6c(scriptMgr, 0xb).
- What skip does: 0x4fc6c requires ScriptMgr+0xc (active count) > 0, takes the TOP script (`array[count-1]`), and for command 0xb calls **0x4d848** = script skip: reads target = script+0x30 (nonzero required), walks the node list from +0x38/+0x2c for the first opcode-9 LABEL node whose operand+4 equals the target, then sets +0x2c to that node, clears pending +0x38/+0x3c, calls 0x55214 (UI cleanup on the app singleton) and zeroes [0x19b768]+0x128. Net effect: jump the script to its opted-in label, dropping all intermediate commands and closing the dialogue UI — NOT a hard exit; unskippable sections (skip label not set) ignore the button.
- Live skip tap proven at guest `300,440` (upper-right in landscape space), which matches the draw site's width-derived x and +0x14 y offset.

### Routing audit of our stacks (what to change, per bar)

Shipping guest path: `ios-launcher/main.m` (`SDL_UIKitRunApp` with `--fullscreen --landscape-left --gles1=gles1_native --no-error-popup`, embedded `Zenonia3.ipa` = `ios-launcher/Zenonia3.z3pkg`) -> `src/bin.rs` SDL_main -> touchHLE `Environment` -> `UIApplicationMain` at `src/frameworks/uikit/ui_application.rs:262` (MainWindow.nib instantiate at :285..304) -> guest binary 0x35c8 chain above. Native harness path: `native-ios/NativeViewController.m` (`viewDidLoad` -> `showBootLogo` -> `showTitle` -> `showMenu` -> `beginNewGame`/`finishIntro` -> `showGameplay`).

1. Splash (guest): no host change is strictly required for the nib fallback; add temporary logging (`loadLogoController` selref hit, view hierarchy) in `src/frameworks/uikit/ui_view_controller.rs` / `src/frameworks/uikit/ui_view.rs` if the logo still misses, and verify EAGLView z-order in `ios-launcher/main.m`/`src/window.rs`. Native harness: `NativeViewController.m showBootLogo` should use `ui_logo_gamevil.png` (asset:) on a white background instead of `logo.pzx` frame 1, and drop the fixed 1.2 s in `runOriginalUpdate` (0x3486) in favor of a tap-to-continue after a minimum hold, matching the engine automata.
2. NEW GAME routing (guest): the guest auto-continues because `touchHLE_sandbox/com.gamevil.zenonia3/Documents/Save0.dat` (+ `option.sav`) exists; the engine boots into Continue using `Save%d.dat`/`MAIN_NENU` state. Controls: quarantine `Save0.dat` (host-side, no code change) or add a host option to hide Documents saves on launch. Native harness: `NativeViewController.m handleTap:` menu branch (x<250 Continue / else New) and `showMenu`'s `--auto-continue`/`ZENONIA_NATIVE_AUTO_GAMEPLAY` dispatch_after block at 2757..2773 are the switches; default flow must be New Game.
3. Menu completeness: guest already renders the original six UIKit buttons (this is the guest's own code) — verify all six are tappable under our UIButton/touch bridging (`src/frameworks/uikit/ui_view/ui_control/ui_button.rs`, `src/window.rs`), extending the verified-taps table with Options/Community/Help/About rows. Native harness: `NativeViewController.m showMenu`/`handleTap:` must be extended from 2 to the 6 original items (assets `ui_menu_newgame/continue/options/community/help/about(+_click).png` are all in the bundle) posting the engine event IDs {0x36,0x35,0x34,0x33,0x32,0x30} through `z3_native_*` equivalents of 0xba704.
4. Settings: implement the options screen against `CMvSystemMenu` semantics (StrCODE 308..320 entries; persistence `option.sav`) in the engine workstream; wire the Settings menu item to it. No guest-side change needed for rendering.
5. Class select: engine workstream implements the class screen (XlsPCNew rows, `menu/ZeroGrade.pzx`, `pc/NNN.pza` previews, `NEWGAME_CHARACTER_%d` write on confirm). Native harness: `NativeViewController.m` hardcodes class 0 (`pc_head_0_000`, `pc_armor_0_000`, `pc_side_hand_0_000`, `pc_weapon_0_000`, `pc_000.pza` in `showGameplay` 2920..2933); parameterize the class index through the slot/confirm flow instead.
6. Skip: engine workstream implements opcode 10 (0x4e2a0) writing script+0x30, IsSkipAble (0x5b85c), and the 0x4fc6c/0x4d848 jump-to-label semantics on SKIP taps at the recovered rect; native harness: add a SKIP button to `showIntro` in `NativeViewController.m` (guest `300,440` upper-right of landscape content) that jumps the intro script VM to its label-1 section (`ScriptProgram::label_successor` already exists in `native-port/src/script.rs`) rather than `finishIntro`'s unconditional `z3_native_game_start_new`.

Open items: exact menu-button rect mapping (int table 0x16cfb4), engine Logo->Title advance timing, ZeroGrade.pzx exact role, class confirm/deny handler addresses, f2p IAP class-gating question.


## Map layer interleaving RE (2026-09-08)

Read-only recovery of the original per-frame map/actor draw order, the terrain tile draw op, and the actor grouping/Y-sort rules. All addresses are Thumb VAs in `diagnostics/re/z3-armv7.thin` (file offset = VA - 0x1000); disassembly via `disasm-thumb-range.py`, literal pools and caller scans decoded from raw bytes with the section table (`__text` addr 0x30a0 offset 0x20a0). No source, engine, UIKit, or asset files were modified. This closes the "upper-layer blend op explicitly unrecovered" caveat in first-town-layer-semantics-20260823.md: all three terrain sections share ONE draw path and ONE op selection; the layer 1/2 distinction is ORDER, not a special blend.

### World draw entry and mode flag

`0x51da8` (world draw callback; quest-progression-evidence.md "world51da8") gates on Graphics+0x4c==0, loads the world object through a global slot, computes `flag = ([arg+0x30] == 0 || [arg+0x30] == 1) ? 1 : 0` (0x51dc4..0x51dd2, where arg is the registered callback argument object), and calls the world composition `0x6e190(world, u8 flag)` at 0x51dd6 (its only BL caller; caller scan over the full text section). `[arg+0x30]` has no recovered writer in the load path (scan of 0x6b300..0x6c340 and world update 0x6bf98/0x6e728); a zero-initialized field makes flag=1 the default mode, so the flag=1 ordering below is the normal-gameplay ordering and the flag=0 branch is a documented alternate, not the proven retail default.

### Proven per-frame draw order inside 0x6e190

Setup: 0x6e1ae/0x6e1bc resolve graphics/world singletons; 0x6e1ec..0x6e21e computes the terrain origin `left = (u8 world+0xf0)*16 - cameraX(world+0xf2) + 0x69f40(world)` and `top = (u8 world+0xf1)*16 - cameraY(world+0xf4) + 0x69f70(world)`; 0x69f40/0x69f70 return table bytes indexed by `(world+0x128) mod N` (smull by literal 0x49929293 at 0x69f4a, remainder 0x69f56..0x69f60; X at table+0, Y at table+1) — a small periodic scroll-phase offset, exact table contents not transcribed. 0x6e222 calls `0x6ab80(world, right, bottom)` which sets the terrain clip per the map type byte at [world+4] through a 10-case TBB at 0x6abae. 0x6e226..0x6e29c is a gated debug overlay (Graphics+8<=1 skip, world+0xe8 bit1, singleton+0x112c>1, player+0x179/+0x44) and is not part of parity.

The interleaved sequence (addresses are the call sites in 0x6e190; "section N" = zt1 section N of the layout at [world+0x214]):

| order | call | what |
| --- | --- | --- |
| 1 | 0x6e2b6 `0x6944c([mapdesc+0x1c], ...)` | terrain section 0 |
| 2 | 0x6e2ce `0x6944c([mapdesc+0x1c]+0x1c, ...)` | terrain section 1 |
| 3 | 0x6e2de `0xb27a8(pmgr, 0, 1)` | particle group 0, sort enabled |
| 4 | 0x6e2ee `0x89a4c(amgr, 0, flag)` | actor group 0 |
| 5 | 0x6e2f4 `0x6de70(world)` | mask16 BGIce tiled overlay (quest-progression-evidence.md) |
| 6 | 0x6e2fe `0xb27a8(pmgr, 1, 1)` | particle group 1 |
| — | 0x6e302..0x6e352 | gated white fullscreen fill (skipped when [slot+8]!=0 or Graphics+0x14<=3); not part of normal parity |
| 7 | 0x6e360 `0x89a4c(amgr, 1, flag)` | actor group 1 |
| 8 | 0x6e374 `0xb27a8(pmgr, 2, 1)` | particle group 2 |
| 9 | 0x6e38c `0x6944c([mapdesc+0x1c]+0x38, ...)` | terrain section 2 = the UPPER tiles, drawn here |
| 10 | 0x6e396 `0x89a4c(amgr, 2, flag)` | actor group 2 |
| 11 | 0x6e3a2 `0xb27a8(pmgr, 3, 1)` | particle group 3 |
| 12 | flag!=0 path, 0x6e3ac: `0x69fa4(world)` clip reset, then 0x6e3b8/0x6e3c2/0x6e3ca `0x89a4c(amgr, 0/1/2, 2)` | ALL CHARACTER groups redrawn ON TOP of every terrain section |
| 13 | 0x6e3d2 `0x89714(amgr)`, 0x6e3d8 `0x89f40(amgr)` | post-draw actor passes |
| 14 | 0x6e3dc flash via world+0x238, 0x6e402 `0x6d048(world)`, 0x6e408..0x6e44a mask4 BGEffect weather | remainder as documented |

flag==0 alternate (0x6e3a6 `cbz` to 0x6e44c): steps 1-11 instead draw ALL kinds (the flag value 0 bypasses the kind filter in 0x89a4c), then 0x89714, 0x89f40, and `0x6e0e0(world)` at 0x6e45a — an attached-object/effect pass iterating [world+0x114]/[world+0x118] drawing frames with vtable+0x10 at op 5 — and NO character redraw. So in the flag=1 normal mode, characters are never occluded by upper tiles, while kind-6/7 objects are interleaved around terrain section 2 by band; in the flag=0 mode everything interleaves and characters ARE occluded. Which maps set the alternate mode depends on the unrecovered [arg+0x30] writer.

The two manager globals are distinct: particle calls load their manager through pointer slots resolved from literals 0x6e48c/0x6e4a4 (e.g. slot 0x175348/0x175160 chains), actor calls through 0x6e490/0x6e4a0 (e.g. 0x1757AC).

### Terrain section draw 0x6944c

Arguments: r0 = section descriptor (three 0x1c-byte entries at [world+0x214]+0x1c; the map layout object also holds cols at +0xc, rows at +0x10, and the frame-list wrapper at +0x18), r1 = the frame-list wrapper, r2/r3 = right/bottom screen bounds, stack: &world+0xf0 (camera/cull struct) and the u8 flag from 0x51da8. Loop (0x69498..0x694fe): screen rows step 16 from top to Graphics+0x3c+Graphics+0x4c, columns step 16 from left to Graphics+0x48, cell = (cullX + columnOffset, cullY + rowIndex) with bounds checks against cols/rows (0x694ac..0x694bc).

Per cell (0x694be..0x6952e): `low = u8[cellAddr*2]` (the low byte of the u16 map cell — same addressing as GetAttrib 0x3d1bc); `if ((low - 1) & 0xff) == 0xff` (i.e. low == 0) the cell is SKIPPED (0x694ca..0x694d0) — the low-byte-zero skip of first-town-layer-semantics-20260823.md, now proven at the render site (cells like map_001's 0x0100 own no pixels). Otherwise `frame = [wrapper+8][low-1]` with bounds against [wrapper+0xc] (0x694d2..0x694dc) — the same {+8 array, +0xc count} wrapper shape produced by the common PZX accessor chain `0x78a14` (0x78a28..0x78a32 returns `[res+8][index]`). The draw call at 0x6950a..0x6952e is `frame->vtable+0x14(screenX, screenY, op, strength, 0)` where `strength = (i8)world+0x10a` (0x6951c, stored to [sp]) and `op = (world+0x10a >= 0) ? 0xa : 0` (0x6946a..0x69476).

All three sections therefore use the IDENTICAL decode and op; the sections differ only in their cell arrays and in position within the interleave. Op 0 is the ordinary PZF draw (PZF dispatch cc984..cc9b0 forwards a zero drawOP as the plain palette/RLE blit). Op 0xa is raster mode 10 with the light/desaturation payload below; world+0x10a is the opcode81 value (handler 4e848 maps operand 0 -> -1, 16 -> 0, else low byte; constructor 0x6c2fa initializes -1; quest-progression-evidence.md), so retail terrain without an opcode81 command draws with op 0 and the upper-layer "special blend" question is closed as: there is none beyond the shared op selection.

### Raster mode 10 (used only when world+0x10a >= 0)

Installation at 0x5cbc2..0x5cbdc: raw handler 0xc3694 through the payload setter 0xc0740 (literal word 0x1189ae + pc -> slot 0x175578), indexed unclipped 0xbebcc and clipped 0xbee30 through setter 0xc0820 (literal words 0x118948/0x1189e2 + pc -> slots 0x175520/0x1755bc). Indexed handler 0xbebcc signature: (dst, src, palette, width, ..., strength at [sp]).

- strength 1..15 (0xbebda..0xbebf6 select this): per occupied pixel with palette color C, `out = sum over 8 terms of (X & mask_i[row strength-1]) >> shift_i[row strength-1]`, where the first four terms use X = C and the last four use X = GRAY(C) (0xbed06..0xbee00; r3 = C at 0xbed2c, r5 = GRAY(C) via the formula below at 0xbed36..0xbed62). Masks are 15 rows x 8 little-endian halfwords at 0x1725a4, shifts 15 rows x 8 signed bytes at 0x172694 (terminating exactly at 0x1725a4+0xf0 and 0x172694+0x78). Row s-1 is the exact binary decomposition of (16-s) weight on C plus s weight on GRAY(C): e.g. strength 8 row = [0xf7de>>1 on C, 0xf7de>>1 on gray] = half/half; strength 1 = T(C,15)+T(gray,1); strength 15 = T(C,1)+T(gray,15). Every term truncates independently in RGB565, exactly the T(v,w) family already documented for RGBBlend16 in quest-progression-evidence.md.
- strength 0 or >15 (fall-through 0xbebf8): full grayscale. `total = (C>>11) + ((C>>6)&31) + (C&31) + 3`; `gray = (total>>2) + (total>>4) + (total>>6)` (rounded mean of the three channels; 0xbebc2..0xbebce in the second path, same computation inside the table path at 0xbed36..0xbed62); `out = (gray<<11) | (gray<<6) | gray`.

RLE/0xffff terminators and transparent-run skips behave like the other indexed handlers (0xbebc8..0xbee1e). strength >15 would read past the 15-row tables; the opcode81 mapping keeps 0..15, and 16 maps to 0, so retail data stays in range; a native port should reject or clamp out-of-range strengths rather than index unchecked.

### Actor group draw, Y-sort, and band rules

Group storage: per group i in 0..2, enable byte at actorManager+i+0x64, header at manager + i*16 + 0x68 with pointer array at +0x6c and count at +0x70.

`0x89a4c(manager, group, flag)` = the group draw: returns the drawn count (the value is discarded by 0x6e190; the side effects are the point). It first calls 0x892ec (0x89a6a), then walks [group+0x6c][i] for i < [group+0x70] (0x89a78..0x89ac4). Per actor: kind = signed byte [actor+4]; classes: kinds 0..5 and 8..14 -> class 1 (characters), kinds 6, 7, >14, negative -> class 0 (objects) (0x89a80..0x89ad0). flag==1 draws class 0 only, flag==2 draws class 1 only, any other flag draws all (0x89a98..0x89aa8). Each drawn actor goes through `0x88638(actor, -1, -1)` (0x89ab0).

`0x88638` = the per-actor draw dispatch: kinds 9..0xe skip the 0x87e20 cull gate, others require it nonzero (0x88640..0x88666); calls pre-draw update 0x87968 (0x8866a); adds camera through 0x69f40/0x69f70 into halfwords actor+0x30/+0x32 (0x88674..0x88690 — the world-to-screen conversion feeding the documented drawX/drawY defaults); then calls actor vtable+0x10 (the player slot resolves to 0x911a9, matching animation-direction-20260907.md) with the (-1,-1) explicit-coordinate sentinel (0x8868e..0x88696).

`0x892ec(manager, group)` = Y-sort before drawing, GROUP 0 EXCEPTED (0x892f8 `cmp r1,#0; beq` returns immediately for group 0; only groups 1 and 2 are sorted). Quicksort (0x89318..0x8960e with partition helpers) comparator: primary signed16 [actor+0x2e], tiebreak signed16 [actor+0x2c], final tiebreak signed16 [actor+6] (id), all ascending — 89 comparisons at 0x89344..0x89374 etc. The initial pivot seed calls 0x87a00(player=[singleton+8], signed16 [player+0x2e]+1, 1, 0) at 0x8961c..0x89628 — the arranged-object Y-offset helper (map-placement-construction-20260907.md), so arranged tiles sort using their player-relative arranged Y. Draw order within groups 1/2 is therefore feet-Y, then X, then id; group 0 preserves insertion order.

Insertion/band rules: `0x89914(manager, band, actor)` appends the actor to group `band` and stores the band at [actor+5]; EXCEPT kind-6 objects with subtype u32 [actor+0x58]==9, which use band-1 clamped to 0..2 (0x8991c..0x89936) — subtype-9 objects shift one band back. `0x89958(manager, actor)` re-inserts an actor into its recorded band [actor+5]. Re-band on movement goes through thunk `0x8b178` -> `0x8b100(manager, key24={kind,group,id}, oldBand, newBand, force)`: found actors are inserted into newBand and then into `newBand - (oldBand - newBand)` clamped 0..2 (0x8b152..0x8b16e) — deliberate multi-band insertion so tall actors sort in adjacent bands. Call sites: 0x86a12 re-bands to 1 during the movement-commit path (after the tile-bounds checks at 0x8699e..0x869d8); 0x86abe re-bands to 2 when the Chebyshev distance between the actor's tile (+0x2a/+0x2b) and [singleton+8]'s tile is <= 2 (0x86a80..0x86ab6) — actors within two tiles of the reference actor move to the front band; 0x87c74 uses the caller's band, defaulting to 1, or keeps the current [actor+5] when actor+0x20 bit 0x20 is set (0x87c4c..0x87c62). The complete per-frame band decision tree (all triggers of 0x8b178 and the initial creation-time band) is not fully enumerated; the mechanism above is proven, the full trigger list remains open. Group teardown/rebuild: 0x89820 rebuilds one group from the fixed slots manager+8/+0xc/+0x10 plus a kind-9 special at [manager+0xc]+0x6e4; 0x899f4 (the documented teardown/reset) calls it for the groups (0x89a0a/0x89a1a); the preplayer rebuild 0x8dba4 walks groups 0..2 (0x8dbdc..0x8dc12) with IsAlive + virtual+90(false) per combat-foundation's reservation section.

Particle groups: `0xb27a8(manager, group, sortFlag)` requires signed byte [manager+0x14+group]==1, calls emitter-list sort 0xb2030 when sortFlag!=0 (quicksort of the group's emitter pointers by signed16 [emitter+0x48] ascending, 0xb2068..0xb20dc), then draws each emitter through 0xb26ac (0xb27ac..0xb27f2). The world pass draws groups 0..3 with sort=1 (Y-sorted), while the later effects pass draws group 4 with sort=0 at 0x52034 (ptc-loader-xref-20260907.md) — particles are depth-ordered with the world, spawned particles after it.

Post-draw passes: 0x89714 walks 20 slots of stride 0x14 at manager+0xa0 through 0x87680; 0x89f40 walks groups 1,2 and calls 0x86908 on each kind-3 NPC. Their exact semantics are not needed for interleaving and remain unidentified.

### Native change plan (NOT implemented; read-only inspection of current tree)

Current behavior: `NativeViewController.m composeWorldAtCamera:` clears the RGB565 canvas, blits `terrainBackImage` (outdoor background underpaint) and then `mapImage` — a FULLY flattened composite produced by `z3_native_map_rgba`/`z3_native_map_composite_rgba` (`render_map_rgba` renders all sections; `render_map_composite_rgba` adds the background map) — before any actor, then draws all actor sprites in one zPosition-sorted pass, then weather/ice/hit-lines/screen effects. This is exactly the flattening P1 describes.

Proven target split (flag=1 normal mode; step numbers from the table above):

1. Terrain images. In `native-port/src/lib.rs`, expose section-range renders instead of one flattened buffer. The existing private `render_map_rgba_mode(map, tiles, first_layer, layer_end, draw_zero_in_base_layer)` is already parameterized for this: add `pub fn render_map_rgba_sections(map, tiles, first: usize, count: usize)` calling it with `draw_zero_in_base_layer=false` (retail rule: skip low-byte-0 everywhere; `map_frame_index` already implements the `(lowByte-1)` decode proven at 0x694ca). Then either (a) a new C bridge `z3_native_map_split_rgba(fg tiles/layout, out_bg, out_upper, &w, &h)` producing two RGBA buffers — bg = sections 0..2 (0 and 1), upper = section 2 only with alpha preserved for its transparent cells — or (b) two calls reusing one `z3_native_map_sections_rgba(..., first_section, section_count, ...)` bridge. Keep `z3_native_map_composite_rgba` for the minimap/compat; the outdoor background map (205/206-style underpaint via `terrainBackImage`) stays a bg-pass input since the original draws it through the separate background/scroll path, not through 0x6944c.
2. UIKit composition. In `composeWorldAtCamera:`, replace the single `mapImage` blit with: bg pass = `terrainBackImage` + sections 0-1 image (mode 0); then actor pass A = OBJECT-classified sprites; then blit the section-2 upper image (mode 0, alpha respected by `z3_native_canvas_blit`); then actor pass B = CHARACTER-classified sprites. Classification maps to the proven kind classes: engine-tagged actors (`view.tag > 0`, player costume layers) are kinds 0..5/8..14 = characters; scenery placement views are kind-6/7 objects. The minimal faithful first step given the current single actor loop: draw all object/scenery views, blit upper, then draw player+NPC/mob views — this reproduces "upper tiles occlude scenery, never characters". Full parity additionally needs the three-band split (group 0 objects insertion-ordered around section 0/1, groups 1/2 Y-sorted around section 2) with the 0x892ec comparator `(y=+0x2e, x=+0x2c, id=+6)` replacing the zPosition sort BETWEEN actors; keep the recovered costume-internal five-slot order untouched (animation-direction-20260907.md) since it orders pieces INSIDE one actor's blit group. Per-band re-sort each frame (the original re-sorts in the draw call itself) — sort a copy, never mutate engine actor order.
3. Shadows and attached effects stay glued to their actor: the original draws each shadow immediately before its body inside the same group pass (animation-direction-20260907.md), so each pass A/B iteration keeps the existing shadow-then-pieces sequence. `renderIceWeather` (mask8 6e028 semantics) correctly belongs to the later effects pass and should not move; if mask16 BGIce (0x6de70 tiled frame1) is implemented later, its proven slot is between actor groups 0 and 1 — BEFORE the upper blit.
4. Blend op plug-in. No upper-specific blend exists in the original; when script opcode81 support lands (world+0x10a analogue), add raster mode 10 to `Rgb565Canvas`/`composite_rgb565_with_payload` dispatch in `native-port/src/animation_player.rs` (read-only today; the file just gained the additive CostumeLayer/CostumePlayer API — do not disturb it): mode 10, payload = strength 0..15, per the exact recipe above (`T(C,16-s)` on color terms rows at 0x1725a4/0x172694, GRAY terms using the rounded-mean gray, strength 0 = full gray, reject >15). It is destination-independent (source-only transform), so it can be applied per-pixel in the existing blit loop; the UIKit terrain blit then passes `mode:10 payload:strength` for maps with a nonnegative script light value and `mode:0` otherwise. Partial-alpha RGBA tiles are a native extension as documented in pzf-raster-modes-20260907.md; mode 10's exact arithmetic must be computed on RGB565-quantized values to match.
5. Tests (proposed, retail-data driven): a three-section layout renders sections 0-1 into bg and section 2 into upper with the section-2 pixels absent from bg; low-byte-0 cells skipped in both; a kind-6 scenery view occluded by upper tiles while the player view is not (flag=1 mode); Y-sort comparator vectors (y then x then id; group 0 unsorted); mode 10 strength 1/8/15 exact RGB565 vectors from the table rows and the grayscale formula vectors at strength 0.

Open items: the [world/callback-arg+0x30] writer that selects flag=1 vs flag=0 (everything-interleaved) mode; the complete band-assignment trigger list for 0x8b178 (0x86a12/0x86abe/0x87c74 recovered; creation-time band source not); exact identity of 0x89714/0x87680/0x89f40/0x6d048; the 0x69f40/0x69f70 scroll-phase table contents; whether any shipped maps rely on the flag=0 everything-interleaved mode (characters occluded), which would change the UIKit pass order above.
