#!/usr/bin/env bash
# check output.sh — standalone shell form of ../../../specs/run/wf/atomic/check.output.yaml.
# Check an output against a golden file: the same, or the difference
# 1 step(s).
# Required (export as environment variables): FILE, GOLDEN_FILE
# Optional (--flag, or environment variable): --workflow, --workload,
# --update-golden, --redact, --dry-run, --output, --retry-timeout,
# --retry-sleep, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${FILE:?required — set the FILE environment variable}"
: "${GOLDEN_FILE:?required — set the GOLDEN_FILE environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
UPDATE_GOLDEN="${UPDATE_GOLDEN:-false}"
REDACT="${REDACT:-}"
DRY_RUN="${DRY_RUN:-false}"
OUTPUT="${OUTPUT:-text}"
RETRY_TIMEOUT="${RETRY_TIMEOUT:-}"
RETRY_SLEEP="${RETRY_SLEEP:-1s}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --update-golden) UPDATE_GOLDEN="$2"; shift 2 ;;
    --redact) REDACT="$2"; shift 2 ;;
    --dry-run) DRY_RUN="$2"; shift 2 ;;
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

log "Step 1/1: output"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util check output --file "${FILE}" --golden "${GOLDEN_FILE}" --update "${UPDATE_GOLDEN}" --redact "${REDACT}" --dry-run "${DRY_RUN}" --output "${OUTPUT}" --retry-timeout "${RETRY_TIMEOUT}" --retry-sleep "${RETRY_SLEEP}"

log "check output complete."
