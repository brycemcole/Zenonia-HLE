#!/bin/sh
set -eu

if [ "$#" -ne 3 ]; then
    echo "Usage: $0 path/to/touchHLE version output.zip" >&2
    exit 1
fi

BINARY_PATH="$1"
VERSION="$2"
OUTPUT_ARCHIVE="$3"
PLIST_VERSION=${VERSION#v}
SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
STAGING_DIR=$(mktemp -d "${TMPDIR:-/tmp}/zenonia-hle.XXXXXX")
APP_DIR="$STAGING_DIR/Zenonia HLE.app"

cleanup() {
    rm -rf "$STAGING_DIR"
}
trap cleanup EXIT HUP INT TERM

mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"
cp "$BINARY_PATH" "$APP_DIR/Contents/MacOS/ZenoniaHLE"
cp -R "$REPO_ROOT/touchHLE_dylibs" "$APP_DIR/Contents/Resources/"
cp -R "$REPO_ROOT/touchHLE_fonts" "$APP_DIR/Contents/Resources/"
cp "$REPO_ROOT/touchHLE_default_options.txt" "$APP_DIR/Contents/Resources/"
cp "$REPO_ROOT/README.md" "$APP_DIR/Contents/Resources/README.md"
cp "$REPO_ROOT/LICENSE" "$APP_DIR/Contents/Resources/LICENSE"

ICONSET="$STAGING_DIR/ZenoniaHLE.iconset"
mkdir "$ICONSET"
cp "$REPO_ROOT/res/icon.png" "$ICONSET/icon_512x512.png"
iconutil -c icns -o "$APP_DIR/Contents/Resources/ZenoniaHLE.icns" "$ICONSET"
rm -rf "$ICONSET"

plutil -create xml1 "$APP_DIR/Contents/Info.plist"
plutil -insert CFBundleName -string "Zenonia HLE" "$APP_DIR/Contents/Info.plist"
plutil -insert CFBundleDisplayName -string "Zenonia HLE" "$APP_DIR/Contents/Info.plist"
plutil -insert CFBundleIdentifier -string "com.brycecole.zenonia-hle" "$APP_DIR/Contents/Info.plist"
plutil -insert CFBundleShortVersionString -string "$PLIST_VERSION" "$APP_DIR/Contents/Info.plist"
plutil -insert CFBundleVersion -string "$PLIST_VERSION" "$APP_DIR/Contents/Info.plist"
plutil -insert CFBundleExecutable -string "ZenoniaHLE" "$APP_DIR/Contents/Info.plist"
plutil -insert CFBundleIconFile -string "ZenoniaHLE" "$APP_DIR/Contents/Info.plist"
plutil -insert NSHighResolutionCapable -bool true "$APP_DIR/Contents/Info.plist"

# CI does not have a Developer ID certificate. Ad-hoc signing keeps the bundle
# internally consistent; users may still need Control-click > Open once.
codesign --force --deep --sign - "$APP_DIR"

mkdir -p "$(dirname -- "$OUTPUT_ARCHIVE")"
rm -f "$OUTPUT_ARCHIVE"
ditto -c -k --sequesterRsrc --keepParent "$APP_DIR" "$OUTPUT_ARCHIVE"
echo "Created $OUTPUT_ARCHIVE"
