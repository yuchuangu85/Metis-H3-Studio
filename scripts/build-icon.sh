#!/bin/bash
# Regenerate the PNG master and every standard macOS icon representation.
set -euo pipefail
cd "$(dirname "$0")/.."

work="$(mktemp -d "${TMPDIR:-/tmp}/metis-icon.XXXXXX")"
trap 'rm -rf "$work"' EXIT
iconset="$work/Metis.iconset"
mkdir -p "$iconset"
swift packaging/draw-icon.swift "$work/Metis.png"

for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$work/Metis.png" \
        --out "$iconset/icon_${size}x${size}.png" >/dev/null
    retina=$((size * 2))
    sips -z "$retina" "$retina" "$work/Metis.png" \
        --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done

iconutil -c icns "$iconset" -o "$work/Metis.icns"
install -m 644 "$work/Metis.png" packaging/Metis.png
install -m 644 "$work/Metis.icns" packaging/Metis.icns
printf '%s\n' 'Generated packaging/Metis.png and packaging/Metis.icns'
