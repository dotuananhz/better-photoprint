#!/bin/bash
# Packs Better PhotoPrint for macOS: an app bundle (Better PhotoPrint.app) inside a
# disk image with a shortcut to Applications, so installing is drag and drop.
# The disk image window's layout is in dmg-settings.py (needs python3, as on every Mac).
#
#   ./installer/macos/build-dmg.sh 0.2.0                          # universal (Apple silicon + Intel) release build
#   ./installer/macos/build-dmg.sh 0.0.0 target/debug/better-photoprint   # quick check with an existing binary
#
# Writes dist/BetterPhotoPrint-<version>-macOS.dmg and prints its path on the last line.
#
# Signing and notarization (optional, set by the release workflow from GitHub secrets):
#   MACOS_SIGN_IDENTITY   a "Developer ID Application: …" identity in the keychain. Without
#                         it the app is signed ad hoc, and its first launch needs
#                         System Settings > Privacy & Security > Open Anyway.
#   Notarization, with a Developer ID only, either
#     NOTARY_KEY_PATH, NOTARY_KEY_ID, NOTARY_ISSUER   an App Store Connect API key (.p8), or
#     NOTARY_PROFILE      credentials saved with `xcrun notarytool store-credentials`.
#   With both, Apple checks the disk image and its ticket is stapled to it, so macOS
#   opens the app without any warning.
set -euo pipefail

VERSION="${1:?usage: build-dmg.sh <version> [binary]}"
VERSION="${VERSION#v}"
BINARY="${2:-}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DIST="$ROOT/dist"
APP_NAME="Better PhotoPrint"
BUNDLE_ID="io.github.dotuananhz.better-photoprint"
# The numeric part only (CFBundleShortVersionString must be like 1.2.3).
SHORT_VERSION="$(echo "$VERSION" | sed -E 's/^([0-9]+(\.[0-9]+)*).*/\1/')"

cd "$ROOT"
if [ -z "$BINARY" ]; then
    export BPP_VERSION="${BPP_VERSION:-v$VERSION}"
    for target in aarch64-apple-darwin x86_64-apple-darwin; do
        rustup target add "$target" >&2
        cargo build --release -p better-photoprint --target "$target" >&2
    done
    BINARY="$ROOT/target/universal/better-photoprint"
    mkdir -p "$(dirname "$BINARY")"
    lipo -create -output "$BINARY" \
        target/aarch64-apple-darwin/release/better-photoprint \
        target/x86_64-apple-darwin/release/better-photoprint
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
APP="$WORK/stage/$APP_NAME.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BINARY" "$APP/Contents/MacOS/better-photoprint"

# App icon: every size iconutil wants, from the 1024 px macOS icon (a dark green plate
# with the logo on Apple's icon grid, transparent margin and shadow; made by
# `export_macos_icon`).
ICONSET="$WORK/AppIcon.iconset"
mkdir -p "$ICONSET"
SRC_ICON="apps/photoprint/assets/icon-macos-1024.png"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$SRC_ICON" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" "$SRC_ICON" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>$APP_NAME</string>
    <key>CFBundleDisplayName</key><string>$APP_NAME</string>
    <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
    <key>CFBundleExecutable</key><string>better-photoprint</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$SHORT_VERSION</string>
    <key>CFBundleVersion</key><string>$SHORT_VERSION</string>
    <key>CFBundleDevelopmentRegion</key><string>vi</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.photography</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSHumanReadableCopyright</key><string>© 2026 Kahald Team. All rights reserved.</string>
</dict>
</plist>
EOF

SIGN_IDENTITY="${MACOS_SIGN_IDENTITY:-}"
if [ -n "$SIGN_IDENTITY" ]; then
    # Developer ID with the hardened runtime and a secure timestamp: what notarization requires.
    codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$APP/Contents/MacOS/better-photoprint"
    codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$APP"
else
    # Ad hoc signature: required for the arm64 code to run after lipo, and keeps the bundle consistent.
    codesign --force --deep --sign - "$APP"
fi
codesign --verify --deep --strict "$APP"

# The disk image window (big icons, app on the left, Applications on the right)
# is laid out by dmgbuild, installed in a throwaway virtualenv.
python3 -m venv "$WORK/venv"
"$WORK/venv/bin/pip" install --quiet --disable-pip-version-check "dmgbuild==1.6.5" >&2
mkdir -p "$DIST"
DMG="$DIST/BetterPhotoPrint-$VERSION-macOS.dmg"
rm -f "$DMG"
"$WORK/venv/bin/dmgbuild" -s "$ROOT/installer/macos/dmg-settings.py" -D app="$APP" "$APP_NAME" "$DMG" >&2

if [ -n "$SIGN_IDENTITY" ]; then
    codesign --force --timestamp --sign "$SIGN_IDENTITY" "$DMG"
    NOTARY_AUTH=()
    if [ -n "${NOTARY_KEY_PATH:-}" ]; then
        NOTARY_AUTH=(--key "$NOTARY_KEY_PATH" --key-id "${NOTARY_KEY_ID:?NOTARY_KEY_ID is not set}" --issuer "${NOTARY_ISSUER:?NOTARY_ISSUER is not set}")
    elif [ -n "${NOTARY_PROFILE:-}" ]; then
        NOTARY_AUTH=(--keychain-profile "$NOTARY_PROFILE")
    fi
    if [ ${#NOTARY_AUTH[@]} -gt 0 ]; then
        echo "Sending the disk image to Apple for notarization (usually a few minutes)…" >&2
        RESULT="$(xcrun notarytool submit "$DMG" "${NOTARY_AUTH[@]}" --wait --timeout 30m --output-format json)"
        echo "$RESULT" >&2
        STATUS="$(echo "$RESULT" | python3 -c 'import json,sys; print(json.load(sys.stdin).get("status", ""))')"
        if [ "$STATUS" != "Accepted" ]; then
            ID="$(echo "$RESULT" | python3 -c 'import json,sys; print(json.load(sys.stdin).get("id", ""))')"
            [ -n "$ID" ] && xcrun notarytool log "$ID" "${NOTARY_AUTH[@]}" >&2 || true
            echo "Notarization failed: $STATUS" >&2
            exit 1
        fi
        xcrun stapler staple "$DMG" >&2
        xcrun stapler validate "$DMG" >&2
        spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG" >&2
    else
        echo "Signed with $SIGN_IDENTITY but not notarized (no NOTARY_* settings)." >&2
    fi
fi
echo "$DMG"
