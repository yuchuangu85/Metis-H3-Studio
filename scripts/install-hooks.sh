#!/bin/bash
set -euo pipefail

case "${1-}" in
    ''|--uninstall) ;;
    *) echo 'Usage: scripts/install-hooks.sh [--uninstall]' >&2; exit 2 ;;
esac
if (( $# > 1 )); then exit 2; fi

cd "$(dirname "$0")/.."
root=$(git rev-parse --show-toplevel)
[[ "$root" -ef . ]] || { echo 'Run from a Git checkout of this project.' >&2; exit 1; }

if [[ ${1-} == --uninstall ]]; then
    if [[ $(git config --local --get-all core.hooksPath) == .githooks ]]; then
        git config --local --unset core.hooksPath
    fi
    exit 0
fi

[[ -x .githooks/pre-commit && -f .githooks/pre-commit ]] || {
    echo 'Missing executable .githooks/pre-commit' >&2; exit 1;
}
if configured=$(git config --get-all core.hooksPath); then
    [[ $configured == .githooks ]] && exit 0
    echo 'Refusing to override custom core.hooksPath.' >&2
    exit 1
fi
hooks=$(git rev-parse --git-path hooks)
for hook in "$hooks"/*; do
    [[ $hook == *.sample || ! -f $hook || ! -x $hook ]] && continue
    echo "Refusing to disable existing hook: $hook" >&2
    exit 1
done

git config --local core.hooksPath .githooks
