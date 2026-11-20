#!/usr/bin/env bash
# edit testdata.sh — standalone shell form of ../../../specs/run/wf/atomic/edit.testdata.yaml.
# Apply one edit step (1–10) to a scale tree
# 1 step(s).
# Required (export as environment variables): EDIT_STEP, TARGET
# Optional (--flag, or environment variable): --workflow, --workload,
# --seed, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${EDIT_STEP:?required — set the EDIT_STEP environment variable}"
: "${TARGET:?required — set the TARGET environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
SEED="${SEED:-20260902}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --seed) SEED="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: testdata"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util edit testdata --edit-step "${EDIT_STEP}" --seed "${SEED}" --target "${TARGET}"

log "edit testdata complete."
