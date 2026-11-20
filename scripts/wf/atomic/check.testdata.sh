#!/usr/bin/env bash
# check testdata.sh — standalone shell form of ../../../specs/run/wf/atomic/check.testdata.yaml.
# Check that a package found exactly the changes made to the tree
# 1 step(s).
# Required (export as environment variables): CHAIN, TARGET
# Optional (--flag, or environment variable): --workflow, --workload,
# --package-id, --mark, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${CHAIN:?required — set the CHAIN environment variable}"
: "${TARGET:?required — set the TARGET environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
PACKAGE_ID="${PACKAGE_ID:-}"
MARK="${MARK:-}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --package-id) PACKAGE_ID="$2"; shift 2 ;;
    --mark) MARK="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: testdata"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util check testdata --chain "${CHAIN}" --package-id "${PACKAGE_ID}" --since "${MARK}" --target "${TARGET}"

log "check testdata complete."
