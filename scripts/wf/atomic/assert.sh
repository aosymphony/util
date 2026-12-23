#!/usr/bin/env bash
# assert.sh — standalone shell form of ../../../specs/run/wf/atomic/assert.yaml.
# Assert on a field of a JSON document
# 1 step(s).
# Required (export as environment variables): FILE
# Optional (--flag, or environment variable): --workflow, --workload,
# --json-path, --eq, --ne, --ge, --le, --contains, --len, --exists,
# --match-count, --retry-timeout, --retry-sleep, --time-limit,
# --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${FILE:?required — set the FILE environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
JSON_PATH="${JSON_PATH:-}"
EQ="${EQ:-}"
NE="${NE:-}"
GE="${GE:-}"
LE="${LE:-}"
CONTAINS="${CONTAINS:-}"
LEN="${LEN:-}"
EXISTS="${EXISTS:-}"
MATCH_COUNT="${MATCH_COUNT:-}"
RETRY_TIMEOUT="${RETRY_TIMEOUT:-}"
RETRY_SLEEP="${RETRY_SLEEP:-1s}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --json-path) JSON_PATH="$2"; shift 2 ;;
    --eq) EQ="$2"; shift 2 ;;
    --ne) NE="$2"; shift 2 ;;
    --ge) GE="$2"; shift 2 ;;
    --le) LE="$2"; shift 2 ;;
    --contains) CONTAINS="$2"; shift 2 ;;
    --len) LEN="$2"; shift 2 ;;
    --exists) EXISTS="$2"; shift 2 ;;
    --match-count) MATCH_COUNT="$2"; shift 2 ;;
    --retry-timeout) RETRY_TIMEOUT="$2"; shift 2 ;;
    --retry-sleep) RETRY_SLEEP="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: assert"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util assert --file "${FILE}" --path "${JSON_PATH}" --eq "${EQ}" --ne "${NE}" --ge "${GE}" --le "${LE}" --contains "${CONTAINS}" --len "${LEN}" --exists "${EXISTS}" --count "${MATCH_COUNT}" --retry-timeout "${RETRY_TIMEOUT}" --retry-sleep "${RETRY_SLEEP}"

log "assert complete."
