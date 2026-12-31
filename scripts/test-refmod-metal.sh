#!/bin/bash
# Actual Metal VAE execution on mmh3's small upstream golden, not production weights.
set -euo pipefail
cd "$(dirname "$0")/.."
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
golden=${1:-.build/validation/golden.safetensors}
[[ -f "$golden" && "$(git hash-object "$golden")" == c5f3a2ad9c2a3d73ca1553760127dc06a8473046 ]] || { echo "Expected pinned mmh3 tests/fixtures/video_encoder_tiny.safetensors; pass its path." >&2; exit 1; }
bin="$PWD/dist/release/Metis H3 Studio.app/Contents/Helpers/mmh3"
d=$(mktemp -d); trap 'rm -rf "$d"' EXIT
mkdir -p "$d/models/vae"
cp "$golden" "$d/models/vae/minimax_h3_video_vae_fp16.safetensors"
ffmpeg -hide_banner -v error -f lavfi -i testsrc2=s=64x64 -frames:v 1 "$d/ref.png"
"$bin" metis-refmod --models "$d/models" --reference "$d/ref.png" --out "$d/ref.safetensors"
"$bin" metis-refmod inspect "$d/ref.safetensors" | grep -F '[24, 1, 4, 4]'
