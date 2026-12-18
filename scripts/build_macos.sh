#!/usr/bin/env bash
# Build a macOS .app bundle and .dmg. Run on macOS only.
# Usage: ./scripts/build_macos.sh
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$(pwd)"
OUT="$ROOT/target/macos"
APP="$OUT/ChillNote.app"
BUILD="$(mktemp -d)"
trap 'rm -rf "$BUILD"' EXIT

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "This script must run on macOS." >&2
  exit 1
fi

echo "Building release binary..."
cargo build --release
strip "$ROOT/target/release/chillnote"

mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$ROOT/target/release/chillnote" "$APP/Contents/MacOS/chillnote"

# Produce an .icns from the bundled PNG using macOS' iconutil.
ICONSET="$BUILD/chillnote.iconset"
mkdir -p "$ICONSET"
for spec in \
  "16:icon_16x16.png" "32:icon_16x16@2x.png" \
  "32:icon_32x32.png" "64:icon_32x32@2x.png" \
  "128:icon_128x128.png" "256:icon_128x128@2x.png" \
  "256:icon_256x256.png" "512:icon_256x256@2x.png" \
  "512:icon_512x512.png" "1024:icon_512x512@2x.png"; do
  size="${spec%%:*}"
  name="${spec#*:}"
  sips -z "$size" "$size" "$ROOT/assets/icon.png" --out "$ICONSET/$name" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/chillnote.icns"

cat > "$APP/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleExecutable</key><string>chillnote</string>
  <key>CFBundleIdentifier</key><string>dev.chillnote.app</string>
  <key>CFBundleName</key><string>ChillNote</string>
  <key>CFBundleDisplayName</key><string>ChillNote</string>
  <key>CFBundleIconFile</key><string>chillnote.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>CFBundleVersion</key><string>0.1.0</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF

mkdir -p "$OUT"
rm -f "$OUT/ChillNote.dmg"
hdiutil create -volname ChillNote -srcfolder "$APP" -ov -format UDZO "$OUT/ChillNote.dmg"

echo ""
echo "Built: $OUT/ChillNote.dmg"
