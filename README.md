# Zenonia 3 for Modern iOS

Runs the original 32-bit iOS release of **Zenonia 3** on modern iPhones using a custom [touchHLE](https://touchhle.org/) runtime with ahead-of-time (AOT) compiled guest blocks — works with normal Xcode signing (no jailbreak or JIT required).

> This repository contains only the runtime and iOS launcher. It does **not** include the game IPA, assets, saves, or signing material. You must supply your own decrypted 32-bit Zenonia 3 `.ipa`.

## Install on your iPhone with Xcode

### 1. Prerequisites
- macOS with **Xcode** installed
- **Rust** with the iOS target:
  ```sh
  rustup target add aarch64-apple-ios
  ```
- **Homebrew** tools:
  ```sh
  brew install boost cmake xcodegen
  ```

### 2. Add your decrypted Zenonia 3 IPA
Copy your decrypted Zenonia 3 `.ipa` to:
```text
ios-launcher/Zenonia3.z3pkg
```

### 3. Build the Rust runtime for iOS
```sh
TOUCHHLE_BOOST_INCLUDE="$(brew --prefix boost)/include" \
IPHONEOS_DEPLOYMENT_TARGET=15.0 \
cargo rustc --release --target aarch64-apple-ios --lib --crate-type staticlib
```

### 4. Build & run in Xcode
```sh
xcodegen generate
open Zenonia3Modern.xcodeproj
```

1. Select the **Zenonia3Modern** target → **Signing & Capabilities**.
2. Pick your **Team** (free Apple ID works) and change the **Bundle Identifier** to something unique (e.g. `com.yourname.zenonia3`).
3. Plug in your iPhone, select it at the top of Xcode, and click **Run** (`Cmd+R`).
4. If using a free Apple ID, trust your developer profile on your iPhone under **Settings → General → VPN & Device Management**, then launch **Zenonia 3**.

## License

Based on [touchHLE](https://touchhle.org/) under the [Mozilla Public License 2.0](LICENSE). Zenonia 3 and its assets are trademarks/copyrights of their respective owners.
