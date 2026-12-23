#!/usr/bin/env bash
# create stand-in.sh — standalone shell form of ../../../specs/run/wf/atomic/create.stand-in.yaml.
# Write a stand-in for an external program: it answers from a table
# and records its calls
# 1 step(s).
# Required (export as environment variables): PROGRAM_NAME,
# ANSWERS_FILE, STAND_IN_DIR
# Optional (--flag, or environment variable): --workflow, --workload,
# --output, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${PROGRAM_NAME:?required — set the PROGRAM_NAME environment variable}"
: "${ANSWERS_FILE:?required — set the ANSWERS_FILE environment variable}"
: "${STAND_IN_DIR:?required — set the STAND_IN_DIR environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
OUTPUT="${OUTPUT:-text}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --output) OUTPUT="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: stand-in"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util create stand-in --program "${PROGRAM_NAME}" --answers "${ANSWERS_FILE}" --into "${STAND_IN_DIR}" --output "${OUTPUT}"

log "create stand-in complete."
