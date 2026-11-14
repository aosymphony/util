#!/usr/bin/env bash
# testdata policy.sh — standalone shell form of ../../../specs/run/wf/atomic/testdata.policy.yaml.
# Write a minimal valid prot policy document
# 1 step(s).
# Required (export as environment variables): NAME, TARGET
# Optional (--flag, or environment variable): --workflow, --workload,
# --entry-source, --entry-target, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${NAME:?required — set the NAME environment variable}"
: "${TARGET:?required — set the TARGET environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
ENTRY_SOURCE="${ENTRY_SOURCE:-}"
ENTRY_TARGET="${ENTRY_TARGET:-}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --entry-source) ENTRY_SOURCE="$2"; shift 2 ;;
    --entry-target) ENTRY_TARGET="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: policy"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util testdata policy --entry-source "${ENTRY_SOURCE}" --entry-target "${ENTRY_TARGET}" --name "${NAME}" --target "${TARGET}"

log "testdata policy complete."
