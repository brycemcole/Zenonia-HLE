# Mac quick start

This guide gets a legally obtained copy of Zenonia 3 running with the prebuilt
Zenonia HLE app. It does not require Xcode or Rust.

## 1. Choose the correct download

From the GitHub **Releases** page, download:

- `macOS-arm64.zip` for an Apple silicon Mac (M1 or newer); or
- `macOS-x86_64.zip` for an Intel Mac.

To check, choose Apple menu → **About This Mac** and look for **Chip** or
**Processor**.

## 2. Install Zenonia HLE

Open the ZIP and drag **Zenonia HLE** to Applications.

The community build is ad-hoc signed and is not notarized by Apple. On the
first launch:

1. Control-click **Zenonia HLE** in Applications.
2. Choose **Open**.
3. Choose **Open** again in the confirmation dialog.

Do not disable Gatekeeper globally.

## 3. Add your copy of Zenonia 3

Zenonia HLE needs a **decrypted 32-bit iOS IPA**. An encrypted App Store
download cannot run. See [Supplying your own game](bring-your-own-game.md)
before continuing.

In Finder, choose **Go → Go to Folder…** and enter:

```text
~/Library/Application Support/touchhle.org/touchHLE/touchHLE_apps/
```

Create the final `touchHLE_apps` folder if it does not exist, then copy the IPA
into it without extracting it.

## 4. Launch

Open Zenonia HLE. The app picker should list Zenonia 3. Select it to start.

The fork applies the known-safe Zenonia defaults automatically:

- upright landscape-left orientation on Mac;
- OpenGL ES 1-on-desktop-GL2 emulation;
- Core Animation composition; and
- guest FPS logging.

## Keyboard controls

Zenonia HLE maps the Mac keyboard to Zenonia's on-screen controls:

| Keys | Action |
| --- | --- |
| Arrow keys | Move, including diagonals |
| `S` or Space | Main attack |
| `Q` / `E` | Upper-left / upper-right skill |
| `A` / `D` | Middle-left / middle-right skill |
| `Z` / `X` | Lower-left / lower-right skill |
| `1`–`6` | Bottom hotbar slots |
| `R` | Secondary/change action |

Keyboard touches can be held and combined, so movement and attacks work at the
same time. Mouse/touch input remains available for menus and inventory screens.

Use **Standard/Low graphics** first. High graphics is significantly more
demanding and is still a performance target.

## 5. Back up saves

Before reusing a valuable save, copy the game's complete data directory
somewhere safe. Zenonia HLE stores per-game data under its Application Support
directory. The exact path is printed near the start of `touchHLE_log.txt`.

Never overwrite an original-device save with a test save unless you already
have a separate backup.

## Updating

Quit Zenonia HLE, replace the app in Applications, and keep the Application
Support directory in place. Updating the emulator should not require replacing
the IPA or saves, but backups are still strongly recommended for early
releases.
