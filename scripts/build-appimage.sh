#!/usr/bin/env bash
# Builds the AppImage and copies it, with the udev rule, into dist/.
# Usage: scripts/build-appimage.sh <version>
set -euo pipefail

version="${1:?usage: build-appimage.sh <version>}"
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

# linuxdeploy is itself an AppImage: extract it instead of mounting, so no FUSE is needed.
export APPIMAGE_EXTRACT_AND_RUN=1
# linuxdeploy's bundled strip can't handle newer ELF sections; the binary is already stripped.
export NO_STRIP=true

npx --yes @tauri-apps/cli@2 build --bundles appimage

rm -rf dist && mkdir -p dist
cp "${CARGO_TARGET_DIR:-target}"/release/bundle/appimage/*.AppImage "dist/rpmbridge-${version}-x86_64.AppImage"
cp packaging/99-rpmbridge-leds.rules dist/
ls -lh dist
