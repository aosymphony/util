#!/usr/bin/env bash
# sandbox-guard's fourth probe: source the core and say the AO_HOME and the
# AO_DATA the case got, and its sandbox — the scenario judges them.
. "$1"
echo "AO_HOME=$AO_HOME"
echo "AO_DATA=$AO_DATA"
echo "CASE_TMP=$CASE_TMP"
