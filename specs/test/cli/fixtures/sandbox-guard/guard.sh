#!/usr/bin/env bash
# sandbox-guard's third probe: source the core (it sandboxes), then point
# AO_DATA somewhere else and ask its guard — it must refuse (exit 2).
. "$1"
AO_DATA="$2"
ao_test_guard_data
echo "the guard let AO_DATA=$2 through"
