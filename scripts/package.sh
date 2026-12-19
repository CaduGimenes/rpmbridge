#!/usr/bin/env bash
# Builds the release binary and packs it with the udev rule into dist/.
# Usage: scripts/package.sh <version>
set -euo pipefail

version="${1:?usage: package.sh <version>}"
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

cargo build --release --locked -p rpmbridge

pkg="rpmbridge-${version}-x86_64-linux"
rm -rf dist && mkdir -p "dist/${pkg}"
cp target/release/rpmbridge packaging/99-rpmbridge-leds.rules README.md LICENSE "dist/${pkg}/"
tar -C dist -czf "dist/${pkg}.tar.gz" "${pkg}"
echo "Package created: dist/${pkg}.tar.gz"
