#!/bin/zsh
# Double-click this file in Finder to install the calculator into Applications.
# It never touches the original Numi.app; this app is called "num-craft.app".
set -euo pipefail
cd "$(dirname "$0")"

if [ ! -d "num-craft.app" ]; then
  ./make-app.sh
fi

DEST="/Applications/num-craft.app"
rm -rf "$DEST"
cp -R "num-craft.app" "$DEST"
xattr -dr com.apple.quarantine "$DEST" 2>/dev/null || true
open "$DEST"
echo "Installed to $DEST"
