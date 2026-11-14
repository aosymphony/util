#!/usr/bin/env bash
# Reverse of util's install-bin: the shared driver removes every
# dispatch-plane link into util's bin subtree and the subtree itself.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
exec "${AO_SCRIPTS:-$here/../../../../ao/deploy/host}/uninstall-bin.sh" "$root"
