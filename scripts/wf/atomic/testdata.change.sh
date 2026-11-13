#!/usr/bin/env bash
# testdata change.sh — standalone shell form of ../../../specs/run/wf/atomic/testdata.change.yaml.
# Apply one recorded change step of a delta to the tree
# 1 step(s).
# Required (export as environment variables): DATA_STEP, TARGET
# Optional (--flag, or environment variable): --workflow, --workload,
# --round
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${DATA_STEP:?required — set the DATA_STEP environment variable}"
: "${TARGET:?required — set the TARGET environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
ROUND="${ROUND:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --round) ROUND="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: change"
aoex util testdata change --round "${ROUND}" --data-step "${DATA_STEP}" --target "${TARGET}"

log "testdata change complete."
