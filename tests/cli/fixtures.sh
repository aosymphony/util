#!/usr/bin/env bash
# fixtures — thin launcher: the scenario IS wf/fixtures.yaml (fixture, subject and
# assertions are all steps there). ao-util tests ITSELF here — the
# same lib.sh sandbox every other suite uses links this repo's own
# aoctl-util and bin/ commands onto the case PATH.
. "${AO_UTIL_LIB:-$(dirname "${BASH_SOURCE[0]}")/../../../ao-util/scripts/lib.sh}"

export WORK="${WORK:-$CASE_TMP/work}"       # built fixtures
export SCRATCH="${SCRATCH:-$CASE_TMP}"      # crafted docs, captured errors
export AO_WF="${AO_WF:-wfty}"                # the engine — wfty | wfen, parametrized

mkdir -p "$WORK"
aoctl "${AO_WF}" run --file "$_yaml_path"
