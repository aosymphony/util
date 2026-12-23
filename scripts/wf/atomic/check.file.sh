#!/usr/bin/env bash
# check file.sh — standalone shell form of ../../../specs/run/wf/atomic/check.file.yaml.
# Check a file: it is there, its size, mode, content or SHA-256
# 1 step(s).
# Required (export as environment variables): FILE
# Optional (--flag, or environment variable): --workflow, --workload,
# --exists, --bytes, --min-bytes, --file-mode, --same-as, --sha256,
# --output, --retry-timeout, --retry-sleep, --time-limit, --memory-
# limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${FILE:?required — set the FILE environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
EXISTS="${EXISTS:-}"
BYTES="${BYTES:-}"
MIN_BYTES="${MIN_BYTES:-}"
FILE_MODE="${FILE_MODE:-}"
SAME_AS="${SAME_AS:-}"
SHA256="${SHA256:-}"
OUTPUT="${OUTPUT:-text}"
RETRY_TIMEOUT="${RETRY_TIMEOUT:-}"
RETRY_SLEEP="${RETRY_SLEEP:-1s}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --exists) EXISTS="$2"; shift 2 ;;
    --bytes) BYTES="$2"; shift 2 ;;
    --min-bytes) MIN_BYTES="$2"; shift 2 ;;
    --file-mode) FILE_MODE="$2"; shift 2 ;;
    --same-as) SAME_AS="$2"; shift 2 ;;
    --sha256) SHA256="$2"; shift 2 ;;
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

log "Step 1/1: file"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util check file --file "${FILE}" --exists "${EXISTS}" --bytes "${BYTES}" --min-bytes "${MIN_BYTES}" --file-mode "${FILE_MODE}" --same-as "${SAME_AS}" --sha256 "${SHA256}" --output "${OUTPUT}" --retry-timeout "${RETRY_TIMEOUT}" --retry-sleep "${RETRY_SLEEP}"

log "check file complete."
