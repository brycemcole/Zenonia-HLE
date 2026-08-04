# Build Zenonia HLE on macOS

These instructions build the emulator only. A game is not required to compile
or package Zenonia HLE.

## Prerequisites

Install:

- Xcode command-line tools;
- Rust through `rustup`;
- Git; and
- Boost through Homebrew.

```sh
xcode-select --install
brew install boost
```

## Clone and build

```sh
git clone --recurse-submodules https://github.com/brycemcole/Zenonia-HLE.git
cd Zenonia-HLE
cargo build --locked --release
```

The binary is written to:

```text
target/release/touchHLE
```

Run it from the repository root with:

```sh
cargo run --locked --release
```

## Create a distributable app archive

```sh
dev-scripts/make-zenonia-hle-macos.sh \
  target/release/touchHLE \
  local \
  dist/Zenonia-HLE-local-macOS.zip
```

The package is ad-hoc signed. A public distribution signed with a Developer ID
would also need Apple's notarization process; this repository does not contain
private signing credentials.

## Architecture-specific builds

On Apple silicon:

```sh
rustup target add aarch64-apple-darwin
cargo build --locked --release --target aarch64-apple-darwin
```

On Intel:

```sh
rustup target add x86_64-apple-darwin
cargo build --locked --release --target x86_64-apple-darwin
```

The GitHub workflow builds each architecture on matching hardware instead of
cross-compiling touchHLE.

## Tests

For a source change, start with:

```sh
cargo check --locked
cargo test --locked
```

Game-specific verification must also record the exact scene, graphics mode,
guest FPS, Mac architecture, and visible result. Do not add an IPA or save to a
test fixture.
