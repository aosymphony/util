#!/usr/bin/env bash
# testdata check.sh — standalone shell form of ../../../specs/run/wf/atomic/testdata.check.yaml.
# Did the package find exactly the changes? The tree's change report
# (since its base, or `--since` a mark) against the crawl diff the
# package recorded — its added, changed and deleted counts, read from
# the chain (the package metadata pack's diff wrote them into). Exit 1
# when they differ (an `unchanged` difference is noted, not failed:
# the crawl does not carry every entry the tree holds), 2 when the
# package recorded no diff (a full, or packed before the counts were
# recorded). A JSON report
# 1 step(s).
# Required (export as environment variables): CHAIN, TARGET
# Optional (--flag, or environment variable): --workflow, --workload,
# --package-id, --tree-mark
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${CHAIN:?required — set the CHAIN environment variable}"
: "${TARGET:?required — set the TARGET environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
PACKAGE_ID="${PACKAGE_ID:-}"
TREE_MARK="${TREE_MARK:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --package-id) PACKAGE_ID="$2"; shift 2 ;;
    --tree-mark) TREE_MARK="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: check"
timeout 28800 aoex util testdata check --chain "${CHAIN}" --package-id "${PACKAGE_ID}" --since "${TREE_MARK}" --target "${TARGET}"

log "testdata check complete."
