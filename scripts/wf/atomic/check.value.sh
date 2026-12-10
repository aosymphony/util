#!/usr/bin/env bash
# check value.sh — standalone shell form of ../../../specs/run/wf/atomic/check.value.yaml.
# Check a value: equal to, other than, above or below, empty or not
# 1 step(s).
# Required (export as environment variables): VALUE
# Optional (--flag, or environment variable): --workflow, --workload,
# --eq, --ne, --gt, --ge, --lt, --le, --empty, --output, --time-limit,
# --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${VALUE:?required — set the VALUE environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
EQ="${EQ:-}"
NE="${NE:-}"
GT="${GT:-}"
GE="${GE:-}"
LT="${LT:-}"
LE="${LE:-}"
EMPTY="${EMPTY:-}"
OUTPUT="${OUTPUT:-text}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --eq) EQ="$2"; shift 2 ;;
    --ne) NE="$2"; shift 2 ;;
    --gt) GT="$2"; shift 2 ;;
    --ge) GE="$2"; shift 2 ;;
    --lt) LT="$2"; shift 2 ;;
    --le) LE="$2"; shift 2 ;;
    --empty) EMPTY="$2"; shift 2 ;;
    --output) OUTPUT="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: value"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util check value --value "${VALUE}" --eq "${EQ}" --ne "${NE}" --gt "${GT}" --ge "${GE}" --lt "${LT}" --le "${LE}" --empty "${EMPTY}" --output "${OUTPUT}"

log "check value complete."
