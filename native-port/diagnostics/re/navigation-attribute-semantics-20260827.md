# Navigation attribute semantics recovered from ARMv7

Date: 2026-08-27

All addresses are Thumb VAs in `native-port/diagnostics/re/z3-armv7.asm` /
`z3-armv7.nm`. Each helper takes the recovered high attribute byte in `r0`
(`uxtb` first) unless a second bool parameter is noted.

## Proven helpers

| Symbol | VA | Recovered behavior |
| --- | ---: | --- |
| `IS_WATER_ATTR(u8)` | `0x46d90` | `(attr & 0x02) != 0 && ((attr >> 3) & 1) == 0` |
| `IS_LADDER_ATTR(u8)` | `0x46da8` | `(attr & 0x04) != 0 && (attr & 0x20) == 0 && (attr & 0x01) == 0` |
| `IS_KNOCKBOUND_CRASH_ATTR(u8)` | `0x46dc4` | `(attr & 0x01) != 0` |
| `IS_ICE_ATTR(u8)` | `0x46ddc` | `(attr & 0x02) != 0 && (attr & 0x08) != 0` |
| `IS_OCCUPY_ATTR(u8)` | `0x46df4` | `(attr & 0x40) != 0 || ((attr >> 7) & 1) != 0` |
| `IS_UPSTAIR_BRIDGE_ATTR(u8)` | `0x46e04` | `(attr & 0x20) != 0 && (attr & 0x04) != 0` |
| `IS_MOVABLE_ATTR(u8, bool)` | `0x46e1c` | `!KNOCKBOUND(attr) && !(attr & 0x01) && (ignore_occupy || !OCCUPY(attr))` |
| `IS_MOVABLE_ATTR_BRIDGE(u8, bool)` | `0x46e58` | `!KNOCKBOUND(attr) && !(attr & 0x20) && !(attr & 0x04) && (ignore_occupy || !OCCUPY(attr))` |
| `IS_MOVABLE_ATTR_DOOR(u8, bool)` | `0x46e9c` | `!KNOCKBOUND(attr) && !(attr & 0x01) && !(attr & 0x20) && !(attr & 0x04) && (ignore_occupy || !OCCUPY(attr))` |
| `IS_MOVABLE_ATTR_UPSTAIR(u8, bool)` | `0x691cc` | `!KNOCKBOUND(attr) && IS_UPSTAIR_DOOR(attr) && ((attr >> 5) & 1) != 0` |
| `IS_UPSTAIR_DOOR(u8)` | `0x88adc` | `(attr & 0x20) != 0 && ((attr >> 2) & 1) == 0` |
| `IS_FOOT_ATTR(u8)` | `0x97354` | `(attr & 0x08) != 0 && (attr & 0x10) == 0 && (attr & 0x02) == 0 && ((attr ^ 1) & 1) != 0` |
| `IS_SAFEZONE_ATTR(u8)` | `0x3e444` | not disassembled in this pass; address recorded |

## Corrections to the current Rust model

- `occupied_attribute` in `native-port/src/map_navigation.rs` currently treats
  `0x40` and `0x80` as a combined mask (`0xc0`). The recovered predicate is
  `0x40 OR bit7`; `(attr & 0xc0) != 0` is equivalent to that OR, so the
  existing behavior is confirmed by `0x46df4`.
- The current `ice_attribute` matches `0x46ddc` exactly.
- The current `upstair_door_attribute` (`attr & 0x20 && !(attr & 0x04)`) is
  equivalent to the recovered `(attr & 0x20) != 0 && ((attr >> 2) & 1) == 0`,
  so the door predicate is confirmed.
- `IS_MOVABLE_ATTR_DOOR` excludes any attribute with bit `0x01` even when
  `ignore_occupy` is true; the current `movable_attribute` mirrors the plain
  form only. The door/bridge variants are traversal predicates, not the
  general walk test, and remain unused by engine movement.

## Portal evidence status after this pass

- Map-side data does not encode portal destinations. The recovered helpers
  classify stairs/doors for movement; none of them produce a map ID.
- `CMvMap::IsUsePortalMap` (`0x6ec58`) reads the XlsMap role column through
  the map data manager and compares it against `0x3`, `0x4`, and `0x5`; those
  roles are portal-enabled. This is a gate, not a destination.
- Across all 219 parsed maps, 17,127 cells carry the `0x20` door/stair family;
  49 maps contain them. Only 14 of those maps have any `script/map/%03d_%03d`
  file, so map scripts cannot explain most portal cells either.
- The `script/map` path format string exists (`0x158700`), and every parsed
  `script/map` file begins with opcode 9 (`set_sequence`, 60 files) or 26
  (`wait`, 3 files). The `%03d_%03d` pairs are per-map event sequences, not
  per-portal teleport tables.

Conclusion: the retail teleport table must live outside map data and outside
`script/map`. Remaining candidates are the `XlsWorldMap` table linked through
`CMvMap::GetMiniMap` / `GetBackgroundMapID` and a move/exit table searched
separately. Z3-04 stays partial until that table is identified with an
address or a data correlation.
## 2026-08-27 XlsWorldMap / XlsMap column-11 correlation (unresolved lead), no code change

- The name-pointer table for `CMvXlsMgr` starts at VA `0x177cb8`; `XlsWorldMap`
  is entry 27 of 30. `CMvXlsMgr` exports no per-table accessor symbols, so the
  consumer could not be traced to a column index this session.
- GXL layout re-check: `XlsMap` `rec_start` is `10 + ccol = 29` (the earlier
  `offset 12` reads were misaligned); name is `str[30]` at column 0 and
  `u16@41` is column 11. `XlsWorldMap` is 20 rows x 35 B with 32 typed
  columns (`rec_start = 42`).
- New data correlation: `XlsMap` column 11 (`u16@41`) holds a nonzero value on
  40 maps; 33 distinct ids in `[6,137]`, and 28 of 33 exactly match ids present
  in the `XlsWorldMap` byte stream. The five exceptions are `11` (Central
  Shade Woods), `35` (Miro Woods), `41` (Southeast Cloud Plateau), `64`
  (Historic Site Platform), and `137` (Empty House); two further maps store
  the `65535` sentinel.
- `XlsWorldMap` decodes as a packed id stream with `0xFF` as an id separator
  and `0xFE` rows as masks (28 `FE 00 00` terminators). Examples:
  `7|8|9`, `16|14|15`, `25|27|131`, `1|2|3`. The `0xFF` groups look like
  adjacency/node lists, and ids `65..99,106,108,115,116,130,131,136` form a
  second id family (interior/exit ids). `StrMaptheme_Name` provides 38 theme
  labels (`Akun Temple`, `Shade Woods`, ...) that plausibly label world nodes.
- Verdict: this is a repeatable data correlation, not a code-proven semantic.
  Column 11 could be a world-node id or a minimap/world-sprite id. Proof
  requires finding the accessor that reads XlsMap column 11 (the
  `CMvXlsMgr`-side getter chain) or the world-map UI code that consumes the
  node stream. Until then Z3-04 stays partial and `UnknownPortalReason` stands.
  Next concrete step: locate `IsUsePortalMap` GOT callee (`0x1753e8`) at
  runtime, or hook the Simulator app to log `0xba514(table, 11, row)` hits.
- Supplemental correlation: interiors (houses/shops) carry a second world-id
  family in XlsMap byte 47 (distinct values 6, 10, 36, 38, 40, 59, 77, 99,
  106, 108, 15, 54, 71, 86, 69, 51 across 19 maps; all are present in the
  XlsWorldMap id set). Chief-of-Delfoy House carries 15, which is also Shade
  Woods Cemetery\u0027s column-11 id, so byte 47 cannot mean parent exterior
  world node. It is consistent with a minimap/world-sprite or door-exit id.
  This does not change the verdict above: column-11/byte-47 semantics remain
  unproven, and the accessor hunt (runtime GOT 0x1753e8 or instrumenting
  0xba514) is still the required proof.
## 2026-08-27 GOT/bind identification attempt (inconclusive; method recorded)

- Parsed the fat Mach-O directly (ARMv7 slice at file `0x24c000`, `__TEXT` VM
  `0x1000` size `0x174000`, `__DATA` VM `0x175000` file `0x174000`).
- `__nl_symbol_ptr` covers `0x17501c..0x175c4c` (780 slots); GOT `0x1753e8`
  maps to indirect index 243/250 depending on whether the `__dyld` section
  holds indirect entries. Reading the table gives `_printf`/`_puts` for those
  candidates, which contradicts the `cmp 3/4/5` call shape, so the index base
  is not yet pinned.
- The committed `z3-armv7.asm` listing is offset from the fat-slice bytes by
  `-0x24` with at least one dropped word inside `IsUsePortalMap`; the listing
  also prints its own literal-pool words as pseudo-instructions. Every static
  GOT-literal resolution therefore disagrees with the observable bytes.
- Verdict: the callee of the first call in `IsUsePortalMap` (the one whose
  result feeds the `0x3/0x4/0x5` role comparison) is NOT resolvable from the
  current evidence artifacts. No semantic claim about column 11 is possible
  from this pass, and none was made.
- Next step (recorded for the following session): regenerate a clean thin
  ARMv7 disassembly with correct rebasing (e.g. disassemble the slice at its
  own `__TEXT` VM with a current toolchain), or attach `lldb` to the
  Simulator app, break on `CMvMap::IsUsePortalMap`, and read the resolved
  GOT and the returned role value for a known portal map (e.g. 014).

## Exit metadata recovered (2026-09-08)

Supersedes earlier assertion that transitions are outside map data. Ten-byte map-header metadata records contain source x/y bytes0/1, inclusive x/y extents2/3, signed destination map4/5, additional control byte6, gate byte7, and destination x/y8/9. Runtime6cbd0 iterates buffer+28/count+2c at stride10;6cbf0..6cc0a passes bytes0..3 to GsInRect(int,int,int,int,int,int), nonlazy pointer1751a4 resolving3b3f0. That helper compares inclusive source through source+extent; zero-width/height records are intentional edge lines.6cc5e..6cc74 sends signed destination4/5 into quest checks.6c65e..6c68e derives runtime gate7 from destination XlsMap column12 and quest state.6cdea copies ten-byte selection to map+12c;6b1d6 reads signed destination+130 and6b1de..6b1ee supplies fallback arrival coordinates+134/+135 when destination0. Exact control byte6 semantics remain incomplete; native arrival_mode is a structural label, not a proven direction enum.

Added MapExitRecord/exit_records() and inclusive hit check. Retail map001 exit source(42,22),extent(0,2) ->map002 arrival(2,30), bytes6/7=(1,0). Reverse map002 exit(0,29),extent(0,1) ->map001 arrival(40,23),bytes6/7=(3,0).13 map-navigation tests pass /tmp/z3-exit-record-tests.log. Existing attribute-based portal-candidate API is still separate and unresolved; callers should use recovered metadata, not stair attributes, for these room links. Actual runtime transition scheduling, gate checks, player positioning and arrow rendering remain to integrate. No build/install/save/phone/audio action this pass.

2026-09-08 arrival facing:8d9f4 reads selected record+6(map+132) signed into virtual50 direction argument;8dab2 similarly passes it to player placement91ed8 with packedarrivalcells+134/+135. Native load_exit_destination validates original exitindex/currentplayercell/positive targetID/cardinalfacing, parses target and validates arrivalbounds before mutation, then installsmap once and appliesrecordarrival. It is an explicit transition primitive; no automatic gate approval.54 engine tests pass /tmp/z3-room-exit-load-tests.log including map2->1 at(40,23)west and map1->2 at(2,30)east, scalar balance preservation, malformed/wrongmap/index rejection. Initial facing assertion used retail0..3 instead of engine snapshot8way and failed; corrected to snapshotWest4/East0. Quest test now traversesmap2exit then runsretail001_001 underinactive/active/ready/completedquest2, verifying Regret table3 at(34,17)onlyactive/ready. Runtimegate6a8e8 and6cc3c, destinationquest checks, menu/fade scheduling, visitedstate and UIKit transitioncall remain unconnected.

2026-09-08 destination quest gate:6c630 refreshes each exit runtimebyte7 from destination XlsMap column12. Zero prerequisite ->gate0; positive requiredquest ->gate1 only when signed queststate<=0, otherwisegate0 (active1/ready2/completed3 allopen). QuestProgression::destination_quest_gate and C z3_native_quests_map_gate recover this one gate without changing quest state. C returns0open,1locked,-1unknown/invalid; missing legacyquestsession can resolve ungatedmaps but cannot fabricate requiredqueststate.19quest tests pass /tmp/z3-destination-quest-gate-tests.log including realgatedmap prerequisitechain, inactive/active/ready/completed and null/truncated/badmap inputs. This is not the full6cc3c exit evaluator: script/globalmode checks6a8e8, optional9a3b0 branch, first-entry detection239, destinationtype4 and special-map/confirmation paths remain distinct.
