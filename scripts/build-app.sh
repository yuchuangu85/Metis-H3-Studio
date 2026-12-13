#!/bin/bash
# A locally signed developer bundle, not a notarized distribution.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -sm)" == "Darwin arm64" ]] || { echo 'Requires Apple Silicon macOS' >&2; exit 1; }
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
profile="${1:-release}"
case "$profile" in debug) cargo build --locked;; release) cargo build --locked --release;; *) echo 'Usage: build-app.sh [debug|release]' >&2; exit 2;; esac
scripts/build-engine.sh
for engine in relayvsr seedvr2; do scripts/build-mlx-helper.sh "$engine"; done
app='dist/Metis H3 Studio.app'; contents="$app/Contents"; src=.build/mmh3
mkdir -p "$contents"/{MacOS,Helpers,Resources}
install -d "$contents/Resources/locales"
for catalog in assets/locales/*.json; do
    install -m 644 "$catalog" "$contents/Resources/locales/"
done
install -m 755 "target/$profile/metis-h3-studio" "$contents/MacOS/metis-h3-studio"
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
    dest="$contents/Resources/Licenses/$repo/$(basename "$dep")"
    for license in "$dep"/LICENSE* "$dep"/NOTICE* "$dep"/COPYING*; do
      test -f "$license" || continue
      mkdir -p "$dest"; install -m 644 "$license" "$dest/"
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
printf '%s\n' "$PWD/$app"
