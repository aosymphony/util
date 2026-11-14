#!/usr/bin/env bash
# assert.sh — standalone shell form of ../../../specs/run/wf/atomic/assert.yaml.
# Assert on a field of a JSON document
# 1 step(s).
# Required (export as environment variables): FILE
# Optional (--flag, or environment variable): --workflow, --workload,
# --contains, --eq, --exists, --ge, --le, --len, --ne, --json-path,
# --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${FILE:?required — set the FILE environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
CONTAINS="${CONTAINS:-}"
EQ="${EQ:-}"
EXISTS="${EXISTS:-}"
GE="${GE:-}"
LE="${LE:-}"
LEN="${LEN:-}"
NE="${NE:-}"
JSON_PATH="${JSON_PATH:-}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --contains) CONTAINS="$2"; shift 2 ;;
    --eq) EQ="$2"; shift 2 ;;
    --exists) EXISTS="$2"; shift 2 ;;
    --ge) GE="$2"; shift 2 ;;
    --le) LE="$2"; shift 2 ;;
    --len) LEN="$2"; shift 2 ;;
    --ne) NE="$2"; shift 2 ;;
    --json-path) JSON_PATH="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: assert"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util assert --contains "${CONTAINS}" --eq "${EQ}" --exists "${EXISTS}" --file "${FILE}" --ge "${GE}" --le "${LE}" --len "${LEN}" --ne "${NE}" --path "${JSON_PATH}"

log "assert complete."
