# Original scenery construction

ARMv7 evidence in adjacent .asm. Current native placement math is not recovered original math.

- 6eca0 copies each 19-byte record and calls 8cc50 with section/layer and record.
- 8cc50 reads record bytes4/5, shifts each left4, packs u16 world coordinates, and creates object kind6 via8bcec. No universal +8 cell center.
- Kind6 case8bfb8 reads u32 record+8 as object subtype. Subtypes13/21 request arranged coordinates and skip record offsets. Other subtypes add unsigned record+6/+7 to x/y, truncating to u16, then call8b9f0 to construct the subtype.
- Common8c31c passes coordinates and arrangement flag to87ab8. 87994/87a00 add signed object offsets+34/+36. With arrangement set they first clear low4 coordinate bits then add virtual CalcArrangeOffsetPosX/Y. Base CMvMapObject716b8/716bc return0; ride716c8/716cc return8.
- UIKit currently starts at cell*16+8, ignores record+6, subtracts half image width/full height, and adds record+7 once. Do not retain these as proven anchors.

Remaining before a renderer patch: trace constructor70174 and subtype loading for object offsets and PZX image draw anchor/frame selection. Record bytes2/3 are currently called variant but their consumer needs confirmation. Preserve layer sorting semantics separately; all current placement views are sorted solely by y, discarding section order.

Constructor follow-up: default8bc32 allocates0x64 and calls70174->6fe38->88038. 6fe80 sets map-object vtable addresspoint178484. Slots20=708c1,70=7058d,80=703f1; slots14/18 are external relocations (not null methods). These are next precise consumers for record loading/draw. 87994/87a00 establish that coordinates also include object signed offsets34/36, so updating only tile math without those consumers would be incomplete.

## PZX assembly correction

PZX header contains image section offset+4, PZF layout offset+8 and PZA action offset+12. Existing PzxResource decoded only the image section, so UIKit drew action numbers as raw image indices. Added embedded PZF and initial action-entry accessors using existing parsers with their four-byte magic prepended to embedded sections. All119 object PZX files parse and reference valid raw images. Of those,74 have no action stream and directly select PZF frames;45 have action streams and must resolve action->entry->PZF first.

UIKit now assembles all PZF pieces with original offsets and image mirrors, retaining the resulting bounding-box origin plus PZA translation. Common map-object coordinates use cell*16 + record6/7, with the original y-1 initialization. This fixes the previously guessed centered/bottom anchor in first-map ordinary scenery. Scenery action byte now masks to record+2, matching705b6; record+3 is not part of the action.

Screenshot /tmp/z3-map-layout-corrected.png now shows a complete house, trees, fences and training dummies in the first map instead of disconnected image fragments. This is visible improvement, not full parity proof. Remaining: special subtypes13/21 arranged coordinates, record16 height, background parallax, section sorting, animated scenery beyond initial action entry, and non-mirror color effects. NPC character placements are still skipped by UIKit and need their own resource/script integration.


## Parent verification: height is not the first-map overlap cause

Direct draw disassembly is in scenery-draw-height-20260907.asm. The common map-object vtable178484 slot10 resolves6fa61. Both animated draw6fb0c..6fb22 and static PZF draw6fb3e..6fb5a subtract unsigned object+3a from object+32 and truncate to signed16 before rendering. Common loader705ee..705f0 initializes+3a from record16. This confirms a visual height offset independent of world placement; it does not establish sorting by the shifted y.

Decoded the actual map/001.zt1 with the six-word header, metadata count*10, and per-section counts/cells/19-byte and20-byte record walk. Section0 has no scenery; section1 has47 records (44 subtype0, one subtype6, two subtype4); section2 has8 subtype0 records. All55 record16 values are0. Thus omitting common scenery height cannot explain the current first-map player/training-dummy overlap. Do not patch this symptom by subtracting a guessed height.

Constructor dispatch8b9f0 indexes subtype-13 over0..21; default8bc32 constructs70174. First-map scenery subtypes0,4,6 all take that default. Other subtype loaders can interpret record16 differently, as recorded above. Section ordering and player spawn/collision remain the next leads.
