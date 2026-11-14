#!/usr/bin/env bash
# prvd-snap.sh — standalone shell form of ../../../specs/run/wf/atomic/prvd-snap.yaml.
# A snapshot-provider stand-in: snapshots by copying, snapdiff by
# comparing
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --program-args, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
PROGRAM_ARGS="${PROGRAM_ARGS:-}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --program-args) PROGRAM_ARGS="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: prvd-snap"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util prvd-snap ${PROGRAM_ARGS}

log "prvd-snap complete."
