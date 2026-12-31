#!/bin/bash
# A locally signed developer bundle, not a notarized distribution.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -sm)" == "Darwin arm64" ]] || { echo 'Requires Apple Silicon macOS' >&2; exit 1; }
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
profile="${1:-release}"
case "$profile" in
  debug) set -- ;;
  release) set -- --release ;;
  *) echo 'Usage: build-app.sh [debug|release]' >&2; exit 2 ;;
esac
# Cargo may choose a custom target directory or target triple. Use its actual artifact.
binary="$(cargo build --locked --bin metis-h3-studio --message-format=json-render-diagnostics "$@" |
  python3 -c '
import json, sys
binary, = (msg["executable"] for msg in map(json.loads, sys.stdin)
           if msg["reason"] == "compiler-artifact" and msg["target"]["name"] == "metis-h3-studio"
           and "bin" in msg["target"]["kind"] and msg.get("executable"))
print(binary)
')"
scripts/build-engine.sh
for engine in relayvsr seedvr2; do scripts/build-mlx-helper.sh "$engine"; done
out_dir="dist/$profile"
mkdir -p "$out_dir"
stage="$(mktemp -d "$out_dir/.metis-build.XXXXXXXX")"
dest="$out_dir/Metis H3 Studio.app"
cleanup() {
  if [[ -d "$stage/previous.app" && ! -e "$dest" ]]; then
    mv "$stage/previous.app" "$dest" || return 1
  fi
  rm -rf "$stage"
}
trap cleanup EXIT
app="$stage/Metis H3 Studio.app"; contents="$app/Contents"; src=.build/mmh3
mkdir -p "$contents"/{MacOS,Helpers,Resources}
# Keep the debug marker inside the signed bundle so it survives copying or renaming.
if [[ "$profile" == debug ]]; then touch "$contents/Resources/metis-debug"; fi
install -d "$contents/Resources/locales"
for catalog in assets/locales/*.json; do
    install -m 644 "$catalog" "$contents/Resources/locales/"
done
install -m 755 "$binary" "$contents/MacOS/metis-h3-studio"
install -m 755 ".build/metis-engine-target/release/mmh3" "$contents/Helpers/mmh3"
install -m 644 "$src/LICENSE" "$contents/Resources/mmh3-LICENSE"
install -m 644 "$src/NOTICE" "$contents/Resources/mmh3-NOTICE"
# Keep each MLX runtime beside the exact metallib it was compiled with. The two
# SwiftPM checkouts pin different MLX versions; never merge their resources.
for engine in relayvsr seedvr2; do
  repo="mlx-$engine-swift"
  exe=relayvsr-smoke; [[ "$engine" == seedvr2 ]] && exe=seedvr2-package-smoke
  product=".build/$repo/.build/out/Products/Release"; dst="$contents/Resources/engines/$repo"
  mkdir -p "$dst" "$contents/Resources/Licenses/$repo"
  install -m 755 "$product/$exe" "$dst/$exe"
  install -m 644 "$product/$exe.metis" "$dst/$exe.metis"
  install -m 644 "$product/mlx-swift_Cmlx.bundle/Contents/Resources/default.metallib" "$dst/mlx.metallib"
  for dep in ".build/$repo" ".build/$repo/.build/checkouts/"*; do
    test -d "$dep" || continue
    license_dir="$contents/Resources/Licenses/$repo/$(basename "$dep")"
    for license in "$dep"/LICENSE* "$dep"/NOTICE* "$dep"/COPYING*; do
      test -f "$license" || continue
      mkdir -p "$license_dir"; install -m 644 "$license" "$license_dir/"
    done
  done
  codesign --force --sign - "$dst/$exe"
done
install -m 644 packaging/Info.plist "$contents/Info.plist"
if [[ -f packaging/Metis.icns ]]; then install -m 644 packaging/Metis.icns "$contents/Resources/Metis.icns"; fi
plutil -lint "$contents/Info.plist"
codesign --force --sign - "$contents/Helpers/mmh3"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
"$contents/Resources/engines/mlx-relayvsr-swift/relayvsr-smoke" metis-device
"$contents/Resources/engines/mlx-seedvr2-swift/seedvr2-package-smoke" --metis-device --out /dev/null
# Do not disturb the previous app until signing and both device probes succeeded.
if [[ -e "$dest" || -L "$dest" ]]; then
  [[ -d "$dest" && ! -L "$dest" ]] || { echo "Unexpected app destination" >&2; exit 1; }
  mv "$dest" "$stage/previous.app"
fi
mv "$app" "$dest"
printf '%s\n' "$PWD/$dest"
