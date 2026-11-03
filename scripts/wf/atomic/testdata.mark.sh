#!/usr/bin/env bash
# testdata mark.sh — standalone shell form of ../../../specs/run/wf/atomic/testdata.mark.yaml.
# Remember the tree as it is now under a name: `report --since NAME`
# and `check --since NAME` compare with it instead of the base
# 1 step(s).
# Required (export as environment variables): TREE_MARK, TARGET
# Optional (--flag, or environment variable): --workflow, --workload
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${TREE_MARK:?required — set the TREE_MARK environment variable}"
: "${TARGET:?required — set the TARGET environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: mark"
timeout 28800 aoex util testdata mark --name "${TREE_MARK}" --target "${TARGET}"

log "testdata mark complete."
