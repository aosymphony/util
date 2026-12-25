#!/usr/bin/env bash
# fetch url.sh — standalone shell form of ../../../specs/run/wf/atomic/fetch.url.yaml.
# Send one HTTP request and print the answer's body, its status or its
# headers
# 1 step(s).
# Required (export as environment variables): URL
# Optional (--flag, or environment variable): --workflow, --workload,
# --http-method, --http-header, --header-file, --http-version, --http-
# form, --follow, --http-data, --data-file, --http-query, --http-user,
# --tls-ca, --tls-cert, --tls-key, --headers-file, --http-print,
# --output-file, --expect-status, --timeout, --expect-json, --capture,
# --capture-file, --retry-timeout, --retry-sleep, --time-limit,
# --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${URL:?required — set the URL environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
HTTP_METHOD="${HTTP_METHOD:-}"
HTTP_HEADER="${HTTP_HEADER:-}"
HEADER_FILE="${HEADER_FILE:-}"
HTTP_VERSION="${HTTP_VERSION:-}"
HTTP_FORM="${HTTP_FORM:-}"
FOLLOW="${FOLLOW:-false}"
HTTP_DATA="${HTTP_DATA:-}"
DATA_FILE="${DATA_FILE:-}"
HTTP_QUERY="${HTTP_QUERY:-}"
HTTP_USER="${HTTP_USER:-}"
TLS_CA="${TLS_CA:-}"
TLS_CERT="${TLS_CERT:-}"
TLS_KEY="${TLS_KEY:-}"
HEADERS_FILE="${HEADERS_FILE:-}"
HTTP_PRINT="${HTTP_PRINT:-body}"
OUTPUT_FILE="${OUTPUT_FILE:-}"
EXPECT_STATUS="${EXPECT_STATUS:-}"
TIMEOUT="${TIMEOUT:-30s}"
EXPECT_JSON="${EXPECT_JSON:-}"
CAPTURE="${CAPTURE:-}"
CAPTURE_FILE="${CAPTURE_FILE:-}"
RETRY_TIMEOUT="${RETRY_TIMEOUT:-}"
RETRY_SLEEP="${RETRY_SLEEP:-1s}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --http-method) HTTP_METHOD="$2"; shift 2 ;;
    --http-header) HTTP_HEADER="$2"; shift 2 ;;
    --header-file) HEADER_FILE="$2"; shift 2 ;;
    --http-version) HTTP_VERSION="$2"; shift 2 ;;
    --http-form) HTTP_FORM="$2"; shift 2 ;;
    --follow) FOLLOW="$2"; shift 2 ;;
    --http-data) HTTP_DATA="$2"; shift 2 ;;
    --data-file) DATA_FILE="$2"; shift 2 ;;
    --http-query) HTTP_QUERY="$2"; shift 2 ;;
    --http-user) HTTP_USER="$2"; shift 2 ;;
    --tls-ca) TLS_CA="$2"; shift 2 ;;
    --tls-cert) TLS_CERT="$2"; shift 2 ;;
    --tls-key) TLS_KEY="$2"; shift 2 ;;
    --headers-file) HEADERS_FILE="$2"; shift 2 ;;
    --http-print) HTTP_PRINT="$2"; shift 2 ;;
    --output-file) OUTPUT_FILE="$2"; shift 2 ;;
    --expect-status) EXPECT_STATUS="$2"; shift 2 ;;
    --timeout) TIMEOUT="$2"; shift 2 ;;
    --expect-json) EXPECT_JSON="$2"; shift 2 ;;
    --capture) CAPTURE="$2"; shift 2 ;;
    --capture-file) CAPTURE_FILE="$2"; shift 2 ;;
    --retry-timeout) RETRY_TIMEOUT="$2"; shift 2 ;;
    --retry-sleep) RETRY_SLEEP="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: url"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex util fetch url --url "${URL}" --method "${HTTP_METHOD}" --header "${HTTP_HEADER}" --header-file "${HEADER_FILE}" --http-version "${HTTP_VERSION}" --form "${HTTP_FORM}" --follow "${FOLLOW}" --data "${HTTP_DATA}" --data-file "${DATA_FILE}" --query "${HTTP_QUERY}" --user "${HTTP_USER}" --tls-ca "${TLS_CA}" --tls-cert "${TLS_CERT}" --tls-key "${TLS_KEY}" --headers-file "${HEADERS_FILE}" --print "${HTTP_PRINT}" --output-file "${OUTPUT_FILE}" --expect-status "${EXPECT_STATUS}" --timeout "${TIMEOUT}" --expect-json "${EXPECT_JSON}" --capture "${CAPTURE}" --capture-file "${CAPTURE_FILE}" --retry-timeout "${RETRY_TIMEOUT}" --retry-sleep "${RETRY_SLEEP}"

log "fetch url complete."
