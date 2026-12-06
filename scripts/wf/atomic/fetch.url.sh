#!/usr/bin/env bash
# fetch url.sh — standalone shell form of ../../../specs/run/wf/atomic/fetch.url.yaml.
# GET a URL and print the answer's body, or write it to a file
# 1 step(s).
# Required (export as environment variables): URL
# Optional (--flag, or environment variable): --workflow, --workload,
# --output-file, --expect-status, --timeout, --time-limit, --memory-
# limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${URL:?required — set the URL environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
OUTPUT_FILE="${OUTPUT_FILE:-}"
EXPECT_STATUS="${EXPECT_STATUS:-}"
TIMEOUT="${TIMEOUT:-30s}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --output-file) OUTPUT_FILE="$2"; shift 2 ;;
    --expect-status) EXPECT_STATUS="$2"; shift 2 ;;
    --timeout) TIMEOUT="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: url"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util fetch url --url "${URL}" --output-file "${OUTPUT_FILE}" --expect-status "${EXPECT_STATUS}" --timeout "${TIMEOUT}"

log "fetch url complete."
