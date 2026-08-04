# Troubleshooting

## macOS says the app cannot be opened

Control-click **Zenonia HLE**, choose **Open**, and confirm once. The release is
ad-hoc signed but not Apple-notarized. Do not disable Gatekeeper globally.

If the download was damaged, delete it and download the release asset again.

## Zenonia 3 does not appear in the picker

Check that:

- the file ends in `.ipa`;
- it is directly inside `touchHLE_apps`, not in another nested folder;
- it contains a `Payload/…app/` directory; and
- it is the 32-bit iOS version, not an Android APK or extracted folder.

## The app is encrypted

An App Store archive can be structurally valid while its executable remains
FairPlay-encrypted. Zenonia HLE cannot run that executable. Use a decrypted copy
obtained from a game copy you legitimately control; do not ask for downloads in
issues.

## Black screen or frozen menu frame

Remove custom options that disable composition or change the GLES backend. The
supported Zenonia defaults are:

```text
--landscape-right --gles1=gles1_native --force-composition --print-fps
```

Attach `touchHLE_log.txt` to a bug report after removing private paths. State
whether audio continued and whether the guest FPS counter changed.

## Input is offset or a button remains pressed

Report:

- Mac model and macOS version;
- fullscreen or windowed mode;
- mouse, trackpad, or controller;
- the exact visible button and where the pointer was; and
- whether a short click, long press, or drag was used.

Alignment, hold duration, and delayed delivery are different bugs.

## Performance is low

Use Standard/Low graphics first. Compare the same live gameplay scene, not a
menu or loading screen. Include guest FPS rather than display refresh rate.

High graphics is expected to be materially slower in the first release.

## Save problems

Stop the emulator and restore the complete game data directory from your
backup. Do not mix individual files from different save snapshots unless you
know the game's format. Never attach a personal save publicly.
