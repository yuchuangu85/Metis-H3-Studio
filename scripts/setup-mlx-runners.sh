#!/bin/bash
# Install the external Python/MLX runners for Wan 2.2 and HunyuanVideo 1.5
# and point Metis H3 Studio's settings.json at them.
# Models are NOT downloaded here: use the Wan 2.2 / HunyuanVideo pages in the app.
# HunyuanVideo's optional PocketAI Q8 package is gated and self-contained; install it
# manually as described in docs/wan22_hunyuan_video.md.
set -euo pipefail

which="${1:-all}"
case "$which" in wan|hunyuan|all) ;; *) echo "Usage: $0 [wan|hunyuan|all]" >&2; exit 2;; esac
PYTHON="${PYTHON:-python3.11}"
command -v "$PYTHON" >/dev/null || { echo "Need python3.11 (set PYTHON to override)" >&2; exit 1; }
ROOT="${METIS_RUNNERS_DIR:-$HOME/.metis-h3-studio/runners}"
SETTINGS="${METIS_SETTINGS:-$HOME/Library/Application Support/Metis H3 Studio/settings.json}"
mkdir -p "$ROOT"

install_wan() {
  local repo="$ROOT/wan22" venv="$ROOT/wan22/.venv"
  if [[ -x "$venv/bin/python" ]] && "$venv/bin/python" -c 'import mlx_video' >/dev/null 2>&1; then
    echo "Wan runner already installed at $repo"
  else
    if [[ ! -d "$repo/.git" ]]; then
      echo "Cloning mlx-video-ultra..."
      git clone --depth 1 https://github.com/ronovatr/mlx-video-ultra "$repo"
    fi
    [[ -x "$venv/bin/python" ]] || "$PYTHON" -m venv "$venv"
    "$venv/bin/pip" install -e "$repo"
  fi
}

install_hunyuan() {
  local repo="$ROOT/hunyuan" venv="$ROOT/hunyuan/.venv"
  if [[ -x "$venv/bin/python" ]] && [[ -f "$repo/generate.py" ]] && "$venv/bin/python" -c 'import mlx, transformers' >/dev/null 2>&1; then
    echo "Hunyuan runner already installed at $repo"
  else
    if [[ ! -d "$repo/.git" ]]; then
      echo "Cloning hunyuanvideo-1.5-mlx..."
      git clone --depth 1 https://github.com/fredriklindstrom/hunyuanvideo-1.5-mlx "$repo"
    fi
    [[ -x "$venv/bin/python" ]] || "$PYTHON" -m venv "$venv"
    "$venv/bin/pip" install -r "$repo/requirements.txt"
  fi
}

[[ "$which" == wan || "$which" == all ]] && install_wan
[[ "$which" == hunyuan || "$which" == all ]] && install_hunyuan

if [[ ! -f "$SETTINGS" ]]; then
  echo "Settings file not found: $SETTINGS" >&2
  echo "Launch Metis H3 Studio once, then rerun this script or choose the paths in the app." >&2
  exit 0
fi
python3 - "$SETTINGS" "$ROOT" <<'PY'
import json, os, sys
settings, root = sys.argv[1], sys.argv[2]
home = os.path.expanduser('~')
d = json.load(open(settings))
d.setdefault('wan', {})
d['wan']['engine'] = os.path.join(root, 'wan22', '.venv', 'bin', 'python')
d.setdefault('wan', {})['model'] = os.path.join(home, '.metis-h3-studio', 'models', 'wan22')
d.setdefault('hunyuan', {})
d['hunyuan']['engine'] = os.path.join(root, 'hunyuan', '.venv', 'bin', 'python')
d['hunyuan']['runner'] = os.path.join(root, 'hunyuan', 'generate.py')
d['hunyuan']['model'] = os.path.join(home, '.metis-h3-studio', 'models', 'hunyuan')
with open(settings, 'w') as f:
    json.dump(d, f, ensure_ascii=False, indent=2)
    f.write('\n')
print('Updated runner paths in', settings)
PY
echo "Runners ready. Restart Metis H3 Studio if it is open; models still need downloading from the Wan 2.2 / HunyuanVideo pages."
