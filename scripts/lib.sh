# Shared shell-test library — the fleet core, sourced by each case
# DIRECTLY: `. "${AO_UTIL_LIB:-$_script_dir/../../../util/scripts/lib.sh}"`.
# It lives in ao-util because it is UTILITY plumbing (sandbox, PATH,
# helpers) usable by any scenario in any repo, not test-substrate logic;
# the table-driven runner lives in ao-ao/scripts/run.
# No per-repo head is needed — family, repo, fleet root and the plugin
# under test are inferred below (a repo that still has a lib.sh head
# setting them first wins; AO_TEST_PLUGINS remains the "name=relpath …"
# escape hatch for a binary not named `aoex-<family>`).
#
# Cases are SELF-CONTAINED: a parameter block (the card's variables),
# command lines in operator syntax `aoex <family> <verb> …`, plain
# outcome checks; AO_WF defined explicitly in every case.
# Exit 0 = pass, non-zero = fail, 77 = skip.

set -euo pipefail

skip() { echo "SKIP: $*" >&2; exit 77; }
fail() { echo "FAIL: $*" >&2; exit 1; }

# ── Self-inference: no per-repo family head needed ───────────────────
# A case sources this core DIRECTLY (via AO_UTIL_LIB or the fleet-relative
# path). Everything the old per-repo lib.sh head declared is derivable:
#   _fleet  — the directory this file's checkout stands in: op/ of the
#             layout (ao/docs/md/open-closed-split-layout.md §2), so
#             `$_fleet/<x>` is an open sibling; a flat fleet's root;
#   _fleet_root — the fleet root above op/ cl/ internal/ (`_fleet_checkout <x>`
#             finds any family's checkout there);
#   _repo   — the sourcing case lives at <repo>/tests/cli/<case>.sh;
#   family  — the repo directory is <family> (an older ao-<family> alike);
#   the bin — <repo>/target/debug/aoex-<family>, built from cli/ if absent.
# A head that still sets these first wins (ao-prot keeps its head for now).
#
# BASH_SOURCE is bash's call stack of source FILES: from in here,
# BASH_SOURCE[0] is this lib and BASH_SOURCE[1] is the file that sourced
# it — the case script (correct even while sourced, unlike $0). Named
# ONCE for every case:
#   _script_path — the case script, as invoked
#   _script_dir  — its directory, absolutized (the sandbox cds away)
#   _script_name — the scenario name (the file name minus .sh)
#   _wf_dir      — the scenario workflows beside it (_script_dir/wf)
#   _yaml_path   — THE scenario workflow: _wf_dir/_script_name.yaml
# (With a family head in between, these describe the HEAD — converted
# launchers source this core directly, so they describe the launcher.)
_script_path="${BASH_SOURCE[1]:?lib.sh must be sourced by a case script}"
_script_dir="$(cd "$(dirname "$_script_path")" && pwd)"
_script_name="$(basename "$_script_path" .sh)"
_wf_dir="$_script_dir/wf"
_yaml_path="$_wf_dir/$_script_name.yaml"
# TWO LAYOUTS, one library — this file's own location decides:
#   CHECKOUT   <fleet>/util/scripts/lib.sh — binaries come from the
#              repos' target/ trees, built on miss;
#   INSTALLED  <AO_HOME>/util/sh/lib.sh (install-sh.sh; the launchers'
#              fallback is bound there by install-tests.sh) — every
#              runnable lives on the dispatch plane <AO_HOME>/bin,
#              nothing is ever built. _repo then names the FAMILY
#              SUBTREE (<AO_HOME>/<family>), which mirrors the repo for
#              everything a scenario references (tests/ specs/ scripts/).
_lib_home="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# a checkout is a git work tree with its Cargo manifest — both the checkout
# and the installed subtree are named `util`, so the name cannot tell them apart
if [ -e "$_lib_home/.git" ] || [ -f "$_lib_home/Cargo.toml" ]; then
  _installed=0
else
  _installed=1; _ao_home="$(cd "$_lib_home/.." && pwd)"
fi
_fleet="${_fleet:-$(cd "$_lib_home/.." && pwd)}"
# the fleet root: op/ (cl/, internal/) stands for the directory above it
_fleet_root="$_fleet"
case "$(basename "$_fleet")" in op|cl|internal|in) [ -d "$(dirname "$_fleet")/op" ] && _fleet_root="$(dirname "$_fleet")" ;; esac
# a family's checkout: op/<x>, cl/<x>, internal/<x> (REPOS.toml `dir`), or <x> in a flat fleet
_fleet_checkout() {
  local s
  for s in op cl internal in; do [ -d "$_fleet_root/$s/$1" ] && { printf '%s' "$_fleet_root/$s/$1"; return; }; done
  printf '%s' "$_fleet_root/$1"
}
_repo="${_repo:-$(cd "$_script_dir/../.." && pwd)}"
if [ "$_installed" = 1 ]; then
  # the installed subtree is named for its family (`pkgm`)
  _repo_base="$(basename "$_repo")"
  AO_TEST_FAMILY="${AO_TEST_FAMILY:-${_repo_base#ao-}}"
  AO_TEST_BIN="${AO_TEST_BIN:-$_ao_home/bin/aoex-$AO_TEST_FAMILY}"
else
  # the checkout is named for its family (`pkgm`; an older `ao-pkgm` alike)
  _repo_base="$(basename "$_repo")"
  AO_TEST_FAMILY="${AO_TEST_FAMILY:-${_repo_base#ao-}}"
  if [ -z "${AO_TEST_BIN:-}" ]; then
    AO_TEST_BIN="${CARGO_TARGET_DIR:-$_repo/target}/debug/aoex-$AO_TEST_FAMILY"
    # `cargo build` (not test) — only build UPLIFTS the bin to debug/;
    # a package without integration tests never materializes it under
    # `cargo test`, which is exactly the state a gate run arrives in.
    # Manifest ladder: cli/ package, lib/ package (ao-util), repo root.
    # A SPLIT FAMILY (ao/docs/md/open-closed-split-layout.md §2) builds its
    # enterprise superset — the same binary name — in its closed checkout
    # cl/<x> beside op/<x>: that is the binary this host's suites test.
    if [ ! -x "$AO_TEST_BIN" ]; then
      _cl_repo=""
      case "$(basename "$(dirname "$_repo")")" in
        op) [ -f "$(dirname "$(dirname "$_repo")")/cl/$_repo_base/specs/deploy/host/repo.conf" ] \
              && _cl_repo="$(dirname "$(dirname "$_repo")")/cl/$_repo_base" ;;
      esac
      if [ -n "$_cl_repo" ]; then
        (cd "$_cl_repo" && cargo build -q -p "aoex-$AO_TEST_FAMILY-enterprise")
      else
        for _m in cli/Cargo.toml lib/Cargo.toml Cargo.toml; do
          if [ -f "$_repo/$_m" ]; then
            (cd "$_repo" && cargo build -q --manifest-path "$_m")
            break
          fi
        done
      fi
    fi
  fi
fi
export AO_TEST_FAMILY AO_TEST_BIN

# ── Sandbox ──────────────────────────────────────────────────────────
if [ -z "${CASE_TMP:-}" ]; then
  CASE_TMP="$(mktemp -d)"
  trap 'rm -rf "$CASE_TMP"' EXIT
fi
cd "$CASE_TMP"

# THE MESSAGES STAY IN THE SANDBOX (2026-09-29): a scenario's runs wrote
# into the operator's $AO_DATA/<family>/msgs — the estate's messages window
# was full of test runs (restore-plan-…) that no run table knows, so they
# had no run number. msgh's own override points the handler at a file of
# the case's; a scenario that captures its messages sets its own.
export AO_MSG_FILE="${AO_MSG_FILE:-$CASE_TMP/msgs/messages.jsonl}"
mkdir -p "$(dirname "$AO_MSG_FILE")"

# …AND SO DOES EVERY OTHER RECORD (2026-09-30): the engine's journal and
# run.json, the request queues and the GUI's run store all live under
# AO_DATA, and a scenario's runs landed in the estate's runs window as
# command-line runs (the operator's AO_DATA was the case's). The case gets
# an AO_DATA of its own, $CASE_TMP/ao-data — unless it brought one inside
# its sandbox (its yaml's `sandbox: env: AO_DATA: $CASE_TMP/data`), which
# is kept, as AO_HOME's is below; AO_TEST_REAL_AO_DATA=1 keeps the
# operator's.
_operator_ao_data="${AO_DATA:-}"
if [ "${AO_TEST_REAL_AO_DATA:-}" != 1 ]; then
  _case_real="$(cd "$CASE_TMP" && pwd -P)"
  case "${AO_DATA:-}" in
    "$_case_real"/*|"$CASE_TMP"/*) ;;
    *) export AO_DATA="$CASE_TMP/ao-data" ;;
  esac
  mkdir -p "$AO_DATA"
  unset _case_real
fi
# THE GUARD (2026-10-07, live-hit: a case that ran without this core wrote a
# schedule and a stored command into /dat/ao, which the live daemon fired
# every minute): after the sandbox, the case's AO_DATA must lie under its
# CASE_TMP and must not be the operator's — unless AO_TEST_REAL_AO_DATA=1
# asks for the real one by name. Checked, not assumed, so a later edit of
# the lines above cannot quietly reopen the leak.
ao_test_guard_data() {
  [ "${AO_TEST_REAL_AO_DATA:-}" = 1 ] && return 0
  local case_ data op
  case_="$(cd "$CASE_TMP" && pwd -P)"
  data="$(cd "${AO_DATA:-/nonexistent}" 2>/dev/null && pwd -P || echo "${AO_DATA:-}")"
  op="$(cd "${_operator_ao_data:-/nonexistent}" 2>/dev/null && pwd -P || echo "${_operator_ao_data:-}")"
  case "$data" in
    "$case_"/*) ;;
    *) echo "lib.sh: AO_DATA=${AO_DATA:-<unset>} is not under the case's sandbox $CASE_TMP — refusing (AO_TEST_REAL_AO_DATA=1 to use the real one)" >&2; exit 2 ;;
  esac
  # (an inherited AO_DATA that is ALREADY this case's sandbox — a nested
  # source within a case — is no operator's)
  case "$op" in "$case_"/*) op="" ;; esac
  if [ -n "$op" ] && [ "$data" = "$op" ]; then
    echo "lib.sh: AO_DATA is the operator's own ($op) — refusing (AO_TEST_REAL_AO_DATA=1 to use it)" >&2; exit 2
  fi
}
ao_test_guard_data
# …AND THE CONFIGURATION (AO_HOME): a case or an example that names no
# AO_HOME of its own ran with the operator's — or with none, and the
# binaries' fallback /appl/ao: an example that wrote configuration
# (`$AO_HOME/config/…`) wrote it there. In a checkout the case gets an
# AO_HOME of its own, $CASE_TMP/appl (the scenarios' convention), unless it
# brought one inside its sandbox (its yaml's `sandbox: env: AO_HOME`);
# AO_TEST_REAL_AO_HOME=1 keeps the inherited one, on purpose. The INSTALLED
# suite keeps the installation's: its binaries, cards and catalogues ARE
# $AO_HOME.
if [ "$_installed" != 1 ] && [ "${AO_TEST_REAL_AO_HOME:-}" != 1 ]; then
  _case_real="$(cd "$CASE_TMP" && pwd -P)"
  _home_real="$(cd "${AO_HOME:-/nonexistent}" 2>/dev/null && pwd -P || echo "${AO_HOME:-}")"
  case "$_home_real" in
    "$_case_real"/*|"$CASE_TMP"/*) ;;
    *) export AO_HOME="$CASE_TMP/appl" ;;
  esac
  mkdir -p "$AO_HOME/config"
  unset _case_real _home_real
fi
export AO_TEST_SANDBOX="$CASE_TMP"

# ── The operator environment: the REAL `aoex` dispatcher on PATH ────
# aoex resolves `aoex <fam> …` by exec'ing `aoex-<fam>` from PATH.
# Managed (systemd-run) card steps receive ONLY PATH — name-on-PATH is
# the one resolution that always travels.
_bin="$CASE_TMP/bin"
mkdir -p "$_bin"

if [ "$_installed" = 1 ]; then
  _aoex="$_ao_home/bin/aoex"
  [ -x "$_aoex" ] || skip "aoex dispatcher not installed"
else
  _aoex="$(_fleet_checkout aoex)/target/debug/aoex"
  # Under a gate run everything is built into the SHARED target dir
  # (CARGO_TARGET_DIR) — repo-local target/ trees may be stale or wiped.
  [ -x "$_aoex" ] || _aoex="${CARGO_TARGET_DIR:-/nonexistent}/debug/aoex"
  [ -x "$_aoex" ] || skip "aoex dispatcher not built (checkout mode: cargo build -p aoex, or run the installed suite)"
fi
ln -sf "$_aoex" "$_bin/aoex"

# A FAMILY THAT SHIPS NO EXECUTABLE has no plugin to link, and demanding
# one skipped its every scenario: `ao` provides scripts — aoex.sh and its
# verbs — so its suite exercises the driver, not a binary. The family
# says so the way the install does, through CLI_CRATE in repo.conf: no
# crate, no binary, nothing to wait for. A family that DOES ship one is
# still skipped when it is not built, which is what this guard is for.
_ships_bin=yes
_conf="$_repo/specs/deploy/host/repo.conf"
[ -f "$_conf" ] && ! grep -qE '^CLI_CRATE=' "$_conf" && _ships_bin=no
if [ "$_ships_bin" = yes ]; then
  [ -x "$AO_TEST_BIN" ] || skip "aoex-$AO_TEST_FAMILY not built"
  ln -sf "$AO_TEST_BIN" "$_bin/aoex-$AO_TEST_FAMILY"
fi

# Every sibling executable the fleet has built, DISCOVERED — not
# enumerated: the aoex-* plugins AND the plain ao-* binaries (ao-wlen,
# …), all callable by NAME, which is the one resolution that travels
# into managed steps. A hand-kept list meant that adding a binary
# required editing this file; discovery keeps the sandbox honest — what
# a scenario can invoke is exactly what the checkout has built.
# The shared gate target (when set) is globbed LAST so its just-built
# binaries win over any stale repo-local ones via ln -sf.
# INSTALLED, the dispatch plane <AO_HOME>/bin IS that discovery — the
# plugins and the plain ao-* binaries are linked there by their installs;
# one glob covers everything.
if [ "$_installed" = 1 ]; then
  _plugin_globs=("$_ao_home"/bin/aoex-* "$_ao_home"/bin/ao-*)
else
  _plugin_globs=("$_fleet_root"/{op,cl,internal,in}/*/target/debug/aoex-* "$_fleet_root"/{op,cl,internal,in}/*/target/debug/ao-*
                 "$_fleet_root"/*/target/debug/aoex-* "$_fleet_root"/*/target/debug/ao-*
                 ${CARGO_TARGET_DIR:+"$CARGO_TARGET_DIR"/debug/aoex-* "$CARGO_TARGET_DIR"/debug/ao-*})
fi
for _p in "${_plugin_globs[@]}"; do
  case "$_p" in *.d) continue ;; esac
  [ -f "$_p" ] && [ -x "$_p" ] || continue
  ln -sf "$_p" "$_bin/$(basename "$_p")"
done

# (util/bin's shell commands are gone — user-ruled 2026-11-14, everything
# is `aoex <family> …`: the fixture builders are `aoex util testdata source
# | chain | policy`, the stand-ins for external programs `aoex util
# prvd-snap | prvd-sbatch`, which a setting names as a command line —
# PKGM_SBATCH_BIN='aoex util prvd-sbatch'.)

# Legacy escape hatch: an explicit "name=relpath" pair still wins, for a
# binary whose file name is not `aoex-<family>`.
#
# A SHARED TARGET DIR IS TRIED FIRST (2026-09-25). The pair names a PER-REPO
# path (`wfen/target/debug/wfen-daemon`), but a fleet build puts every
# binary in ONE `$CARGO_TARGET_DIR` and the per-repo `target/` may not exist at
# all — `build-all.sh` exports the shared dir, and reclaiming disk deletes the
# per-repo ones. The declared path is still honoured; the shared dir is simply
# looked at first, which is where a gate run's binaries actually are.
#
# AND A MISSING ONE IS NAMED. This used to be `|| true`: a pair whose binary
# was absent was skipped in silence, so the scenario ran with the name not on
# PATH and failed much later as something else entirely — a GUI daemon's
# readiness probe timing out after 30s, which reads like a broken daemon rather
# than a binary that was never there. A skipped plugin says so on stderr.
for _pair in ${AO_TEST_PLUGINS:-}; do
  _name="${_pair%%=*}"
  _rel="${_pair#*=}"
  _shared="${CARGO_TARGET_DIR:-}"
  _src=""
  if [ -n "$_shared" ] && [ -x "$_shared/debug/$(basename "$_rel")" ]; then
    _src="$_shared/debug/$(basename "$_rel")"
  elif [ -x "$(_fleet_checkout "${_rel%%/*}")/${_rel#*/}" ]; then   # `<x>/…` names the checkout of <x>
    _src="$(_fleet_checkout "${_rel%%/*}")/${_rel#*/}"
  elif [ -x "$_fleet/$_rel" ]; then
    _src="$_fleet/$_rel"
  elif [ -x "$_fleet/${_rel#ao-}" ]; then          # a path naming the checkout `ao-<x>/…`: it is <x>/…
    _src="$_fleet/${_rel#ao-}"
  fi
  if [ -n "$_src" ]; then
    ln -sf "$_src" "$_bin/$_name"
  else
    echo "lib.sh: plugin not built: $_name (looked in \${CARGO_TARGET_DIR}/debug and $_rel) — a scenario naming it will not find it" >&2
  fi
done

export PATH="$_bin:$PATH"
# The dispatcher (`aoex <family>`) looks in $AO_PLUGIN_DIR, then AO_HOME/bin,
# then next to itself, then $PATH — so on a host with an install (AO_HOME
# set) the sandbox's PATH never won and every scenario ran the INSTALLED
# binaries (found 2026-09-11: a repo-only flag "unexpected" in the suite).
# Name the sandbox bin dir as the plugin dir: the checkout's binaries win
# in the repo case; installed, the dispatch plane is the sandbox anyway.
export AO_PLUGIN_DIR="$_bin"

# Cases declare the sibling plugins their scenario invokes:
#   require_plugins wfen frze snap disc emit
require_plugins() {
  local p
  for p in "$@"; do
    [ -x "$_bin/aoex-$p" ] || skip "sibling plugin aoex-$p not built"
  done
}

# Cases declare the plain COMMANDS their scenario invokes by name — a
# sibling binary that is not an `aoex-<family>` plugin (ao-wlen, …) or
# a shell command the fixture needs:
#   require_commands ao-wlen
# Same contract as require_plugins: absent = SKIP (77), never a failure.
# An installed estate is a legitimate subset — a family that carries
# only ONE scenario's dependency should not turn the whole suite red.
require_commands() {
  local c
  for c in "$@"; do
    command -v "$c" >/dev/null 2>&1 || skip "command $c not available"
  done
}

# ── A port for a program that takes no port 0 ────────────────────────
# `aoex util acquire port` (the plugin aoex-util): free, below the kernel's
# ephemeral range, claimed so two tests never get the same one. A program
# that can listen on port 0 and say its port should do that instead.
#   hp=$(acquire_port); sp=$(acquire_port --protocol udp); set -- $(acquire_port --count 3)
acquire_port() {
  if [ -x "$_bin/aoex-util" ]; then "$_bin/aoex-util" acquire port "$@"
  elif command -v aoex-util >/dev/null 2>&1; then aoex-util acquire port "$@"
  else aoex util acquire port "$@"; fi
}

# ── JSON field access (stdlib python — no jq dependency) ─────────────
json_get() { # $1 = json file or '-', $2 = dotted path (a.b.0.c)
  python3 - "$1" "$2" <<'PY'
import json, sys
src = sys.stdin.read() if sys.argv[1] == '-' else open(sys.argv[1]).read()
v = json.loads(src)
for part in sys.argv[2].split('.'):
    v = v[int(part)] if isinstance(v, list) else v[part]
print(v if not isinstance(v, (dict, list)) else json.dumps(v))
PY
}
