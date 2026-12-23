#!/usr/bin/env bash
# check text.sh — standalone shell form of ../../../specs/run/wf/atomic/check.text.yaml.
# Check the lines of a text: one contains or matches, or exactly N do
# 1 step(s).
# Required (export as environment variables): FILE
# Optional (--flag, or environment variable): --workflow, --workload,
# --contains, --matches, --line-count, --output, --retry-timeout,
# --retry-sleep, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${FILE:?required — set the FILE environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
CONTAINS="${CONTAINS:-}"
MATCHES="${MATCHES:-}"
LINE_COUNT="${LINE_COUNT:-}"
OUTPUT="${OUTPUT:-text}"
RETRY_TIMEOUT="${RETRY_TIMEOUT:-}"
RETRY_SLEEP="${RETRY_SLEEP:-1s}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --contains) CONTAINS="$2"; shift 2 ;;
    --matches) MATCHES="$2"; shift 2 ;;
    --line-count) LINE_COUNT="$2"; shift 2 ;;
    --output) OUTPUT="$2"; shift 2 ;;
    --retry-timeout) RETRY_TIMEOUT="$2"; shift 2 ;;
    --retry-sleep) RETRY_SLEEP="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: text"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util check text --file "${FILE}" --contains "${CONTAINS}" --matches "${MATCHES}" --count "${LINE_COUNT}" --output "${OUTPUT}" --retry-timeout "${RETRY_TIMEOUT}" --retry-sleep "${RETRY_SLEEP}"

log "check text complete."
