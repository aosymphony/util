#!/usr/bin/env bash
# write file.sh — standalone shell form of ../../../specs/run/wf/atomic/write.file.yaml.
# Write a file from a text or from another file
# 1 step(s).
# Required (export as environment variables): FILE
# Optional (--flag, or environment variable): --workflow, --workload,
# --file-text, --content-from, --append, --file-mode, --output,
# --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${FILE:?required — set the FILE environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
FILE_TEXT="${FILE_TEXT:-}"
CONTENT_FROM="${CONTENT_FROM:-}"
APPEND="${APPEND:-false}"
FILE_MODE="${FILE_MODE:-}"
OUTPUT="${OUTPUT:-text}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --file-text) FILE_TEXT="$2"; shift 2 ;;
    --content-from) CONTENT_FROM="$2"; shift 2 ;;
    --append) APPEND="$2"; shift 2 ;;
    --file-mode) FILE_MODE="$2"; shift 2 ;;
    --output) OUTPUT="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: file"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util write file --file "${FILE}" --text "${FILE_TEXT}" --from "${CONTENT_FROM}" --append "${APPEND}" --file-mode "${FILE_MODE}" --output "${OUTPUT}"

log "write file complete."
