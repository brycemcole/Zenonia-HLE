# Supplying your own game

Zenonia HLE is compatibility software. It does not include Zenonia 3 or a tool
for downloading the game from third parties.

## What is required

The emulator expects the original **32-bit iOS release** packaged as a
**decrypted IPA**. The executable inside an ordinary App Store IPA is encrypted
for Apple's FairPlay system, so simply copying an old iTunes download is
usually not enough.

The safest source is your own previously purchased copy on hardware or in a
backup you control. The exact extraction options depend on the old device,
iOS version, and local law. This project cannot provide legal advice or help
bypass access controls on a copy you do not own.

## Quick validation

An IPA is a ZIP archive. You can inspect its structure without uploading it:

```sh
unzip -l "/path/to/Zenonia3.ipa" | head
```

It should contain a `Payload/…app/` directory. A structurally valid IPA can
still contain an encrypted executable; if so, Zenonia HLE will reject it or
fail very early.

## Privacy and copyright checklist

Before attaching anything to an issue:

- do not upload the IPA or extracted game;
- do not upload `Save0.dat`, `Save1.dat`, `option.sav`, or other personal saves;
- do not upload provisioning profiles or signing certificates;
- prefer the emulator log and a description of the visible behavior;
- remove usernames and home-directory paths from logs if needed.

Repository maintainers will remove links to unauthorized game downloads.
