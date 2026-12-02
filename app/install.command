#!/bin/zsh
# Double-click this file in Finder to install the calculator into Applications.
# It never touches the original Numi.app; this app is called "Numi Clone.app".
set -euo pipefail
cd "$(dirname "$0")"

if [ ! -d "Numi Clone.app" ]; then
  ./make-app.sh
fi

DEST="/Applications/Numi Clone.app"
rm -rf "$DEST"
cp -R "Numi Clone.app" "$DEST"
xattr -dr com.apple.quarantine "$DEST" 2>/dev/null || true
open "$DEST"
echo "Installed to $DEST"
