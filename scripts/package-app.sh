#!/bin/bash
# Package the built Apple Silicon application bundle as a drag-to-install DMG and a PKG.
set -euo pipefail
cd "$(dirname "$0")/.."

app="${1:-dist/release/Metis H3 Studio.app}"
out_dir="${2:-dist/release}"

if [[ "$(uname -s)" != "Darwin" || "$(uname -m)" != "arm64" ]]; then
  echo 'Requires Apple Silicon macOS (Darwin arm64)' >&2
  exit 1
fi
if [[ ! -d "$app/Contents/MacOS" ]]; then
  echo "Application bundle not found: $app" >&2
  exit 1
fi

if [[ "$app/.." -ef dist/debug || -e "$app/Contents/Resources/metis-debug" ]]; then
  echo "Cannot package a Debug application: $app" >&2
  exit 1
fi

version="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")"
if [[ -z "$version" ]]; then
  echo 'Missing CFBundleShortVersionString in Info.plist' >&2
  exit 1
fi
archs="$(lipo -archs "$app/Contents/MacOS/metis-h3-studio")"
if [[ "$archs" != "arm64" ]]; then
  echo "Expected an arm64-only app bundle, found: $archs" >&2
  exit 1
fi

mkdir -p "$out_dir"
stem="Metis-H3-Studio-v${version}-macOS-arm64"
dmg="$out_dir/$stem.dmg"
pkg="$out_dir/$stem.pkg"

work="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/metis-package.XXXXXX")"
trap 'rm -rf "$work"' EXIT

# Drag-to-Install DMG: the app plus the standard /Applications link.
stage="$work/dmg"
mkdir -p "$stage"
ditto "$app" "$stage/Metis H3 Studio.app"
ln -s /Applications "$stage/Applications"

attempt=1
while true; do
  image="$work/attempt-$attempt.dmg"
  log="$work/hdiutil.log"
  if LC_ALL=C hdiutil create -volname "Metis H3 Studio v${version}" \
      -srcfolder "$stage" -nospotlight -format UDZO -fs HFS+ "$image" >"$log" 2>&1; then
    cat "$log"
    hdiutil verify "$image"
    mv "$image" "$work/$stem.dmg"
    break
  fi
  cat "$log" >&2
  if [[ "$attempt" == 4 ]] || ! grep -Fq 'Resource busy' "$log"; then
    exit 1
  fi
  echo "hdiutil reports a busy resource (attempt $attempt/4); retrying" >&2
  sleep "$((attempt * 5))"
  attempt=$((attempt + 1))
done

# Installer package: installs the app into /Applications.
pkgbuild --component "$app" --install-location /Applications \
  --identifier studio.metis.h3.local --version "$version" "$work/$stem.pkg"

# Finish both formats before replacing any output. Record final paths, not temporary ones.
for file in "$dmg" "$pkg"; do
  staged="$work/${file##*/}"
  sum="$(shasum -a 256 < "$staged")"
  printf '%s  %s\n' "${sum%% *}" "$file" > "$staged.sha256"
done
mv "$work/$stem.dmg" "$work/$stem.pkg" "$work/$stem.dmg.sha256" "$work/$stem.pkg.sha256" "$out_dir/"

ls -lh "$dmg" "$pkg"
cat "$dmg.sha256" "$pkg.sha256"
