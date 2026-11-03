#!/usr/bin/env bash
# testdata report.sh — standalone shell form of ../../../specs/run/wf/atomic/testdata.report.yaml.
# What a crawl diff must find now: the tree compared with its base (or
# a mark) — added, changed, deleted, unchanged entries — and the
# change steps applied. JSON
# 1 step(s).
# Required (export as environment variables): TARGET
# Optional (--flag, or environment variable): --workflow, --workload,
# --tree-mark
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${TARGET:?required — set the TARGET environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
TREE_MARK="${TREE_MARK:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --tree-mark) TREE_MARK="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: report"
timeout 28800 aoex util testdata report --since "${TREE_MARK}" --target "${TARGET}"

log "testdata report complete."
