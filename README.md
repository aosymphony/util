# ao-util — shared utility commands

Utilities that are **commands**, so the same piece of behaviour can be used
from three places that could not share it before:

* a **workflow step** (`command: ao-make-source "${SOURCE}"`),
* a **shell script** in any repo,
* an operator's terminal.

Two forms live here:

* **`bin/`** — dependency-free commands (`ao-make-source`,
  `ao-make-testdata`, `ao-keygen`, …), callable by NAME on PATH;
  `ao-make-testdata --size 20G` writes a VOLUME tree (every file type and
  size, ≥ 200 000 small files, a manifest beside it) and `--change
  modify|add|delete|rename|attrs` / `--reset` the journalled change steps
  of a delta (the engine of `aoex util testdata` and its subcommands);
  `ao-demo-step` runs one step of a demo scenario as a run of
  its own (an operator's environment, keeping an operator's
  `AO_PLUGIN_DIR`/`AO_*_WF_DIR`; `--need-free-gb N --plus-size SIZE` or `--plus-tree DIR`
  refuses a step that would not leave N GB beside the tree it writes)
  and `ao-demo-check report` reports a scenario's runs (its checks are
  commands now: `aoex util testdata check`, `aoex pkmg verify
  --reference`, `aoex pkmg chain verify --head-from`);
* **`aoex-util`** — the family's Rust CLI (`aoex util <verb>`), for
  utility verbs that need more than shell: `assert` (field
  assertions on a JSON document) and `testdata` — the test data
  generator as a command, every layout knob a parameter (`--target`,
  `--size`, `--files`, `--mix KIND=W,…`, `--size-distribution
  small=S,medium=M,large=L`, `--small-max`, `--medium-max`, `--depth`,
  `--seed`, `--keep`, `--adopt`, `--need-free-gb`; a knob not given is the default
  layout), with its run card `specs/run/wf/base/testdata.yaml`, and
  what is done to a tree that is there as its subcommands: `change
  --step modify|add|delete|rename|attrs [--round N]` (one recorded change
  step; the five of a round own disjoint paths and journals, so they run
  in parallel), `reset`, `mark --name`, `report [--since]` and `check
  --chain [--package-id] [--since]` (the change report against the crawl
  diff a package recorded). The demos'
  layouts are parameter policies of it that the demos set (`demo-source-1`
  for the 5 GB demos, `-5`, and `demo-source-2` for their 1 GB presets,
  `-1`: prot's demo-prot-ba-re-vf and demo-prot-ba-sy-ba-re-vf, pkmg's
  demo-pkmg-pa-un-vf and demo-pkmg-pa-sy-pa-un-vf). Utility verbs are not test-only — an
  assertion is as at home in a verify step or any workflow as in a
  scenario.

> **substrate · tool** · surfaces: **scripts** (`scripts/lib.sh`)

## Why commands and not a sourced library

The fleet already had these as functions in per-repo test heads
(`make_source`, `make_chain`, …). A function is invisible outside the shell
that sourced it, so a workflow step could not call one — and scenarios ended
up inlining the same `mkdir`/`printf` sequence, which is the duplication the
single-source rule exists to prevent. An executable on PATH is callable from
anywhere, including a `managed:` step that receives only PATH.

## Contract

Every script here:

* is executable, `set -euo pipefail`, and takes its inputs as **arguments**,
  never from ambient shell state;
* prints a one-line usage and exits 2 when called wrongly, so a workflow step
  fails with a readable reason rather than a silent no-op;
* is idempotent where it sensibly can be, so a retried step is safe.

## Using them

Put `ao-util/bin` on PATH. The scenario sandbox
(`ao-util/scripts/lib.sh`) does this automatically, alongside the built `aoex-*`
plugins.

## Dependencies / Dependents

This repo (the `util` family) sits in two dependency graphs. Edge
convention in both: an edge points dependency → dependent, so
dependencies are in-neighbours and dependents out-neighbours.

**The Rust graph** — repos (families) importing each other's crates by
git tag:

- **rust-dependencies:** `ao-clap` (`command-spec`, the shared
  router/spec layer) — the one crate `aoex-util` needs; the `bin/`
  commands are dependency-free shell.
- **rust-dependents:** none — no downstream repo (family) imports a
  `util` crate; consumers call the commands on PATH instead.

One card here: `testdata` (the generator; group `prove`). The demo
example cards of other families call `aoex util testdata`. The `bin/` commands do appear inside other
repos' workflow steps by NAME (`ao-make-source …`), but those are
PATH utility calls, not family-verb edges in the graph.
