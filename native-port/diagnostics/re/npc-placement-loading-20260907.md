# NPC record initialization

Map20-byte records are passed from6ece4 to8d038. They are not scenery records with the same offsets.

- bytes0..1: graphic resource identifier, later copied into object1c by8c270.
- byte2 low2 bits: direction, loaded86fe6..87004. Not an image index.
- bytes4/5: tile coordinates, scaled16 by8d042..8d054, then arranged by character setters879d8/87a44.
- bytes6..9: character category. Category1 branches8d280 to object kind3 (NPC).
- bytes14..15: character table row, passed as resource/definition argument to8bcec.
- byte18: vertical height, copied to object3a by86fae.
- byte19: initially hidden flag;86f84 computes visible=flag==0, then87030 calls virtual6c with that boolean. Virtual6c setter87b70 writes active/visible state20/21.

NPC constructor86be4 sets vtable178b30; slot70 is loader86f74. For map001, all four NPCs are category1, south direction2, hidden initially:

| graphic | table row | tile | height |
| --- | --- | --- | --- |
|101|3|38,17|0|
|141|2|34,17|20|
|140|4|36,19|0|
|126|10|32,21|0|

All four matching char/{graphic}.pzx resources exist. They have16,8,8,9 action groups respectively, so direct raw-image selection is wrong. Existing PZX assembly bridge can render their frames after script state selects visibility/action. Native still skips all character placements; the next implementation must connect original map script actor state events, not simply show these initially hidden actors. Typed accessors and first-map regression preserve fields for that integration.

## NPC movement tier (2026-09-08)

NPC addresspoint178b30 slotcc at178bfc resolves86d91.86d90 uses table9(XlsNPC), column4, current tableID at actor18 when parameter=-1. Loader86fd2 invokes this slot and writes result to4d9 at86fde. Typed movement_tier now exposes this existing unknown_4 field, preserving the old accessor. Retail rows2 Runa,3 Regret,4 Frey use5; row10 Chael uses4. Corresponding pixel patterns are[5,6,5] and[4,4,4,4]. Test npc_movement_tiers_resolve_original_named_characters passes /tmp/z3-npc-tier-tests.log. XlsNPC is now included in native asset extraction; dry-run package validation /tmp/z3-npc-assets-check.log. Live NPC walking is not yet connected.
