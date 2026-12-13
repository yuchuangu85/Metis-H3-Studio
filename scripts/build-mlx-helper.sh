#!/bin/bash
# Opt-in upstream build only. Keep the built product beside its Metal resources.
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-}" in
 seedvr2) repo=mlx-seedvr2-swift; sha=9995a756216e88b38d2275405f19cf22a4683305; product=seedvr2-package-smoke;;
 relayvsr) repo=mlx-relayvsr-swift; sha=03272615ed20cd39fb73c3c5be71f8cf60b910f3; product=relayvsr-smoke;;
 *) echo "Usage: $0 {seedvr2|relayvsr}" >&2; exit 2;;
esac
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
xcrun metal --version >/dev/null || { echo 'Xcode requires MetalToolchain (xcodebuild -downloadComponent MetalToolchain).' >&2; exit 1; }
lockfile="$PWD/packaging/mlx-locks/$1.resolved"
dir="$PWD/.build/$repo"
if [[ ! -d "$dir" ]]; then
  mkdir -p "$dir"
  git -C "$dir" init -q
  git -C "$dir" remote add origin "https://github.com/xocialize/$repo.git"
fi
if ! git -C "$dir" rev-parse -q --verify HEAD >/dev/null; then
  git -C "$dir" fetch --depth 1 origin "$sha"
  git -C "$dir" checkout --detach "$sha"
fi
[[ "$(git -C "$dir" rev-parse HEAD)" == "$sha" ]] || { echo 'Unexpected checkout; no changes made' >&2; exit 1; }
patch="$PWD/engine/$1.patch"
cd "$dir"
# The .build checkout is managed. Never reset local changes or modify a user-supplied runner.
if ! git apply --reverse --check "$patch" 2>/dev/null; then
    git diff --quiet -- Sources || { echo 'Unexpected helper source edits; not patching' >&2; exit 1; }
    git apply --check "$patch"; git apply "$patch"
fi
if [[ -f Package.resolved ]] && ! cmp -s "$lockfile" Package.resolved; then
  echo 'The generated checkout has a different package resolution; leaving it untouched.' >&2; exit 1
fi
[[ -f Package.resolved ]] || cp "$lockfile" Package.resolved
swift build --only-use-versions-from-resolved-file -c release --build-system swiftbuild --product "$product"
find "$dir/.build" -type f -name "$product" -perm -111

# Marker identifies our extension: the stock Relay CLI silently ignores unknown flags.
dst="$dir/.build/out/Products/Release"
test -x "$dst/$product"
printf '%s\n' "metis-mlx-2" > "$dst/$product.metis"
