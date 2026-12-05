#!/bin/bash
# Packs Better PhotoPrint for the Mac App Store: a sandboxed, signed app bundle in an
# installer package (.pkg) that you upload to App Store Connect with Transporter.
# (The Developer ID disk image, for use outside the store, is build-dmg.sh.)
#
#   ./installer/macos/build-mas.sh 0.2.0                                  # universal release build
#   ./installer/macos/build-mas.sh 0.0.0 target/debug/better-photoprint   # reuse an existing binary
#
# Writes dist/BetterPhotoPrint-<version>-MacAppStore.pkg and prints its path on the last line.
# The app is a paid app sold by the store: no trial and no purchase code in the app.
#
# Settings (environment), from your Apple Developer account:
#   MAS_TEAM_ID             10-character Team ID (developer.apple.com > Membership details)
#   MAS_APP_IDENTITY        signing identity for the app, e.g.
#                           "Apple Distribution: Your Name (TEAMID)" or
#                           "3rd Party Mac Developer Application: Your Name (TEAMID)"
#   MAS_INSTALLER_IDENTITY  signing identity for the package, e.g.
#                           "3rd Party Mac Developer Installer: Your Name (TEAMID)" or
#                           "Mac Installer Distribution: Your Name (TEAMID)"
#   MAS_PROVISION_PROFILE   path to the Mac App Store provisioning profile (.provisionprofile)
#                           of the App ID below
#   MAS_BUNDLE_ID           the explicit App ID registered for the app
#                           (default com.kahaldteam.betterphotoprint)
#   BUILD_NUMBER            CFBundleVersion; App Store Connect needs it to grow with every
#                           upload (default: the current date and time, YYYYMMDDHHMM)
set -euo pipefail

VERSION="${1:?usage: build-mas.sh <version> [binary]}"
VERSION="${VERSION#v}"
BINARY="${2:-}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DIST="$ROOT/dist"
APP_NAME="Better PhotoPrint"
BUNDLE_ID="${MAS_BUNDLE_ID:-com.kahaldteam.betterphotoprint}"
TEAM_ID="${MAS_TEAM_ID:?MAS_TEAM_ID is not set}"
APP_IDENTITY="${MAS_APP_IDENTITY:?MAS_APP_IDENTITY is not set}"
INSTALLER_IDENTITY="${MAS_INSTALLER_IDENTITY:?MAS_INSTALLER_IDENTITY is not set}"
PROFILE="${MAS_PROVISION_PROFILE:?MAS_PROVISION_PROFILE is not set}"
[ -f "$PROFILE" ] || { echo "Provisioning profile not found: $PROFILE" >&2; exit 1; }
# The numeric part only (CFBundleShortVersionString must be like 1.2.3).
SHORT_VERSION="$(echo "$VERSION" | sed -E 's/^([0-9]+(\.[0-9]+)*).*/\1/')"
BUILD_NUMBER="${BUILD_NUMBER:-$(date +%Y%m%d%H%M)}"

cd "$ROOT"
if [ -z "$BINARY" ]; then
    # BPP_MAS: the About dialog says the App Store handles updates.
    export BPP_VERSION="${BPP_VERSION:-v$VERSION}"
    export BPP_MAS=1
    for target in aarch64-apple-darwin x86_64-apple-darwin; do
        rustup target add "$target" >&2
        cargo build --release -p better-photoprint --target "$target" >&2
    done
    BINARY="$ROOT/target/universal-mas/better-photoprint"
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
cp "$PROFILE" "$APP/Contents/embedded.provisionprofile"

# App icon: every size iconutil wants, from the 1024 px macOS icon.
ICONSET="$WORK/AppIcon.iconset"
mkdir -p "$ICONSET"
SRC_ICON="apps/photoprint/assets/icon-macos-1024.png"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$SRC_ICON" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" "$SRC_ICON" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"

cat > "$APP/Contents/Info.plist" <<PLIST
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
    <key>CFBundleVersion</key><string>$BUILD_NUMBER</string>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleLocalizations</key><array><string>en</string><string>vi</string></array>
    <key>LSApplicationCategoryType</key><string>public.app-category.photography</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>ITSAppUsesNonExemptEncryption</key><false/>
    <key>NSHumanReadableCopyright</key><string>© 2026 Kahald Team. All rights reserved.</string>
</dict>
</plist>
PLIST

# Sandbox entitlements: the app only reads photos the user picks or drops, and prints.
# The application identifier and team come from the provisioning profile's App ID.
sed -e "s/__TEAM_ID__/$TEAM_ID/g" -e "s/__BUNDLE_ID__/$BUNDLE_ID/g" \
    "$ROOT/installer/macos/entitlements-mas.plist" > "$WORK/entitlements.plist"
plutil -lint "$WORK/entitlements.plist" >&2

codesign --force --sign "$APP_IDENTITY" --entitlements "$WORK/entitlements.plist" "$APP"
codesign --verify --deep --strict "$APP"

mkdir -p "$DIST"
PKG="$DIST/BetterPhotoPrint-$VERSION-MacAppStore.pkg"
rm -f "$PKG"
productbuild --component "$APP" /Applications --sign "$INSTALLER_IDENTITY" "$PKG" >&2
pkgutil --check-signature "$PKG" >&2
echo "$PKG"
