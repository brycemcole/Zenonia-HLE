# What we changed in touchHLE

Zenonia HLE started from touchHLE and keeps its high-level emulation model:
the original ARM application runs while host implementations provide the old
iPhone OS frameworks it calls.

This document is a map of our compatibility work, not a claim that every game
path has been completed.

## Framework compatibility

Zenonia 3 exercised framework behavior that the starting touchHLE revision did
not yet implement. The fork adds or expands pieces of:

- Core Foundation run loops, timers, strings, URLs, and read streams;
- Foundation run loops, timers, strings, exceptions, file handles, property
  lists, logging, and operation queues;
- UIKit application, alert, button, and touch behavior;
- Audio Toolbox queue/session behavior;
- OpenGL ES/EAGL surface and composition behavior;
- POSIX files, strings, sockets, DNS, and crypto helpers.

These are emulator-side implementations. The original game binary and assets
are not patched into the repository.

## Graphics and presentation

The rendering path is:

```text
guest ARM code
  → touchHLE OpenGL ES / EAGL emulation
  → renderbuffer
  → Core Animation composition
  → Mac display
```

The public Mac build defaults to `gles1_on_gl2` and `--force-composition`.
The experimental iPhone host uses the native GLES driver. Earlier
direct-present experiments could leave black, stale, or menu-only frames.
Composition is therefore the supported path even when it carries some overhead.

High graphics primarily increases guest work. Host compositor FPS is not the
same as game FPS, so performance reports should use the guest FPS counter and
a repeatable in-game scene.

## Orientation and input

Zenonia assumes a fixed 480×320 landscape coordinate system. The fork keeps
the selected landscape orientation consistent and maps host pointer/touch
coordinates through the rendered viewport into guest coordinates.

The code also avoids collapsing a short press into a down/up pair that the
guest never observes. Input reports should distinguish alignment, held-button
behavior, and delayed delivery; they are separate failure modes.

## CPU execution and performance

Normal Mac builds use Dynarmic's ARM translation path. The repository also
contains a portable interpreter and guarded Zenonia-specific hot paths
developed for the no-JIT modern-iPhone experiment.

The guarded RGB565/font alpha-blend path replaces a verified hot guest loop
only when its preconditions match and otherwise falls back to general ARM
execution. This improves a known transition bottleneck without treating a
game-specific optimization as a general instruction implementation.

Diagnostics added during the work include guest FPS output, translated-opcode
coverage, input mapping reports, scripted reproduction taps, and bounded
performance probes. Diagnostic switches are not performance features and are
disabled by default.

## What remains

- High-graphics performance is not yet at the standard-graphics target.
- A title-screen launch does not prove a full playthrough.
- Some network-era services used by the original game may no longer exist.
- The modern-iPhone host is experimental and is not shipped in the Mac release.

For a deeper rendering and CPU analysis, see
[`dev-docs/zenonia3-rendering-performance-architecture.md`](../dev-docs/zenonia3-rendering-performance-architecture.md).
