#!/bin/bash
# Reproduce the Apple Silicon engine used by this integration. No model download.
set -euo pipefail
cd "$(dirname "$0")/.."
sha=63594b5070ac7a83403418362c759aab006e207f
engine=.build/mmh3
if [[ ! -d "$engine/.git" ]]; then
  mkdir -p "$engine"; git -C "$engine" init -q
fi
# An interrupted first fetch leaves .git in place without a usable checkout.
if ! git -C "$engine" rev-parse -q --verify HEAD >/dev/null; then
  if ! git -C "$engine" remote get-url origin >/dev/null 2>&1; then
    git -C "$engine" remote add origin https://github.com/mmh3-org/mmh3.git
  fi
  git -C "$engine" fetch --depth 1 --filter=blob:none origin "$sha"
  git -C "$engine" sparse-checkout init --cone
  git -C "$engine" sparse-checkout set src crates
  git -C "$engine" checkout --detach "$sha"
fi
[[ "$(git -C "$engine" rev-parse HEAD)" == "$sha" ]] || { echo "Unexpected mmh3 checkout, leaving it untouched" >&2; exit 1; }
# Rebuild the small adapter in an isolated generated source tree, never patch a user's engine.
key="$(cat engine/mmh3-refmod.patch engine/dit-profile.patch engine/lora-alpha.patch engine/prompt-cache.patch engine/*.rs | shasum -a 256 | cut -d' ' -f1)"
variant=".build/metis-mmh3-$sha-$key"
if [[ ! -f "$variant/.ready" ]]; then
    mkdir -p "$variant"
    git -C "$engine" diff --quiet HEAD -- src crates Cargo.toml Cargo.lock || { echo "Unexpected tracked mmh3 source edits" >&2; exit 1; }
    (cd "$engine"; git ls-files -z -- src crates Cargo.toml Cargo.lock | tar --null -T - -cf -) | tar -xf - -C "$variant"
    (cd "$variant"; patch -s -p1 < "../../engine/mmh3-refmod.patch")
    (cd "$variant"; patch -s -p1 < "../../engine/dit-profile.patch")
    (cd "$variant"; patch -s -p1 < "../../engine/lora-alpha.patch")
    (cd "$variant"; patch -s -p1 < "../../engine/prompt-cache.patch")
    for module in refmod conditioning remake window refstrength session; do cp "engine/$module.rs" "$variant/src/metis_$module.rs"; done
    touch "$variant/.ready"
fi
export CARGO_TARGET_DIR="$PWD/.build/metis-engine-target"
(cd "$variant"; cargo build --release --locked --features metal --bin mmh3 --bin mmh3-tools)
"$CARGO_TARGET_DIR/release/mmh3-tools" device
