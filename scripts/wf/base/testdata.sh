#!/usr/bin/env bash
# testdata.sh — standalone shell form of ../../../specs/run/wf/base/testdata.yaml.
# Generate a test data tree laid out by the parameters. Generate a
# test data tree whose layout the parameters define: the every-type
# tree plus a corpus of many file kinds and sizes, with a manifest
# beside it. The same parameters and seed make the same tree.
# Parameters:   TARGET - the directory the tree is written to.
# Required.   TREE_SIZE - how large: 1G, 500M, 20G.   TREE_FILES -
# about this many files in all (the small files are the rest).
# SMALL_FILES - exactly this many small files (instead of TREE_FILES).
# MIX - KIND=W,… weights multiplying a kind's default amount (0 =
# none):   an extension (csv, docx, sqlite …), a group (text source
# binary image   office archive database) or a shape (sparse empty
# hardlink symlink   names deep every-type).   SIZE_DISTRIBUTION -
# small=S,medium=M,large=L shares of the bytes.   SMALL_MAX /
# MEDIUM_MAX - the largest a small / medium file is drawn.
# TREE_DEPTH - the deep chain's levels (default 64).   TREE_SEED - the
# same seed, the same tree.   JOBS - writer processes (the tree does
# not depend on it).   TREE_KEEP - true = keep a tree these parameters
# made, else generate anew.   CLEAN - true = empty the target first.
# ADOPT - true = take the existing tree as the one these parameters
# describe (nothing generated; a tree trimmed by hand is reused).
# NEED_FREE_GB - refuse unless this many GB stay free beside the tree.
# MANIFEST - the manifest file (default <TARGET>.manifest.json).
# 1 step(s).
# Required (export as environment variables): TARGET
# Optional (--flag, or environment variable): --workflow, --workload,
# --tree-size, --tree-files, --small-files, --mix, --size-
# distribution, --small-max, --medium-max, --tree-depth, --tree-seed,
# --jobs, --tree-keep, --clean, --adopt, --need-free-gb, --manifest
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${TARGET:?required — set the TARGET environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
TREE_SIZE="${TREE_SIZE:-1G}"
TREE_FILES="${TREE_FILES:-}"
SMALL_FILES="${SMALL_FILES:-}"
MIX="${MIX:-}"
SIZE_DISTRIBUTION="${SIZE_DISTRIBUTION:-}"
SMALL_MAX="${SMALL_MAX:-}"
MEDIUM_MAX="${MEDIUM_MAX:-}"
TREE_DEPTH="${TREE_DEPTH:-}"
TREE_SEED="${TREE_SEED:-20260902}"
JOBS="${JOBS:-}"
TREE_KEEP="${TREE_KEEP:-false}"
CLEAN="${CLEAN:-false}"
ADOPT="${ADOPT:-false}"
NEED_FREE_GB="${NEED_FREE_GB:-}"
MANIFEST="${MANIFEST:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --tree-size) TREE_SIZE="$2"; shift 2 ;;
    --tree-files) TREE_FILES="$2"; shift 2 ;;
    --small-files) SMALL_FILES="$2"; shift 2 ;;
    --mix) MIX="$2"; shift 2 ;;
    --size-distribution) SIZE_DISTRIBUTION="$2"; shift 2 ;;
    --small-max) SMALL_MAX="$2"; shift 2 ;;
    --medium-max) MEDIUM_MAX="$2"; shift 2 ;;
    --tree-depth) TREE_DEPTH="$2"; shift 2 ;;
    --tree-seed) TREE_SEED="$2"; shift 2 ;;
    --jobs) JOBS="$2"; shift 2 ;;
    --tree-keep) TREE_KEEP="$2"; shift 2 ;;
    --clean) CLEAN="$2"; shift 2 ;;
    --adopt) ADOPT="$2"; shift 2 ;;
    --need-free-gb) NEED_FREE_GB="$2"; shift 2 ;;
    --manifest) MANIFEST="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: generate"
aoex util testdata --target "${TARGET}" --tree-size "${TREE_SIZE}" --tree-files "${TREE_FILES}" --small-files "${SMALL_FILES}" --mix "${MIX}" --size-distribution "${SIZE_DISTRIBUTION}" --small-max "${SMALL_MAX}" --medium-max "${MEDIUM_MAX}" --tree-depth "${TREE_DEPTH}" --tree-seed "${TREE_SEED}" --jobs "${JOBS}" --tree-keep "${TREE_KEEP}" --clean "${CLEAN}" --adopt "${ADOPT}" --need-free-gb "${NEED_FREE_GB}" --manifest "${MANIFEST}"

log "testdata complete."
