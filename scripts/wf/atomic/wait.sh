#!/usr/bin/env bash
# wait.sh — standalone shell form of ../../../specs/run/wf/atomic/wait.yaml.
# Wait until a file is there, a port takes a connection or a URL
# answers
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --file, --port, --host, --url, --timeout, --output, --time-limit,
# --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
FILE="${FILE:-}"
PORT="${PORT:-}"
HOST="${HOST:-127.0.0.1}"
URL="${URL:-}"
TIMEOUT="${TIMEOUT:-60s}"
OUTPUT="${OUTPUT:-text}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --file) FILE="$2"; shift 2 ;;
    --port) PORT="$2"; shift 2 ;;
    --host) HOST="$2"; shift 2 ;;
    --url) URL="$2"; shift 2 ;;
    --timeout) TIMEOUT="$2"; shift 2 ;;
    --output) OUTPUT="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: wait"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util wait --file "${FILE}" --port "${PORT}" --host "${HOST}" --url "${URL}" --timeout "${TIMEOUT}" --output "${OUTPUT}"

log "wait complete."
