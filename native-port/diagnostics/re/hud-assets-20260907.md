# HUD asset verification

Decoded the actual com/GameUI.pzx through the native PZX decoder using ui_dump. Contact sheet: /tmp/z3-gameui-contact.png; raw frames in diagnostics/ui_frames/GameUI_*.png. Visual inspection identifies frame5 as a bordered LV. label, frames48/49 as long portrait/bar artwork, and frames59..61 as circular components. These are asset identifications only: original draw call positions, PZF assembly and which circles serve gameplay hotkeys remain unverified. MainUI contact sheet /tmp/z3-mainui-contact.png contains menu controls and must not be substituted wholesale for the gameplay HUD.

User acceptance requires portrait frame, HP/MP frames, level frame and bottom skill/hotkey bar, plus original interactions. Native UIKit still uses placeholder UIView bars. The selection instruction ui_quickslot_bg.png is not the gameplay hotkey bar.


## Original implementation locator

GameUI resource string is at1592ec, referenced by absolute resource table entry21c278. Class RTTI string9CMvGameUI at158898 is referenced by1779cc; typeinfo1779c8 belongs to vtable header1779b8/1779bc, addresspoint1779c0. Slots0/4 are578b1 and57e41 (destruction paths), so this table alone is not a HUD draw dispatch. The singleton constructor5b87c is not the actual class renderer.

Immediate frame-number searches produce false positives:7c8a4 and770e0 load49 as a color component before d66e0, not a sprite index.54bc2 passes49/52 to53aa0, which initializes a numeric range/step structure. Do not infer sprite selection from those constants.

Verified decoded image dimensions: GameUI5=28x13,48=480x38,49=360x37,58/62/63=229x17,59=30x30,60=32x32,61=14x14. Native bundle already includes com_GameUI.pzx. Actual PZF frame selection and draw positions remain required before integration.


## Composite frame audit

Extended existing sheet_probe to report PZF frames, signed piece offsets and effects in addition to raw image dimensions. Successfully ran against retail com/GameUI; complete report gameui-layout-20260907.txt. There are68 raw images and69 PZF frames. Raw image index is not a composite frame index.

PZF0 assembles image3 at74/42/10,305; left cap2 at4,305; image4 at134/166/198,305; LV frame5 at106,302; right cap6 at230,305. PZF56 references long image48 at-140,-1 plus image50 at67,0 with effect102 payload11. PZF59 references image49 at-80,40 plus image50 at8,40 effect102 payload12. The identity of these long bars as player rather than another HUD role remains unproven. PZF58 overlays images58/62/63 all at120,11 with effect102 payload14. Calling these independent static rectangles would lose the effect semantics and original placement. Parent must resolve caller origin and frame selection before normal gameplay integration.


## Caller search correction

Whole-text immediate56/59 search found6181e,75180,a9592 reachingba678. Direct ba678 disassembly proves a u16-offset table accessor: signed negative/range guard; base=[r0]; u16 offset=[base+index*2+6]; returnsbase+offset. These calls are not proof of PZF draw selection. Also inspected raw GameUI48 at native resolution: portrait is already embedded in the long image; it must not be combined blindly with the separate face_000 portrait. Current asset-to-player-HUD identification remains tentative. Next search should follow actual PZF manager pointers/draw dispatch, rather than numeric immediate matches.


## Verified common-frame accessor

Retained Mach-O symbol GetCommonPzxFramePtr(EnumCommonPZXType,int) resolves78a14. Direct instructions in common-pzf-accessor-20260907.asm: singleton chain dereferences+4 then+10; type index selects12-byte records; record+4 -> resource+8 -> manager+c. Null manager returnsnull; otherwise manager+8 is the frame pointer array indexed by argument1*4. This is a PZF frame accessor, unlike ba678. Common name table21c26c..21c2a4 lists BattleEffect,StatusEffect,BezierEffect,GameUI,MainUI,Number,Emoticon,Shadow,Fairy,UITime,MetaEffect,WaveEffect,ComUI,Popup,Keypad. Table base and enum origin must be confirmed by loader before assuming GameUI enum3. No direct BL78a14 was found in the broad disassembly; callers may inline the pointer chain. Follow record offsets and resource-chain loads in the HUD region next.


## Actual composite draw path recovered

HUD function5a864 loads common record+28 at5a8f4, following resource+8/manager+c/framearray+8, and selects pointer+e8 (composite58). It repeats at5a968..5a972. SystemMenu selected record index+30c uses stride140 and byte+68; values0,1,>1 choose piece0,1,2 respectively (negative not possible for unsignedbyte). b90dc indexes24-byte piece records from frame+8. At5a982/5a98c it reads signed16 dx/dy, adds caller x/y, then draws the selected underlying piece through virtual14 at5a99e. This establishes selective composition, not rendering every frame58 piece together. Resource identity still needs loader enum confirmation, though common-record+28 matches type3 in78a14.

Caller base x at5a8d4..5a8de is width-230-((width-240) arithmeticshift1); y=stackarg-1 at5a8e6. Conditional corrections include x+3 and x-36/y+4. Thus merely placing the raw229px images at a guessed screen origin would not match this path. Subsequent5a9dc selects another composite using returnedvalue+39, after objectkind4/5 check; for other kinds value=-1, giving38. Do not call this definitively player portrait rendering until those callers are resolved.


## Target caller boundary

Direct BL5a864 callers91bf0 and91c50 are captured in hud-target-callers-20260907.asm.91bc8 accepts an actor inr1, rejectsnull and invalidkind unless flag20 is set, passesr3=0 andstackarg0.91c00 receives player/object inr0, storesr6, loads separate actor fromr6+da8 and checks actor virtual28 (IsAlive by the recovered object vtable). It passes that separate actor tor1 of5a864. This establishes a targeted actor display path; it is not proof of the player portrait HUD. Both callers pass0 for the stack y argument, yielding local y=-1 before conditional adjustments. Therefore keep frame58 restoration separate from missing player portrait/HP/MP frames until its full role is recovered.


## Remaining sheet inventory

Decoded dum01..dum05: each has344 images, all344 exported PNGs byte-identical to corresponding MainUI images. They are not additional HUD artwork. dum06 has ZIP signature504b0304 and one archive member065.wav (1155130 bytes); it is not PZX and was not played. ComUI decodes10 images: small icons and a square border, no complete portrait/HP frame visible. Keypad decodes19 control images including legacy directional/button shapes. Contacts /tmp/z3-comui-contact.png and /tmp/z3-keypad-contact.png.

ui_dump now parses each PZX once and directly exports each decoded PzdFrame, rather than repeating whole-sheet parsing through every FFI dimension/length/pixel call. cargo build passed; GameUI68-frame export completed0.07s. Repeat export produced identical68 PNGs (repeatability check, not independent comparison against old implementation). Root-PNG contact generation encountered an unsupported/broken PNG stream and produced no contact sheet; do not treat that inventory as visually inspected.


## Root PNG branch resolved

The48 root PNGs outside ui_,game-center,achivement,facebook,adcolony prefixes are Apple CgBI optimized, not corrupt PNGs. Xcode-beta pngcrush -revert-iphone-optimizations decoded all48 into /tmp/z3-root-pngs; original files untouched. Inspected contact /tmp/z3-root-assets.png: store/social controls, icons, launch graphic and character samples; no additional complete gameplay HUD frame identified. This supersedes the unsupported/broken-stream characterization above. No audio played and no phone operations.


## iOS QuickSlotController method evidence

Decoded and visually inspected74 ui_ PNGs using Xcode pngcrush; contact /tmp/z3-ui-assets.png. Circular ui_custom_skill, ui_custom_skill_bg and glowing ui_custom_skill_quickon are available, but selection/gameplay role must follow code. Objective-C method records1847a4..184864 map QuickSlotController: touchedBtnSkill5..0 ->10519,10531,10549,10561,10579,10591; registQuickSlot: ->10cb9; setQuickSlotType:param: ->104d1; loadCustomData ->10661; touchedBtnChange ->10645; loadAll ->1077d; insertView: ->105cd; viewDidLoad ->10609. Direct disassembly quickslot-buttons-20260907.asm confirms button handlers pass indices5..0 inr2 to one selector. setQuickSlotType:param stores arguments into two ivars. This proves six selectable indices in this controller, not yet six visible normal-gameplay slots. Next inspect loadAll1077c, layout loadCustomData10660 and parent loader6540 to establish exact frames and presentation context.


## Quick-slot layout settings contract

Original loadCustomData10660 calls getStructCustomDpad selector147345 through196d80 at10680, stores pointer in self ivar84. Selector196a30 resolves setCenter:,196aa4 resolves setFrame:. Six button pointers begin self ivar94; loop1071e..1074c selects pointer by index*4. Coordinate pair loads come from settings+(index+4)*8+2c and+30, therefore x/y byte offsets4c/50 + index*8, forindices0..5. They are passed as float bit patterns inr2/r3 to setCenter:. Another control uses settings44/48. Dimensions additionally scale by a table indexed settings+10 earlier in the method. Getter Objective-C method metadata1835c0 maps getStructCustomDpad to9d71. Default structure initialization and gameplay use remain to verify before adding buttons.


## Default bottom-row coordinates recovered

ObjC initCustom metadata1835e4 pointsb311. Direct b310 code initializes opacity float1.0 and each of10 integer size fields to3, then converts signedinteger coordinate pairs from literal table19b600 to float. Table pointer is PCb330+literal[b39c]=19b600. Ten pairs: (0,0),(72,247),(440,280),(450,200),(180,300),(220,300),(260,300),(300,300),(340,300),(380,300). Loop stores positioni atsettings+2c+i*8. Combined with QuickSlotController settings+4c+slot*8, the six default slot centers are x180,220,260,300,340,380 and y300. This is direct initialization and consumer evidence for original480x320 coordinates, not a guessed layout. Selection controller shares this structure; gameplay button creation and icon/cooldown/action behavior still require integration. Assembly custom-controls-defaults-20260907.asm retained.


## Gameplay controller separated from assignment controller

ObjC metadata1827e4..182820 has a second set of touchedBtnSkill5..0 methods:3d39,3d5d,3d81,3da5,3dc9,3ded. These are distinct from QuickSlotController105xx. Gameplay loadAll4671, touchesBegan4071, touchesMoved3fb5, touchesEnded3ef9, restoreDpadKey3be9; menu3e39, change3e59, attack3ead. Direct slot0 handler3dec sends (r0,r1,r2)=(3,49,0),(2,49,0),(3,49,0) throughba704. Preserve this event ordering until ba704 event-type semantics are resolved; do not infer type names. Full six handlers saved gameplay-skill-buttons-20260907.asm. Next inspect gameplay loadAll4670 and its custom-coordinate reads to connect exact ring size/asset and bottom-row defaults to normal gameplay.


## Gameplay slot construction dimensions

Gameplay loadAll4670 contains six-iteration loop4e40..4efa. sl initialized164 at4dc0, converted tofloat4e56..4e5a and advanced40 at4e62. Literal4fe8 is float275 (initial y);4fec is float44 (width andheight). Thus initial button rectangles are(164+40*i,275,44,44), with centers(186+40*i,297), not the later custom default centers(180+40*i,300). Keep creation and custom-layout stages distinct. Pointer stored indexedr8*4 at4e86. Callback list4e00..4e3a selects the six skill selectors;4eb0 registers eventbit1 and4ec6/4ed8/4eea add40/80/100 callbacks from a shared selector. Exact selector meanings and later custom layout must be resolved before matching gameplay touch behavior. No artwork is assigned within this particular six-button creation loop; this is not sufficient to infer visible ring artwork. Assembly gameplay-slot-construction-20260907.asm retained.


## Gameplay layout independently confirmed

Gameplay customLoad412c initializes defaults via GOT175024->19b600 (literal4628+PC41b2). All10 positions match initCustom, including six bottom-row centers180..380,300. Then45ca..45fa iterates six controls and passes settings+4c/+50+8*i to the selector retained atsp14. That selector is loaded42f0..42fa and shared with the other control-center assignments. Thus the assignment-controller defaults are also used by gameplay. This closes the prior uncertainty about whether normal gameplay uses those coordinates. Initial44px rectangles are subsequently centered using settings. Preserved full disassembly gameplay-custom-layout-20260907.asm. Visible artwork and actual ability dispatch still unintegrated.


## Long HUD frame draw confirmed

Function5b038 is called5b5d6 in the HUD update/draw region. It computes x=((display+48-240)>>1)+20 and y=((display+4c+display+3c-320)>>1). UI signedbyte209 nonzero chooses56,zero59. Common resource record28 resolves composite via framearray[choice], drawn virtual10 at5b0a8. Then5ac94 and5829c execute,5841c receives resource/choice/origin and flag1; compositechoice+1 draws over that at5b0ea. This confirms56/57 and59/60 base-overlay pairing. At480x320 withdisplay+3c=0,origin=(140,0); composite56 image48 offset(-140,-1) then appears at(0,-1). The flag209 initializer and meaning remain unresolved; do not hardcode branch56 as the original default yet. Full origin code hud-frame-origin-20260907.asm.

## Gameplay quick-slot drawing and restored frame preview

The getSkillBtnPos: selector at14738c has selector reference197b78. Original function5453c calls it for indices0..5 and writes integer positions to self+197c/+1980 with stride8, subtracting143 from x and3 from y (literal545a4 is float143). Function5ac94 consumes those positions modulo6, adds its incoming HUD origin plus3, and draws the selected GameUI PZF frame via virtual+10 at5ae2c. On the480x320 long-HUD path the net draw origin is exactly the custom button center. The short-HUD branch at5ad62 additionally transforms the positions and remains unresolved.

Function53c4c selects PZF (bank?1:6)+5-transitionCounter. At rest transitionCounter0 chooses6 or11; both contain the foreground rawimage59 at(-15,-15), dimensions30x30. Other pieces have effects106/111. The loop in5ac94 draws12 entries with shared modulo6 positions, mapping banks through self+11a2. Player slot records start at+c9c with four-byte stride; zero type skips icon drawing after the ring has been drawn. Type2 resolves skill records, other nonzero types resolve items. Cooldown, counts, bank transitions and effect semantics are not yet ported.

NativeViewController now uses rawGameUI59 to draw six empty foreground rings centered(180+40*i,300), cached into the existing quickslotBar image. It no longer loads the assignment-prompt banner. This is a bounded visible-frame restoration, not functional equipped slots or complete effect parity. Saved assembly: gameplay-quickslot-origin-20260907.asm, gameplay-quickslot-render-20260907.asm, gameplay-quickslot-frame-20260907.asm.

Validation: Release Simulator build passed (/tmp/z3-slot-frames-build.log), installed on43F5CCB5-8DC3-46C1-8CCF-EE8CEC9274F5, launched existing Continue save (PID5549). Screenshot /tmp/z3-six-slot-preview.png visually confirms all six empty rings along bottom without the assignment prompt. No phone used; native source has no audio playback implementation. No core behavior changed or new core tests run for this rendering-only change. Upper HUD remains placeholder; player/scenery overlap remains visible.

## Resolution flag and status rectangle metadata recovered

Objective-C method metadata183280 maps getResolutionOption to5e21. Its body reads the same signedbyte+209 used by5b038. The latter GOT175110 points to global19b5c0. Thus this is a resolution option, not a fairy/player selector. Nearby calc360X:/calc360Y: methods5c79/5c99 perform the alternate-coordinate conversions; the short-frame branch is the360-mode path.

Extended sheet_probe to dump the frame metadata prefix already retained by PzfFrame::bytes(), excluding parsed sprite/effect records. GameUI report regenerated successfully. Frame56 mode3 metadata header is[2,17,7], followed by24 eight-byte rectangles. Rect13=(-46,2,105,6), rect14=(-51,10,102,4), rect15=(-98,13,11,7), rect16=(-56,16,102,2). At HUD origin140,0 these map to(94,2),(89,10),(42,13),(84,16). Frame59 corresponding rect13=(-7,42,88,6),14=(-12,50,85,3),15=(-71,53,11,7),16=(-17,55,85,3).

Original ccc64 dispatches to cd348; category0 reads the indexed eight-byte rectangle directly fromframe+18. Original5841c explicitly requests rectangle13 at58486 and14 at585f4, then adds the incoming HUD origin. The first fill uses character+4f8 and3f78c; the second uses+500 and stat21, with gold foregroundff/d1/08. Do not recolor the second fill blue from assumption. Actual native integration must preserve the game's data meanings, fill geometry and overlay order. Saved hud-status-fill-20260907.asm. This closes the rectangle-placement gap, but does not itself replace the UIKit HUD.

## Upper frame preview integrated

NativeViewController now displays original rawGameUI48 at(0,-1),480x38 logical pixels, including its embedded portrait and LV chrome. Replaced the46x46 face placeholder and removed rounded/bordered UIKit styling. The two fill rectangles follow5841c geometry: first foreground(95,2,104,5), background(94,3,105,4); second foreground(89,10,102,3), background(89,11,102,2). Normal colors follow original red and gold instructions. Diagnostic HUD text is hidden to stop overlapping the artwork.

Release Simulator build passed /tmp/z3-original-hud-build.log. Installed and launched existing Continue save on43F5CCB5-8DC3-46C1-8CCF-EE8CEC9274F5, PID31975. Inspected /tmp/z3-original-hud-preview.png: original chrome and six bottom frames visible. No phone/audio operations. Remaining: live fill fractions, level digits, frame57 overlay polygons, dynamic piece50 effects, bank/skill functionality and gameplay issues. Bars remain fixed full as before; this is geometry/art restoration, not live-stat parity. Core tests not rerun for UIKit-only edits.

## Overlay assembly and remaining UI integration

Added hudOverlayView above the fills. It reads GameUI PZF57 pieces at runtime, draws raw images at(140+dx,dy), caches the transparent image, and follows gameplay visibility. All10 original pieces have no effects; no unsupported effect semantics are discarded in this frame. Release Simulator build passed /tmp/z3-hud-overlay-build.log.

User explicitly requires complete original UI inventory, level progression, quests, dialogue triggers and UI, Fairy and Zen Store. Current NativeEngine has no CharacterCombatState/playerHP/SP fields despite a separate combat module; do not claim live HUD values. UIKit startScriptDialogue is gated by --demo-dialogue; normal quest-aware script progression remains unintegrated. Spawned Fermat01a07ef5-f77a-7592-b8ea-09e0081bf195 for original starting stats and Ohm01a07ef6-dfcd-7a73-8821-033c185f5d6c for original UI inventory, each owning only its named RE markdown output. Last bounded wait timed out without terminal results; do not restart them on that basis.

## User reference: save button and control positions (2026-09-08)

User image1-Pasted-Image-1.jpg shows the blue save control next to the player HUD, pause at the upper right, change control above attack, minimap at the upper left, target name/level bar and populated bottom slots. Original ui_save/ui_save_click were absent from the asset embed list. Added both and UIButton using normal/highlight images, connected to existing persistNativeGame only during gameplay outside dialogue/wait. Save geometry(207,-3,32,32), pause(448,-3,32,31), change y181 are scaled from the user's reference, not newly disassembled original coordinates. Removed the extra placeholder upper-right empty skill circle. Minimap, live target bar, populated quickslots and full menu actions remain outstanding.

Generic Release Simulator build passed /tmp/z3-save-button-build.log. Installed and launched existing Continue on exact Preservation Simulator43F5CCB5-8DC3-46C1-8CCF-EE8CEC9274F5, process45691. No phone/audio operations. Existing save encoding unchanged; save-button touch has not been automated end to end. This button saves only the currently implemented native save state, not yet complete original inventory/quest progression.

## Minimap connection (2026-09-08)

Reused existing minimapView and z3_native_minimap_rgba, connected map loading and current engine player coordinates. Original6e890 GetMiniMap requires XlsMap column7 exactly1; UIKit reads corresponding record offset36. Native minimap renders first-layer occupancy/static walls, caches per map and overlays the player marker. Fixed old helper ignoring static blocked bit1 and removed its dummy player variable. Geometry(2,29,44,44), grayscale and border are reference-derived approximations, not complete original minimap renderer recovery. Portals/NPC markers and original minimap zoom/centering remain missing.

Initial build caught duplicate existing minimap property/initialization; consolidated to one existing property/view. Final Release Simulator build passed /tmp/z3-minimap-build.log.12 map-navigation tests pass /tmp/z3-minimap-tests.log, including static-wall distinction and buffer-length safety. Installed/Continue-launched exact Preservation Simulator process50431; parent inspected /tmp/z3-minimap-preview.png and confirmed visible geometry/player marker. No phone/audio operations. User additionally requires fairy companion, room exit arrows, quest NPC in current room and NPCs in next room; all remain open, tied to correct quests and room transitions rather than forced NPC visibility.
