#!/usr/bin/env bash
# util's binary surface is BOTH the cargo CLI (aoex-util, via the shared
# driver) AND the dependency-free shell commands in bin/ (ao-make-*,
# ao-chain-dir, ao-prvd-sbatch, ao-prvd-snap) that the fleet's CLI scenario suites exec by
# name — installed beside it so an install host can replicate testing.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
"${AO_SCRIPTS:-$here/../../../../ao/deploy/host}/install-bin.sh" "$root"
PREFIX="${PREFIX:-${AO_HOME:-/usr/local}}"
cd "$root"
for f in bin/*; do
    b="$(basename "$f")"
    install -Dm755 "$f" "$PREFIX/util/bin/$b"
    ln -sfr "$PREFIX/util/bin/$b" "$PREFIX/bin/$b"
done
echo "installed $(ls bin | wc -l) shell commands -> $PREFIX/util/bin (linked from $PREFIX/bin)"
