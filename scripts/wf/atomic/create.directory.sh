#!/usr/bin/env bash
# create directory.sh — standalone shell form of ../../../specs/run/wf/atomic/create.directory.yaml.
# Make a directory, with the directories above it
# 1 step(s).
# Required (export as environment variables): DIRECTORY
# Optional (--flag, or environment variable): --workflow, --workload,
# --file-mode, --output, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${DIRECTORY:?required — set the DIRECTORY environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
FILE_MODE="${FILE_MODE:-}"
OUTPUT="${OUTPUT:-text}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --file-mode) FILE_MODE="$2"; shift 2 ;;
    --output) OUTPUT="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: directory"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util create directory --directory "${DIRECTORY}" --file-mode "${FILE_MODE}" --output "${OUTPUT}"

log "create directory complete."
