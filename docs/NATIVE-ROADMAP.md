# Zenonia 3 native restoration

Audited 2026-09-09. This is the current public roadmap. Older plans under
`native-port/` preserve historical findings and are not current completion reports.

![Native restoration progress](progress/progress.svg)

## What the numbers mean

There is no defensible whole-game decompilation percentage yet. This project
reimplements recovered behavior in Rust and Objective-C; the existing HLE runtime
executes original ARM code and does not count as decompiled native game logic.
The [Melee project](https://github.com/doldecomp/melee) has a target binary and
object-diff workflow. We still need an equivalent function inventory and ledger.
Neither test counts, source lines, exported-symbol counts, nor scripts reaching END
with a stub host measure recovered game code.

The graphic reports concrete system implementation and outstanding gates. Its
MPL/PTC percentage counts files passing lossless parser tests only: 214 MPL and
56 PTC files. It does not imply all consumer semantics are known.

Update `docs/progress/status.json`, then run `python3 docs/progress/generate.py`.
Change a status only with linked source, validation, and original-behavior evidence.

## What is already here

- Rust native core: resource formats, typed tables, map navigation, animation,
  script interpreter, combat, inventory, quests, fairy and title systems.
- Objective-C shell: native renderer, touch controls, menu/dialogue presentation,
  engine bridge and partial state persistence.
- Integration tests, asset preparation tools and reverse-engineering notes.
- Separate, existing touchHLE compatibility runtime on the main branch.

Implementation presence is not full gameplay parity. Combat initialization and
restore, enemy behavior, damage feedback, scene composition/darkness, complete
story progression, HUD/menu coverage, audio and saves remain open.

## Parallel work queue

Use one branch or worktree per task. Claim an issue before starting. Keep candidates
out of shared production files until reviewed. One integrator owns `engine.rs`,
`lib.rs`, the C header, `NativeViewController.m`, and the Xcode configuration.

| Order | Workstream | Owns | Acceptance |
| --- | --- | --- | --- |
| P0 | Reproducible baseline | tests and verification tooling | Full suite results with exact fixtures; failures enumerated, no skipped tests presented as passes |
| P0 | Coverage ledger | `docs/progress/`, new analysis tooling | Hash-pinned original function ranges; name/address/size, source mapping, evidence, status; sum nonoverlapping verified bytes / scoped original text bytes |
| P0 | Combat lifecycle and AI | `combat.rs`, combat tests; integration patch separately | Fresh game, Continue, transitions, pursuit/attack/damage/death and original RNG/reward vectors |
| P0 | Renderer and darkness | animation/format tests and RE notes; host patch separately | Original layer/actor/effect order, room darkness/light masks and four-direction combo captures |
| P1 | Story and quests | `script.rs`, `quests.rs`, corresponding tests | Real host consumers, branch conditions and every story gate; stub-host completion does not qualify |
| P1 | Inventory, skills and fairy | `inventory.rs`, `fairy.rs`, corresponding tests | Equip/use/growth/skills, correct tables and complete state round trips |
| P1 | Navigation and traversal | `map_navigation.rs`, corresponding tests | Water, bridges, walls, doors, portals, dash and spawn behavior versus original |
| P1 | UI, sound and persistence | Separate candidate patches for integrator | Original screen/action inventory, sound timing and complete restore |
| P2 | Parity and release | acceptance documentation | Full original/native playthrough comparison, busy-scene timing and physical-device validation |

Foundation tasks can run in parallel within these boundaries. Integrate shared
engine/FFI/host changes serially, rerun the full suite, then validate runtime.
P2 depends on every gameplay workstream. Do not remove HLE until native acceptance
is complete.

## Contributor handoff

Each PR records original addresses or table/layout evidence, changed files, exact
checks and results, runtime proof where relevant, unresolved behavior, and the next
unblocked task. Preserve unknown fields. Do not invent behavior to make a test pass.

## Build and fixtures

```sh
git clone --recursive --branch native-restoration https://github.com/brycemcole/Zenonia-HLE.git
cd Zenonia-HLE
cargo check -p zenonia3_native_core --lib
cargo test -p zenonia3_native_core --no-fail-fast
```

Compilation of the native core needs no retail assets. Many integration tests do.
Supply your own decrypted payload at
`build/evidence/guest-package/Payload/zenonia3.app/` and your own ZIP-format package
at `ios-launcher/Zenonia3.z3pkg`. Some oracle tests additionally require the
ARMv7 slice at `native-port/diagnostics/re/z3-armv7.thin`; compare the recorded
`binary.sha256` against the original executable before analysis. Animation benchmark
tests also reference local `saves/benchmarks/high-mode-calm-20260803` fixtures.
These private fixtures are not published. Missing fixtures are failures, not passes.
See [validation](NATIVE-VALIDATION.md) for the exact snapshot result.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
xcodegen generate --spec native-ios/native-project.yaml
DEVELOPER_DIR=/Applications/Xcode-beta.app/Contents/Developer xcodebuild -project native-ios/Zenonia3Native.xcodeproj -scheme Zenonia3Native -configuration Release -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' -derivedDataPath build/native/public CODE_SIGNING_ALLOWED=NO build
```

XcodeGen and Xcode are required. Use your installed Xcode path. Phone signing needs
your own team. No game packages, assets, binaries, saves, signing material, raw
session transcripts or pending worker patches are included in the published snapshot.
