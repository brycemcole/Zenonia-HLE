# Costume depth order

Original player draw911a8->40ab8 invokes virtualC0=93bf8. That routine calls costume47730 with active animation frame. It reads PZF depth for weapon(member0xc), side_hand(0x10), effect(0x14, result discarded), head(4). GetDepthC(0)47cec dispatches member function through1752f4->21c628->cc164. cc164 scans pieces/effect opcodes in file order, returning first117..126 minus116; otherwise0. Thus opcode117 is a depth marker, not a color transform.

Costume part-name table17705c is head, armor, weapon, side_hand, effect. Vtable177034 maps slots8 weapon, C effect,10 side_hand,14 head,18 armor. 47730 draw order (back to front):

- weapon depth1 and hand depth1: weapon, hand, armor, head, effect.
- hand depth1 only: hand, armor, head, weapon, effect.
- weapon depth1 only: weapon, armor, head, hand, effect.
- neither, head depth1: head, armor, weapon, hand, effect.
- otherwise: armor, head, weapon, hand, effect.

Class000 side_hand frames0..13 contain117 and depth1; frames14..17 depth0. South idle frames0..3 therefore place off-hand behind armor. Native previously placed it above armor for every direction. The old layer ordering was provisional and contradicted this evidence. Current bridge applies recovered per-frame order and routes effect through PZF pieces too, replacing the unrelated raw-frame attack image placement. Motion action selection, initial equipment and pixel color effects remain incomplete.
