#!/bin/bash
# Shared validation entry point; never installs hooks, downloads models or packages.
set -euo pipefail
cd "$(dirname "$0")/.."
exec python3 -B scripts/governance.py "$@"
