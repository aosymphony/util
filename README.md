# ao-util — shared utility commands

Utilities that are **commands**, so the same piece of behaviour can be used
from three places that could not share it before:

* a **workflow step** (`command: ao-make-source "${SOURCE}"`),
* a **shell script** in any repo,
* an operator's terminal.

Two forms live here:

* **`bin/`** — dependency-free shell commands (`ao-make-source`,
  `ao-keygen`, …), callable by NAME on PATH;
* **`aoctl-util`** — the family's Rust CLI (`aoctl util <verb>`), for
  utility verbs that need more than shell: today `assert` (field
  assertions on a JSON document). Utility verbs are not test-only — an
  assertion is as at home in a verify step or any workflow as in a
  scenario.

> **Tooling** (shared shell utilities) · surfaces: **scripts** (`sh/lib.sh`)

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
(`ao-util/sh/lib.sh`) does this automatically, alongside the built `aoctl-*`
plugins.
