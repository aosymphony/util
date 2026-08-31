#!/usr/bin/env bash
# Reverse of util's custom install-bin: drop the shell-command dispatch
# links first; the shared driver then removes the cargo-bin link and the
# whole family bin subtree (which held the scripts).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
PREFIX="${PREFIX:-${AO_HOME:-/usr/local}}"
cd "$root"
for f in bin/*; do
    b="$(basename "$f")"
    link="$PREFIX/bin/$b"
    if [ -L "$link" ]; then
        rm -f "$link"
    fi
done
exec "${AO_SCRIPTS:-$here/../../../../ao-ao/deploy/host}/uninstall-bin.sh" "$root"
