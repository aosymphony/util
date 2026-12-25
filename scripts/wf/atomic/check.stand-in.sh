#!/usr/bin/env bash
# check stand-in.sh — standalone shell form of ../../../specs/run/wf/atomic/check.stand-in.yaml.
# Check the calls a stand-in recorded: how many, with which words
# 1 step(s).
# Required (export as environment variables): PROGRAM_NAME,
# STAND_IN_DIR
# Optional (--flag, or environment variable): --workflow, --workload,
# --call-count, --args-contain, --output, --retry-timeout, --retry-
# sleep, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${PROGRAM_NAME:?required — set the PROGRAM_NAME environment variable}"
: "${STAND_IN_DIR:?required — set the STAND_IN_DIR environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
CALL_COUNT="${CALL_COUNT:-}"
ARGS_CONTAIN="${ARGS_CONTAIN:-}"
OUTPUT="${OUTPUT:-text}"
RETRY_TIMEOUT="${RETRY_TIMEOUT:-}"
RETRY_SLEEP="${RETRY_SLEEP:-1s}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --call-count) CALL_COUNT="$2"; shift 2 ;;
    --args-contain) ARGS_CONTAIN="$2"; shift 2 ;;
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

log "Step 1/1: stand-in"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util check stand-in --program "${PROGRAM_NAME}" --into "${STAND_IN_DIR}" --calls "${CALL_COUNT}" --args-contain "${ARGS_CONTAIN}" --output "${OUTPUT}" --retry-timeout "${RETRY_TIMEOUT}" --retry-sleep "${RETRY_SLEEP}"

log "check stand-in complete."
