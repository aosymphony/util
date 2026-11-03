#!/usr/bin/env bash
# testdata change.sh — standalone shell form of ../../../specs/run/wf/atomic/testdata.change.yaml.
# Apply ONE recorded change step of a delta to the tree
# 1 step(s).
# Required (export as environment variables): TREE_STEP, TARGET
# Optional (--flag, or environment variable): --workflow, --workload,
# --tree-round
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${TREE_STEP:?required — set the TREE_STEP environment variable}"
: "${TARGET:?required — set the TARGET environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
TREE_ROUND="${TREE_ROUND:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --tree-round) TREE_ROUND="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: change"
timeout 28800 aoex util testdata change --round "${TREE_ROUND}" --step "${TREE_STEP}" --target "${TARGET}"

log "testdata change complete."
