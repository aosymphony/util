#!/usr/bin/env bash
# check command.sh — standalone shell form of ../../../specs/run/wf/atomic/check.command.yaml.
# Check how an aoex command ends: its exit code, and what it prints
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --words, --exit-code, --contains, --check-on, --output, --command-
# line, --retry-timeout, --retry-sleep, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
WORDS="${WORDS:-}"
EXIT_CODE="${EXIT_CODE:-0}"
CONTAINS="${CONTAINS:-}"
CHECK_ON="${CHECK_ON:-}"
OUTPUT="${OUTPUT:-text}"
COMMAND_LINE="${COMMAND_LINE:-}"
RETRY_TIMEOUT="${RETRY_TIMEOUT:-}"
RETRY_SLEEP="${RETRY_SLEEP:-1s}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --words) WORDS="$2"; shift 2 ;;
    --exit-code) EXIT_CODE="$2"; shift 2 ;;
    --contains) CONTAINS="$2"; shift 2 ;;
    --check-on) CHECK_ON="$2"; shift 2 ;;
    --output) OUTPUT="$2"; shift 2 ;;
    --command-line) COMMAND_LINE="$2"; shift 2 ;;
    --retry-timeout) RETRY_TIMEOUT="$2"; shift 2 ;;
    --retry-sleep) RETRY_SLEEP="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: command"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util check command ${WORDS} --exit "${EXIT_CODE}" --contains "${CONTAINS}" --on "${CHECK_ON}" --output "${OUTPUT}" --command-line "${COMMAND_LINE}" --retry-timeout "${RETRY_TIMEOUT}" --retry-sleep "${RETRY_SLEEP}"

log "check command complete."
