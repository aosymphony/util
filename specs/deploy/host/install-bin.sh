#!/usr/bin/env bash
# util's binary surface is the cargo CLI alone: aoex-util, installed by the
# shared driver. Everything util offers is `aoex util …` (user-ruled
# 2026-11-14) — the scenarios' fixture builders (`aoex util testdata source
# | chain | policy`), the stand-ins for external programs (`aoex util
# prvd-snap | prvd-sbatch`, named by a setting as a command line:
# PKMG_SBATCH_BIN='aoex util prvd-sbatch') — and the testdata generator,
# scripts/make-testdata.py, ships with the scripts step, not on PATH. util
# has no bin/ of shell commands any more; the shared driver prunes the names
# an earlier install linked (ao-make-*, ao-chain-dir, ao-prvd-*) from
# $AO_HOME/util/bin and their dispatch-plane links.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
exec "${AO_SCRIPTS:-$here/../../../../ao/deploy/host}/install-bin.sh" "$root"
