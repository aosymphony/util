#!/usr/bin/env bash
# acquire port.sh — standalone shell form of ../../../specs/run/wf/atomic/acquire.port.yaml.
# Acquire free ports below the kernel's ephemeral range, held for a
# while
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --count, --port-protocol, --hold-secs, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
COUNT="${COUNT:-1}"
PORT_PROTOCOL="${PORT_PROTOCOL:-tcp}"
HOLD_SECS="${HOLD_SECS:-900}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --count) COUNT="$2"; shift 2 ;;
    --port-protocol) PORT_PROTOCOL="$2"; shift 2 ;;
    --hold-secs) HOLD_SECS="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: port"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util acquire port --count "${COUNT}" --protocol "${PORT_PROTOCOL}" --hold-secs "${HOLD_SECS}"

log "acquire port complete."
