#!/usr/bin/env bash
# create token.sh — standalone shell form of ../../../specs/run/wf/atomic/create.token.yaml.
# Make a random token: N bytes from the system's random source
# 1 step(s).
# Required (export as environment variables): TOKEN_BYTES
# Optional (--flag, or environment variable): --workflow, --workload,
# --token-format, --output-file, --output, --time-limit, --memory-
# limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${TOKEN_BYTES:?required — set the TOKEN_BYTES environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
TOKEN_FORMAT="${TOKEN_FORMAT:-hex}"
OUTPUT_FILE="${OUTPUT_FILE:-}"
OUTPUT="${OUTPUT:-text}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --token-format) TOKEN_FORMAT="$2"; shift 2 ;;
    --output-file) OUTPUT_FILE="$2"; shift 2 ;;
    --output) OUTPUT="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: token"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util create token --bytes "${TOKEN_BYTES}" --format "${TOKEN_FORMAT}" --output-file "${OUTPUT_FILE}" --output "${OUTPUT}"

log "create token complete."
