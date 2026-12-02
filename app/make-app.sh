#!/bin/zsh
# Build the release binary and wrap it in a double-clickable macOS app.
set -euo pipefail
cd "$(dirname "$0")"

cargo build --release

APP="Numi Clone.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp target/release/numi "$APP/Contents/MacOS/numi"
cp assets/icon.icns "$APP/Contents/Resources/icon.icns"

cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key>
    <string>numi</string>
    <key>CFBundleIdentifier</key>
    <string>com.craftanything.numi.clone</string>
    <key>CFBundleName</key>
    <string>Numi Clone</string>
    <key>CFBundleDisplayName</key>
    <string>Numi Clone</string>
    <key>CFBundleIconFile</key>
    <string>icon</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.productivity</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
</dict>
</plist>
PLIST

# An ad-hoc signature is enough for a local build.
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true

echo "Built $APP"
