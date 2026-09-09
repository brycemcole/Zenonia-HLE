# Animation direction mapping (unresolved)

Recovered 2026-08-24. The PZA parser in native-port/src/animation_player.rs accepts all 4 PZA files and exposes 32 actions per class. The idle/walk/attack anchors are proven from the existing tests. Direction selection, however, is NOT yet proven.

## Proven facts

- Every PZA action is a list of entries, each u16 image index + i16 dx + i16 dy + 2 flag bytes.
- The PZA file for class 0 (pc/000.pza) has 32 actions. The first 8 actions contain 4-5 entries.
- Action 0 starts with image 0; action 6 starts with image 112; action 14 starts with image 157. These are the established idle/walk/attack anchors used by the current tests.
- The PZA action boundaries are read from a 33-entry u32 offset table into an expanded zlib stream. The parser does this correctly.
- PlayerMotion::action_table_row currently returns 0/6/14; this is the canonical default and is what the existing tests assert.

## What is not proven

- Which of the 32 actions correspond to each of the 8 compass directions.
- Whether actions 0-7 are a single 8-direction set, or a mix of direction and motion phases. The first-entry image sequences are non-monotonic: action 0 = [0,1,2,3], action 1 = [4,6,7,8], action 2 = [29,30,31,32], action 3 = [19,18,19,20], action 4 = [25,26,27,28], action 5 = [21,22,23,24], action 6 = [112,114,115,116,117], action 7 = [60,62,63,64,65]. A simple 8-step compass interpretation is not supported by this pattern.
- The relationship between XlsPCAction rows (64 rows x 16 B) and the 32 PZA actions. The existing table has no recovered field names for this mapping.

## Recommendation

Do not add a hardcoded direction-to-action mapping until either (a) CMvObject::GetPzxFrame / CMvObject::GetAni at 0x3d294 / 0x3d4dc is traced far enough to show how the current action/phase is advanced, or (b) the XlsPCAction fields are recovered with binary addresses. Until then, keep the canonical anchors (idle 0, walk 6, attack 14) and preserve all unknown image indices losslessly.
