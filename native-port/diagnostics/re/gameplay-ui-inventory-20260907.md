# Original gameplay UI inventory — 2026-09-07

## Scope and evidence standard

Retail source: `build/evidence/guest-package/Payload/zenonia3.app/` (asset paths below are relative to this directory). Binary: `native-port/diagnostics/re/z3-armv7.thin`, SHA-256 `a8255f4f26d80f32f208906e41f517fb4e9591be9e4ff8b9e76930f81055da82`. The requested `diagnostics/re` evidence is physically under `native-port/diagnostics/re` in this checkout.

This is an inventory of recovered original UI surfaces and their implementation evidence, not a claim of complete behavioral or pixel parity. Exact unresolved callers, frames, and labels are identified explicitly. No implementation changes, builds, audio, phone operations, service requests, or runtime experiments were performed. Only this document was written; existing dirty work was preserved.

Addresses are unslid ARMv7 virtual addresses. Function addresses are even; stored Thumb pointers have bit 0 set. Newly inspected ranges were decoded directly from the thin Mach-O with `disasm-thumb-range.py`, whose section mapping comes from `otool -l`. Retained symbols and relocation records corroborate class identity. Do not attribute a stripped function to the nearest preceding `nm` symbol. Zero words in unresolved relocation slots do not mean absent methods.

Evidence references below: **BIN** = direct thin-binary inspection; **NM/REL** = `z3-armv7.nm` / `z3-armv7-relocs.txt`; **HUD** = `hud-assets-20260907.md` and its named assembly captures; **SCRIPT** = `script-dispatch-table-20260907.tsv`, `script-conditional-scheduler-20260907.md`, `script-runtime-2026-09-07.md`; **QUEST** = `quest-progression-evidence.md`; **HELP** = retail `help_eng.html`. Historical notes contain superseded hypotheses: use their final corrections, especially HUD resource identity, resolution selection, and script flag/scheduler polarity.

## Priority result: actual dialogue renderer and trigger contract

### Class and call chain

**The full gameplay dialogue frame is rendered by the `CMvGameUI` subsystem, through a non-polymorphic dialogue state block at `CMvGameUI + 0x20`. It is not established as a separately named `CMvDialogue` class. `CMvTalkBoxEffect` is a different world-effect path.**

| Role | Original address / caller | Direct evidence |
|---|---|---|
| Owning singleton | `CGsSingleton<CMvGameUI>::C2` `0x5b87c` | Constructor resolves GOT `0x17513c` and stores the singleton. Opcode 29 resolves exactly the same GOT at `0x50832..0x50838`; GOT points to `0x19b5c8`. This fixes ownership without relying on address proximity. |
| Actor-backed dialogue setup | `0x56380` | Receives dialogue block, actor pointer, text, expression selector, and choice flag. Stores actor at block `+8`, expression at `+0`, clears explicit name at `+0x10`, stores choice byte at `+0x24`, calls text setup `0x55114` at `0x563cc`. |
| Explicit-name dialogue setup | `0x55274` | Copies name into owned buffer at block `+0x10`, clears actor `+8`, stores choice byte, calls `0x55114` at `0x552b2`. Used by opcode 51 at `0x50a60`. |
| Gameplay draw caller | `0x5b706 -> 0x59e9c` | Passes `CMvGameUI*`, mode 2. Wrapper adds `0x20` at `0x59ea0`. |
| Alternate draw caller | `0x51ed6 -> 0x59ea8 -> 0x59e9c` | Second original caller, also mode 2. Enclosing stripped function name not assigned. |
| Visibility gate | `0x59e84` | Calls renderer only when block `+8` (actor) or `+0x10` (explicit name) is nonzero. Loads page `+0x1c` and reveal count `+0x18`. |
| Full frame renderer | **`0x59878`**, direct caller **`0x59e96`** | Selects GameUI resources, frame/backing, portrait, name, text, advance indicator, and skip affordance; returns at `0x59e20`. |
| Input / page advance | `0x55220` | Called by op29 `0x5086e`, op51 `0x50a4a`, op52 `0x5093e`, and gameplay input `0x56d82`. |
| Dismiss / release | `0x551b0`; wrapper `0x55214` | Clears actor, preserves previous actor at `+0xc`, frees name/text, clears pointers, restores related UI state. |

### Why dialogue does or does not appear

1. The script dispatcher must actually execute the command. Opcode 29 is **yielding**, not an inline notification. Conditional skip dispatch `0x4e1d4` with flag 1 suppresses handlers. The scheduler at `0x4d4c0` preserves continuations across yields; flattening commands into an unconditional transcript can show dialogue that retail would never trigger.
2. **Opcode 28 `0x4ed28` writes script `+0x10`.** Opcode 29 passes this to setup `0x56380`, which stores it as dialogue block `+0`. Renderer `0x59a76..0x59a88` uses it as a portrait-frame index clamped to the resource's last frame. Thus it is an expression/portrait selection input, not sufficient evidence of an actor/speaker-ID opcode.
3. **Opcode 29 `0x5081c` resolves the current script actor** via `0x4d704(-1)` at `0x5082e`. Resolver uses script `+0xc`, treats `0x2710` as null, otherwise resolves a packed actor handle via `0x8a7b4`. When both GameUI `+0x28` and `+0x30` are zero, op29 resolves its text through `0x4e0b8` at `0x508a2`; only non-null text reaches setup at **`0x50862 -> 0x56380`**.
4. Once active, op29 requires input object `+0x14 == 1` (`0x50850..0x50854`). Its key at input `+0xc` reaches `0x55220`. It keeps returning the same command while actor/name remains active. After both clear, it returns script continuation `+0x38` if present, otherwise command `+0x10`. A fixed timer is not this contract.
5. **Text alone does not satisfy the draw gate.** Actor-backed op29 with a null resolved actor and no explicit name cannot pass `0x59e84`, even if text was allocated. Preserve the actor context when reproducing the dialogue flow.
6. **Opcode 51 `0x509c8` supports explicit name/body strings**, resolving both through `0x4e0b8`. Negative references use a static fallback; null resolved pointers prevent setup. At `0x50a5e..0x50a60`, it calls `0x55274` with name/body. It uses the same active-state/input/dismissal wait as op29. This is the path for dialogue without a live actor portrait.
7. **Opcode 52 `0x508d0` is a choice-capable sibling:** stack choice flag 1 at `0x50914`, setup caller `0x50918`, input delay counter greater than `0x1e` at `0x50906..0x5090a`, result handling at `0x50946..0x5096e`. It exists in the original dispatch table but has **zero occurrences** in the inspected 377 shipped scripts. Do not assume an observed retail choice scene from its existence alone.

`0x55114` formats/copies the text and resets selected choice, reveal count and page. It computes page count via `0x546cc` with three lines per page (`0x5515c..0x5516c`). Width helper `0x53db4` uses display width minus 100 with a portrait, and adds 65 for the no-portrait case. `0x55220` first reveals the remainder of the current page; subsequent activation advances page; the final page closes. When choice byte `+0x24` is set, raw keys `0x0e` / `0x0f` select 0 / 1 and `0x10` confirms. These are guest key codes, not proven UIKit button labels.

### Exact frame and asset recovery

Renderer `0x598a4..0x598b0` follows the same resource chain as the proven HUD: resource manager common table `+0x10`, record `+0x28` = **`com/GameUI.pzx`**. Its embedded PZF section begins at file offset **`0xae`**; there are 69 composite frames, distinct from 68 raw images. Independently decompressed this section in memory and checked frame boundaries and piece consumption against existing parser rules.

| Composite | Expanded PZF offset / length | Original usage and composition |
|---|---|---|
| **31** | `0x9a2` / 203 bytes | Backing. Selected by frame-array byte offset `+0x7c` at `0x5994a` / `0x5998c`; drawn at `0x599b2`. Sixteen pieces of raw image **44** (120×1), x 0/120/240/360, y −64/−65/−66/−67; effect 102 payloads 9/7/5/3. Metadata rectangle `(2,-63,477,63)`. |
| **29** | `0x904` / 79 bytes | No-actor/default branch `0x59e08`, or portrait-side branch. Name rectangle `(10,-61,46,14)`, body rectangle `(10,-41,205,35)`. Five raw-image **46** (71×1) pieces at x 11/14/19/35/25, y −46, effect 102 payload 5. |
| **30** | `0x953` / 79 bytes | Actor portrait branch with side flag zero, selected at `0x5993c`. Name rectangle `(86,-60,46,14)`, body rectangle `(85,-41,132,35)`. Five raw-image 46 pieces at x 86/89/94/110/100, y −46, effect 102 payload 5. |

Frame selection at `0x59936..0x59940`: side zero -> 30, nonzero -> 29. Actor kind 0 has a special player-name/portrait path; kind 3 uses table 9 field 0 for face resource selection (`0x598f2..0x59914`). Other kinds or unavailable face ID fall to frame 29. Actor direction `+0x44 == 3` determines side in these branches. Face assets exist as **`face/000.pzx` through `face/009.pzx`**; the exact table-row-to-file loader mapping was not independently closed here. Portrait draw sites `0x59ab4` / `0x59ad6`; fallback actor sprite draw at `0x59b5c`.

The overall draw origin is **x=0, y=display[+0x4c]+display[+0x3c]**. At logical 480×320 with display offset zero, backing rectangle is `(2,257,477,63)`, upper strips y253..256. Frame 29 body metadata becomes `(10,279,205,35)` and frame 30 `(85,279,132,35)`; these are source metadata rectangles, not the final wrapping width. The renderer separately computes width through `0x53db4` and adjusts text y using a settings byte. It also calls a background primitive at `0x59982` and border primitive `0xae480` at `0x599e8`, using RGB `(225,201,165)`. **A static texture crop is insufficient.** Effect 102 is indexed metadata, not a literal opacity number; see `pzf-indexed-layout-20260907.md` / `pzf-raster-modes-20260907.md`.

Text draws through **`0xad030` at `0x59c9c`**; name through `0x5ca6c` at `0x59c16`. Reveal count rises by two, clamped to page count, at `0x59ca2..0x59cb4`. After reveal completes and global tick bit 4 is set, raw image **17** (`8×9`, frame-array offset `+0x44`) draws via virtual slot `+0x14` at `0x59d0a`: original blinking advance cue.

Skip: **`0x59d1c` calls `CMvGameScriptMgr::IsSkipAble` (`0x5b85c`) through GOT `0x175480`**. The PC-relative literal resolves to that slot, and `otool -Iv` identifies its indirect symbol as `__ZN16CMvGameScriptMgr10IsSkipAbleEv`. The method returns false when manager `+0xc <= 0`; otherwise it reads the last script pointer from manager `+8` array and returns whether that script's `+0x30` is nonzero. This closes the original skip visibility condition. The ensuing branch uses Keypad record `+0xac`, PZF **34** metadata, draws GameUI animated frames **63..65**, hit-tests via `0x3a798` at `0x59dea`, then calls **`0x4fc6c(11)` at `0x59dfa`**. An analogous skip/input branch exists at `0x5b6f6`. This is a separate affordance from ordinary page advance.

### World text / talk effects are separate

Opcode **76 `0x4e498`** scales x/y by 16 and calls **`0x8c5e8` at `0x4e4d6`**. That function creates object kind `0x0e` through `0x8bcec`, sets text/reference and effect fields, invokes virtual `+0x70`; this is a world-positioned effect path. `CMvTalkBoxEffect::DoLoad` is retained at `0x48df8`, RTTI string at `0x1585fc`. The exact object-factory case linking kind 0x0e to that class was not followed here. Neither the name nor op76 justifies substituting this effect for full-frame dialogue.

### Retail trigger corpus

Read-only decompression/parsing of all **377** `script/{call,com,map,quest}/*.zt1` files consumed every byte. Command indices below are zero-based. Counts: op28 **2412**, op29 **3413**, op51 **33**, op52 **0**, op76 **130**.

| Concrete trigger location | Command / operands |
|---|---|
| `script/call/010.zt1` | command 25: op29 `(type1,65541)` -> dialogue index 5 |
| `script/call/012.zt1` | command 43: op28 `(type3,0)` expression selection |
| `script/call/113.zt1` | command 145: op51 `(type1,0xffffffff)`, `(type1,67982)` -> fallback name and dialogue index 2446 |
| `script/call/011.zt1` | command 110: op76 `(44,11,65570,30,1)` with types `(3,3,1,3,3)`; text index 34 |

The actual text resource is `script/output_dlg.zt1`; adjacent `output_dlg.dlg` is existing raw dialogue evidence. Type1 references split high/low halves in original `0x4e0b8` calls; the corpus's `0x10000` text namespace corresponds to index `value-0x10000`.

An NPC not appearing is upstream of the frame renderer: corrected SCRIPT evidence shows `map/001_001.zt1` quest-2 state zero skips its reveal blocks, while states 1 and 2 converge on label 1 and execute op27/op31/op36. `script-flag2-20260907.md` establishes quest flags at `0x21bd8c`, separate from day/night header `0x21bd88`. Dialogue availability must follow original quest, actor, and scheduler state rather than forcing NPC/UI visibility.

## Gameplay menu routing and inventory

Central open helper **`0x56460`** checks UI state `+0x112c > 1`, and refuses while dialogue actor/name at `+0x28/+0x30` is active. It selects the requested route through **`0x54af4` at `0x564f2`**, then activates the selected menu through vtable `+0x24` at `0x5651a` when its condition permits. Direct original callers include `0x57178`, `0x59848` (hit-test branch), and NPC/service wrappers `0x56570`, `0x565ae`, `0x56616`, `0x56654`, `0x56684`, `0x566b4`. This is a local UI/state gate, not evidence of a network requirement.

| Surface / original class | Route and original caller evidence | Retail assets / behavior / boundary |
|---|---|---|
| Character status `CMvStateMenu` | route 0, `0x54b2c`, object `+0x4c`; constructor `0x5c0e4`, close `0xa374c` | MainUI chrome and local stats; HELP names ATTACK, DEFENCE, STATE, PVP information. PvP history provenance is separate from drawing the panel. |
| Equipment `CMvEquipMenu` | route 1, `0x54b48`, object `+0x84`; constructor `0x5c030` | MainUI, item icons and equipped actor/costume data. Local equipment and comparison. |
| Inventory `CMvItemMenu` | route 2, `0x54b68`, object `+0x18c`; constructor `0x5bf7c`, reset `0x61f9c` | MainUI and `ItemIcon*` resources. Equipment/misc/material/quest categories, examine, counts, durability, use and quickslot assignment. Exact per-tab frame numbers unresolved. |
| Skills `CMvSkillMenu` | route 3, `0x54b84`, object `+0x240`, calls `0xa2010` and `0xa1610`; constructor `0x5bec8` | MainUI, SkillIcon0..3 resource family. Active/passive skills and skill points; local assignment to quick slots. |
| **Fairy `CMvFairyMenu`** | **route 4 `0x54bba`**, object **`+0x2ac`**; reset caller `0x5503a -> 0x4a2a0`; draw implementation **`0x4a8ec`**, vtable word **`0x1774b4 -> 0x4a8ed`**, RTTI `0x158668` | **MainUI record `+0x34`** loaded at `0x4a90c`. MainUI **PZF11** branch `0x4a952`, plus **PZF(64+fairy byte +0x6f9)** at `0x4a976`. Reads local fairy/player data; no service prerequisite established. |
| **Quest `CMvQuestMenu`** | **route 5 `0x54bd6`**, object **`+0x3ac`**; constructor `0x5bc18`; draw vtable **`0x179dd0 -> 0x9b2f1`**; close `0x9b728` | Draw **`0x9b2f0`** branches states 0/1 to list renderer **`0x9ae38`** at `0x9b314`; state 3 to detail renderer **`0x9a92c`** at `0x9b360`, requiring selected quest slot's ID nonzero. MainUI resource chain `0x9ae9e..0x9aeaa`. |
| System/options `CMvSystemMenu` | route 6 `0x54bf2` takes singleton; constructor `0x3b9c4` | Local options/help/save-related shell. Retail `ui_menu_options*.png`, `ui_menu_help*.png`, `ui_help_bg.png`, `help_eng.html`. Resolution, layout and gameplay menu identity must remain distinct from title shell. |
| Network/community `CMvNetworkMenu` | route 7 `0x54c12`, object `+0x584`; constructor `0x5c198`; `0x54c36 -> 0x7fde0` selects substate 6; routes 13..15 share object via `0x54d20` | Local MainUI shell, including resource index/range 149; remote ranking/mail/player exchange require services. Exact route labels and mapping of substate 6 to a visible tab remain unresolved. |
| NPC shop `CMvShopMenu` | route 8 `0x54c3c`, object `+0x3e8`; `0x54c56 -> 0x9d568`; constructor `0x5c80c` | Local shop lists/buy/sell, item descriptions and currency. Do not equate every ShopMenu with real-money Zen purchasing. |
| Mix `CMvMixMenu` | route 9 `0x54c70`, object `+0x4a8`; `0x54c8a -> 0x76e04`; constructor `0x5c698` | Local material/ingredient selection and resulting item. MainUI and item icon families; exact frames unresolved. |
| Refine `CMvRefineMenu` | route 10 `0x54ca4`, object `+0x67c`; `0x54cc0 -> 0x9bd4c`; constructor `0x5c524` | Local refine selection, cost, success/failure and durability-related presentation. |
| Upgrade/sheathe stone `CMvUpgradeStoneMenu` | route 11 `0x54cda`, object `+0x7f8`; `0x54cf4 -> 0xa90d4`; constructor `0x5c3b0` | Local item/stone selection and replacement/confirmation. HELP distinguishes this from refining and combining. |
| Spirit Manager / fairy stones `CMvFairyStoneMenu` | route 12 `0x54d0e`, object `+0x8b4`; `0x54d1a -> 0x4c818`; explicit wrapper `0x56570` opens route12 then `0x56584 -> 0x4c8e8`; constructor `0x5bdf0` | `FairyStone` resource family, MainUI, rune/skill stones. Local NPC mechanic, separate from the Fairy status/equip screen. |
| Confirmation / error / reward popups | common creator **`0xab544`**; quest callers `0x9b39c`, `0x9b3c2`; other examples `0x548a8`, `0x54992` | **`com/Popup.pzx` (15 PZF frames)**, localized `StrPopup.zt1` and game text; callback selection and dismissal. Exact popup enum-to-frame mapping unresolved. |
| Transient field text / notifications | UI text helper `0x545ac` called `0x548c8` / `0x54a12`; world text op76 above | `com/Number.pzx`, `Emoticon.pzx`, `UITime.pzx`, `StatusEffect.*`, GameUI, text resources. Damage/status/target/toast roles must be tied to each caller; assets alone do not prove a trigger. |
| Map, training/execution-room, PvP and death/revival surfaces | HELP proves map-based activities, Arena and Execution Room; resource strings `TrainingUI` `0x159408`, `PvpUI` `0x159414`, `TimeAttackNumber` `0x1594d4`, `MapTheme` `0x1594e8` | Included as required gameplay surfaces; exact render classes, map-window caller, death/revive route and resource/frame assignments remain unclosed. Service-backed arena/party records must not suppress local training or field UI categorically. |

The numeric ranges passed to **`0x53aa0`** in the route selector (e.g. Fairy 49..52 and Quest 53..56) initialize a range/step structure. **They are not verified PZF indices.** Only explicit frame-array reads/draw calls above establish frame IDs.

### Fairy details

Activation function **`0x4a524`** checks requested-active low byte, then the object-manager `+0x10` object's virtual `+0x28` at `0x4a53e`. False makes menu state `+8 = -1`; true changes it to 0, calls `0x4a2f4`, sets `+0xfc = 4`, and stores active byte at `+0xc`. This is direct evidence of a local actor-availability/alive-style gate; exact virtual method naming should be resolved before calling it a story-unlock flag.

PZF11 contains raw images 217..228, 262..264, 98 and 156, among others; PZF64 uses raw231. PZF65..67 build one/two/three socket-style compositions from raw182/183, with effect106 on raw182. These frames were parsed directly; their visual labels were not newly rendered here. Caller adds local fairy byte `+0x6f9` to64, so do not hardcode a socket count without recovering that field's range. HELP explicitly describes Runa, fairy level, Rune/Skill Stone equipment, and replacement nullifying the old stone's effects. `com/Fairy.pzx` (3 composite frames) and `Fairy.mpl` are a separate world-fairy resource from the MainUI menu.

### Quest details

Keep summary list, selected quest detail, objectives/progress, rewards/completion, and quit confirmation separate. Required local data: `data/XlsQUEST.zt1`, `StrQuestSum.zt1`, `StrQuestDetail.zt1`, `StrQuestComplete.zt1`, `StrQuestItemExplain.zt1`; localized `korean/data/` counterparts exist. QUEST evidence proves name lookup `0x9a668`, type lookup `0x9a5e4`, nine active slot records, independent quest state bytes (active1, ready2, completed3), start/end script pairs, and prerequisite checks. Do not derive list completeness solely from nine visible slots or keep completed quests occupying them forever; see `quest-slot-release-20260907.asm`.

HELP says main quests cannot be quit and sub quests may be quit. The quit/error path calls common popups at `0x9b39c` and `0x9b3c2`; exact text enum meanings were not decoded here. Recovery of list selection and detail rendering is stronger than displaying a generic quest string in a placeholder panel. All of this state and text is local; no online quest dependency is established.

## Zen Store: local presentation versus online fulfillment

**There is a locally shipped purchase controller and artwork. Online fulfillment must be separated from rendering these screens.** The precise on-screen distinction between “Zen Store”, a Z SHOP item catalog and “get more” currency purchase is not fully recovered; do not collapse them into one generic network-unavailable dialog.

| Layer | Original evidence | Dependency |
|---|---|---|
| Store launcher | `loadGShopController` ObjC method record `0x183094 -> 0x6445`; inspect body at **`0x6444`**. `_gshopController` property is retained. `ui_btn_gshop.png` ships locally. | Controller construction/presentation is local. Exact C++ gameplay menu button -> ObjC launcher selector xref remains unresolved. |
| Purchase UI | **GShopController** ObjC method list: `loadAll` **`0x11104`**, `insertView:` **`0x10e34`**, `removeView` **`0x10e10`**, `updateGpoint` **`0x10ee8`**, close **`0x10f64`**. Method metadata `0x184998..0x184a64`; class name `0x184a88`. | Local screen, balance label and six offer buttons exist independently of transaction success. Currency provenance is separate. |
| Offer actions | Button5..0 implementations **`0x10fb8`, `0x10ff0`, `0x11028`, `0x11060`, `0x11098`, `0x110d0`**. Direct calls **`0x10fe2`, `0x1101a`, `0x11052`, `0x1108a`, `0x110c2`, `0x110f6` -> `0xfce0`**, carrying offer index5..0 after ObjC gates. | Transaction initiation; not evidence of successful purchases or live products. Gate-selector names unresolved. |
| Product / payment responses | `productsRequest:didReceiveResponse:` **`0xfe38`**; `paymentQueue:updatedTransactions:` **`0xfd34`**; restore completion **`0xfa30`**, restore failure **`0xf7f8`**; metadata `0x184550..0x1845c8`. | StoreKit/external transaction services. No current availability or server behavior tested. |
| Local artwork | **`gshop_bg.png`, `gshop_btn0.png`..`gshop_btn5.png`, `gshop_freeoffer.png`, `gshop_watchvideo.png`, `ui_get_more_gpoints.png`, `ui_btn_gshop.png`**. String refs: `gshop_bg` `0x1534a0`, button format `0x1534ac`, watch-video `0x1534b8`. | Renderable local assets; legacy CgBI optimization applies to some root PNGs per HUD evidence. |
| Z SHOP game-item catalog | HELP explicitly says Examine Scroll can be bought from Z SHOP or found during play; `data/XlsChargeItem.zt1` exists. | Local item definitions exist. Catalog caller, debit/ownership rules, receipt validation and cache behavior require further tracing; neither “entirely offline” nor “entirely server-hosted” is proven. |
| Free offers / video / community | Shipped offer/video assets, Tapjoy and ad-related binary strings; ranking/mail and friend-character play described in HELP. | Remote offers, reward fulfillment, mail and rankings are separate dependencies. Their presence is not a dependency of Fairy, quest lists, dialogue, controls or inventory. |

## Field HUD, controls and other local UI

| Surface | Original references | Recovery obligation |
|---|---|---|
| Player portrait/status/level | **`0x5b5d6 -> 0x5b038`**; GameUI PZF56/57 or59/60, selected by resolution option; base draw `0x5b0a8`, overlay `0x5b0ea`; fills `0x5841c` | Preserve original portrait chrome, live values, digits, indexed effect pieces and overlay order. At480×320 base origin `(140,0)`, raw48 offset `(−140,−1)` gives `(0,−1)`. |
| Status bar geometry | GameUI56 rectangles13 `(−46,2,105,6)` and14 `(−51,10,102,4)`; accessor calls `0x58486` / `0x585f4` | Original red/gold colors, not assumed red/blue. HELP calls the skill resource SP; field meanings/fractions follow binary stats rather than palette guesses. |
| Target actor strip | **`0x91bf0`, `0x91c50 -> 0x5a864`**, GameUI58 selective piece0/1/2 | This is separate from player HUD. Second caller uses player/object `+0xda8` target and alive test. |
| Six quickslot controls, two banks | Gameplay **`0x4670`**, construction loop `0x4e40..0x4efa`; custom layout **`0x412c`**, six centers applied `0x45ca..0x45fa` | Logical default centers `(180+40*i,300)`, i0..5. Initial44×44 creation rectangles differ from subsequent custom positions. HELP confirms bank-change button and item/skill registration. |
| Quickslot visuals/data | Position bridge **`0x5453c`**; draw **`0x5ac94`**, virtual draw `0x5ae2c`; frame selector **`0x53c4c`** | GameUI PZF6/11 at rest, raw59 30×30 ring; twelve records share six centers modulo6. Player slots at `+0xc9c`, type0 empty, type2 skill, other nonzero item. Preserve counts, cooldown and transitions. |
| Assignment controller | QuickSlotController **`0x1077c`** load, **`0x10660`** custom layout, handlers **`0x10518..0x10590`**, assignment `0x10cb8` | Separate from ordinary gameplay. `ui_quickslot_bg.png` is the assignment banner; do not draw it as permanent HUD. |
| Direction / attack / bank / menu | Gameplay input `touchesBegan` **`0x4070`**, moved **`0x3fb4`**, ended **`0x3ef8`**, restore **`0x3be8`**; menu **`0x3e38`**, bank **`0x3e58`**, attack **`0x3eac`** | `com/Keypad.pzx`, root `ui_dpad_*.png`, custom control assets. Preserve held input and touch routing. Gameplay skill5..0 handlers `0x3d38..0x3dec`; slot0 emits `(3,49,0),(2,49,0),(3,49,0)` via `0xba704`, whose event type labels remain unresolved. |
| Control customization | defaults **`0xb310`**, coordinate table **`0x19b600`**; settings positions `+0x2c+8*i`, quickslot `+0x4c+8*i` | `ui_custom_bg.png`, `ui_custom_skill.png`, `ui_custom_skill_bg.png`, `ui_custom_skill_quickon.png`; local position/size/opacity and reset/save controls. |
| Title/save shell and overlays accessible around gameplay | MainUI; retail `ui_menu*.png`, `ui_save_click.png`, `ui_back*.png`, Game Center/achievement/social assets | Inventory includes these boundary surfaces, but they do not replace the in-game C++ menus. Game Center/social posting services are separate from local help/options/save rendering. |

## Asset manifest and reproducibility

| Resource | PZF section file offset | Composite count | SHA-256 |
|---|---:|---:|---|
| `com/GameUI.pzx` | `0xae` | 69 | `b65171ca30bb6caf49854971e2d9954af8f90be9386982923ee5261658e71fec` |
| `com/MainUI.pzx` | `0x3f` | 151 | `32fed7ed8e0a4bad9885e56894ba546ce4871b09ef55ef7d3186c69487fa8cc6` |
| `com/Fairy.pzx` | `0x2a9` | 3 | `fc2bfdde00ed0e01170e407b3ef3b99b2bd80e8049de08e8950819fa7ba8320f` |
| `com/Popup.pzx` | `0x35` | 15 | `4d5d127152c01d1b25d3763ec94d110143ba4a81eb88eeccb7291235cef9b57c` |
| `com/ComUI.pzx` | `0x5e7` | 6 | `de797f44d5c0cf840f62756449b226dc8720cfabd002638864c7dfb73548e95e` |
| `com/Keypad.pzx` | `0x22fb` | 35 | `16e162c4c66fed6897dc93a7812742c017515cb72a0dd731cea424f0d7018b4a` |

PZX header u32 fields4/8/12 are embedded-section offsets; field8 selects PZF. Bound by the next greater section offset or EOF, prepend `PZF\x01`, then read class byte4, u16 frame count5, `(count+1)` u32 offsets7, compressed length after offset table, and zlib stream. Validate final expanded length and piece consumption. The older `pzf-corpus-dump.py` uses a different guessed header layout; this pass followed current `animation_player.rs::decode_indexed_container` and independently checked the relevant bytes, rather than using that stale helper.

Dialogue frame pieces and rectangles also match `gameui-layout-20260907.txt` PZF29..31. No newly generated images or screenshots are claimed. Historical HUD previews prove only what their note explicitly describes; they do not prove full dialogue/menu functionality. No test suite was needed for this documentation-only write; validation was binary disassembly, retained metadata/relocations, asset checksums, full script parsing and selected PZF parsing.

## Remaining gaps, ordered by impact

1. Resolve exact gameplay touch rectangles/key translations for page advance and choices. Verify op29 null-actor behavior against runtime before reproducing a potentially malformed script context.
2. Close face table9 field0 -> `face/%03d.pzx` loader mapping and all expression IDs. Render effect102 strips plus primitive backing to validate final pixels; frame29/30 metadata alone does not define text layout.
3. Map every quest substate/tab and navigation range to concrete MainUI composites; recover exact quit-confirmation text IDs. Fairy PZF11 and64+field are proven, but field bounds and all branch frames remain open.
4. Trace gameplay Zen Store launcher to GShopController versus local charge-item catalog, then separate local currency/item mutations from remote receipt/reward fulfillment. Do not fabricate success or suppress local artwork on service failure.
5. Recover map-window, death/revival, training/execution-room and PvP render callers, complete all service-menu frame IDs and popup enum mappings. These surfaces are inventoried but not fully reverse engineered in this pass.

The strongest newly closed gap is the full dialogue chain, including its owning class, exact original draw caller, active-state/actor requirements, input-driven pause contract and PZF29/30/31 references. Completeness of every original gameplay screen and transition remains unproven; the gaps above are deliberately not filled with generic UI assumptions.
