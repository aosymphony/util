# util — shared utility commands

Utilities that are **commands**, so the same piece of behaviour can be used
from three places that could not share it before:

* a **workflow step** (`command: aoex util testdata source --target "${SOURCE}"`),
* a **shell script** in any repo,
* an operator's terminal.

Everything is called as `aoex util …` (every family
ships one binary, `aoex-<family>`). One form lives here:

* **`aoex-util`** — the family's Rust CLI (`aoex util <command>`): `assert`
  (field assertions on a JSON document), `acquire port` (free ports for a
  test's own listeners that cannot take port 0: below the kernel's ephemeral
  range, probed free, claimed for `--hold-secs` in `/tmp/ao-acquired-ports`
  so two tests never get the same one; `--count N`, `--protocol tcp|udp`;
  the shell library's `acquire_port` calls it) and `testdata` — the test data
  generator as a command, every layout knob a parameter (`--target`,
  `--size`, `--files`, `--mix KIND=W,…`, `--size-distribution
  small=S,medium=M,large=L`, `--small-max`, `--medium-max`, `--depth`,
  `--seed`, `--keep`, `--adopt`, `--need-free-gb`; a knob not given is the
  default layout; `--size 20GB` writes a VOLUME tree — every file type and
  size, ≥ 200 000 small files, a manifest beside it), or `--scale
  tiny|small|demo|big` for the every-type tree alone (~40–105 files, no
  manifest), with its run card `specs/run/wf/base/testdata.yaml`. What is
  done to a tree that is there names the command first: `change testdata
  --data-step modify|add|delete|rename|attrs [--round N]` (one recorded
  change step; the five of a round own disjoint paths and journals, so they
  run in parallel), `reset testdata`, `mark testdata --name`, `report
  testdata [--mark]`, `check testdata --chain [--package-id] [--mark]`
  (the change report against the crawl diff a package recorded), `edit
  testdata --edit-step N [--seed]` (one of the ten edit steps of a scale
  tree); `testdata steps` says what each edit step changes. The
  scenarios' FIXTURES are subcommands too: `source --target D` (the
  deterministic three-file tree every pack scenario starts from), `chain
  --source D --target C [--work W]` (a chain packed from it by the compiled
  `aoex pkgm pack --mode full --inline`) and `policy --target F --name N
  [--entry-source S] [--entry-target T]` (a minimal prot policy document).
  The generator behind `testdata` is `scripts/make-testdata.py` (Python),
  installed to `$AO_HOME/util/scripts` by the scripts step and run by
  `aoex-util` — no command on PATH. The demos' layouts are parameter
  policies of `testdata` that the demos set (`demo-source-1` for the 5 GB
  demos, `-5`, and `demo-source-2` for their 1 GB presets, `-1`: prot's
  demo-ba-re-vf and demo-ba-sy-ba-re-vf, pkgm's demo-pkgm-pa-un-vf and
  demo-pkgm-pa-sy-pa-un-vf); a demo step is the family command itself,
  which the workflow engine records as a CHILD RUN of the demo's run, and
  the report is `aoex wfen report history RUN_ID` (the checks: `aoex util
  check testdata`, `aoex pkgm verify --reference`, `aoex pkgm check chain
  --head-from`); a chain's directory on disk is `aoex pkgm locate chain`; a
  signing key is `aoex pkgm keygen`. Utility commands are not test-only — an
  assertion is as at home in a verify step or any workflow as in a
  scenario.
  The STAND-INS for external programs are commands too: `aoex util
  prvd-snap …` (a snapshot provider: create · supports-snapdiff · snapdiff ·
  release, by copying; its store is AO_PRVD_SNAP_STORE) and `aoex util
  prvd-sbatch …` (Slurm's submit, running the batch scripts locally) —
  their arguments are the external program's own, and they behave, print
  and exit as the ao-prvd-* scripts did (their text is compiled into
  aoex-util and run by /bin/sh). A setting that selects an external
  program takes a COMMAND LINE, so it names the stand-in as a command:
  `PKGM_SBATCH_BIN='aoex util prvd-sbatch'` (pkct's `--workload slurm`),
  `AOEX_SNAP_BIN='aoex util prvd-snap'` (frze's snapshot mechanism). util
  ships no shell commands (no `bin/`).

> **utility** — used directly by a person, needed by no other family to run, not sold on its own · surfaces: **CLI** (`aoex util`), **scripts** (`scripts/lib.sh`)

## The file, check, wait and fetch commands

A demo, an example and a test contain only aoex commands.
These commands are what they use where a shell line used `echo >`, `cp`, `rm`, `mkdir`, `cat`, `grep`, `test`, `cmp`, `sha256sum`, a `sleep` loop or `curl`.

| command | what it does | replaces |
|---|---|---|
| `aoex util write file --file F (--text T \| --from F2) [--append true] [--file-mode M]` | writes the text (a newline added at its end) or another file's content (`-` = the pipe); neither = an empty file; the directories above F are made | `echo T > F`, `printf … >> F`, `cat > F`, `touch F`, `chmod` |
| `aoex util copy file --source S --target T` | copies one file to a name, or into a directory that is there; the mode is kept | `cp S T` |
| `aoex util remove file --file F [--dry-run true]` | removes one file or link; one that is not there is no error; a directory is refused | `rm F`, `rm -f F` |
| `aoex util create directory --directory D [--file-mode M]` | makes the directory with the directories above it; one that is there is no error | `mkdir -p D` |
| `aoex util show file --file F [--lines N \| --tail N]` | prints the file, its first N or its last N lines | `cat F`, `head -n N F`, `tail -n N F` |
| `aoex util check text --file F (--contains S \| --matches RE) [--count N]` | a line contains the text or matches the expression; `--count N`: exactly N lines do (0 = none); `--count` alone: the text has N lines; `-` = the pipe | `grep -q`, `grep -c`, `! grep -q`, `wc -l` |
| `aoex util check file --file F (--exists [true\|false] \| --bytes N \| --min-bytes N \| --file-mode M \| --same-as F2 \| --sha256 H)` | every check named holds: it is there (a file, a directory, a link) or not, its size, its mode, another file's content, its digest | `test -e \| -f \| -d \| -s`, `stat`, `cmp`, `sha256sum` |
| `aoex util check command [--exit N] [--contains T] [--on ssh:HOST \| container:NAME \| pod:NAMESPACE/NAME] -- aoex …` | runs the aoex command here, or with `--on` on another host, in a container or in a pod, and compares its exit code (0 unless named) and what it printed; a place that is not reached is exit 2, not a failed check; a card passes the command as `--command-line "aoex …"` | `rc=0; aoex … \|\| rc=$?; test "$rc" -eq N`, `! aoex …` |
| `aoex util wait (--file F \| --port P [--host H] \| --url U) [--timeout S]` | ends the moment the file is there, the port takes a connection or the URL answers below status 400; looks every 100 ms; 60s unless named | `sleep N`, `until test -s F; do sleep 0.1; done` |
| `aoex util fetch url --url U [--method M] [--header 'K: V'…] [--header-file F…] [--data T \| --data-file F \| --form K=V…] [--query K=V…] [--user U:P] [--tls-ca F] [--tls-cert F] [--tls-key F] [--http-version 1.1\|2] [--follow true] [--headers-file F] [--print body\|status\|headers\|none] [--output-file F] [--expect-status N] [--timeout S]` | one request (GET; POST where a body is given), the body on stdout or in F, or what `--print` names; http:// with its own client, https:// through `curl` (headers and the user in a 0600 config file, never on its command line); `--print status` with no `--expect-status` ends 0 on any status | `curl -sf U`, `curl -o F U`, `curl -X M -H … -d …`, `curl -G --data-urlencode`, `curl -u`, `curl -D F`, `curl -L`, `curl -s -o /dev/null -w '%{http_code}'` |
| `aoex util check value --value V (--eq X \| --ne X \| --gt N \| --ge N \| --lt N \| --le N \| --empty true\|false)` | every check named holds; `--eq`/`--ne` compare integers as numbers, else as text; the order checks compare numbers | `test "$a" = b`, `[ "$rc" -ne 0 ]`, `[ -n "$x" ]`, `[ -z "$x" ]` |
| `aoex util copy directory --source A --target B` | copies a tree with modes, times and links as links; B not there = the copy, B a directory = the copy goes into it as B/A | `cp -r A B`, `cp -a A B` |
| `aoex util delete directory --directory D [--dry-run true]` | removes the tree (a file or link given: it); not there is no error; `/`, an empty value and the home directory are refused | `rm -rf D` |
| `aoex util create token --bytes N [--format hex\|base64\|base64url] [--output-file F]` | N random bytes from the system's source, printed or written to F (mode 0600) | `openssl rand -hex N`, `openssl rand -base64 N` |
| `aoex util check output --file F --golden G [--update true] [--redact RE=TOKEN…] [--dry-run]` | the output (`-` = the pipe) is the golden file's text, line for line; `[..]` in a golden line = any text, a line `...` = any number of lines; `--redact` replaces what changes from run to run first; `--update true` (or `AO_GOLDEN_UPDATE=1`) writes G where it differs or is missing, a matching G is kept; a difference is shown as a line diff | trycmd / snapbox snapshots, `diff -u expected actual` |
| `aoex util create stand-in --program NAME --answers F --into DIR` | writes DIR/NAME, a stand-in for an external program that answers from the JSON table F (`[{"args": RE, "stdout": T, "stderr": T, "exit": N}]`, the first matching entry; none: exit 127) and records every call | a script named `ssh` first on PATH, ShellSpec `Mock`, bats stubs |
| `aoex util check stand-in --program NAME --into DIR [--calls N] [--args-contain T]` | the stand-in was called (exactly N times; with `--args-contain` only the calls whose words contain T) | `grep -c` on a hand-made call log |

Every one prints one line that says what it did (`show file` and `fetch url` print the content); `--output json` gives the same as one JSON object.
The exit codes are the same for all of them.

| exit | meaning |
|---|---|
| 0 | done; a check: it holds; `wait`: the condition holds |
| 1 | not done; a check: it does not hold, and `<command> failed: <what>: expected … found …` on stderr says what differed; `wait`: the timeout passed; a file that cannot be read or written |
| 2 | the call is wrong: a parameter missing, two that exclude each other, no check named, a command that is no aoex command |

`check command` runs aoex commands only: a scenario stays a list of aoex commands.
Every check — `check text`, `check file`, `check command`, `check output`, `check stand-in`, `assert` and `fetch url` — takes `--retry-timeout S [--retry-sleep S]`: it is tried again (every second unless named) until it holds or the time is up, and then the last finding is reported with the number of tries; what is piped in is read once and is refused with a retry.
`assert --path` takes a JSONPath subset beside the dotted path: `[*]` and `*` select every element, `[N]` one, `[?(@.state=='ok')]` (also `!=`, `[?(@.note)]`) the elements whose field is the value; every comparison holds for each selected field, and `--count N` wants exactly N of them.
`fetch url --expect-json PATH=VALUE` checks a field of the answer's JSON body (exit 1 naming it), `--capture NAME=PATH --capture-file F` writes `NAME=value` lines for the next step.
`remove file`, `delete directory` and `check output --update` have their own dry run; `create stand-in`, `write file`, `copy file`, `copy directory`, `create directory`, `create token` and `fetch url` are previewed by the router's `--dry-run`; the checks, `show file` and `wait` are reads and run under a dry run.
Their scenarios are `file-verbs`, `check-verbs`, `wait-fetch`, `tree-value-token`, `fetch-requests`, `assert`, `golden`, `retry` and `stand-in` (`specs/test/cli/wf`).

## Why commands and not a sourced library

The fleet already had these as functions in per-repo test heads
(`make_source`, `make_chain`, …). A function is invisible outside the shell
that sourced it, so a workflow step could not call one — and scenarios ended
up inlining the same `mkdir`/`printf` sequence, which is the duplication the
single-source rule exists to prevent. A command (`aoex util …`) is callable
from anywhere, including a `managed:` step that receives only PATH.

## Contract

Every command here:

* takes its inputs as **flags** (an empty value is "not given", as a card
  passes every flag), never from ambient shell state;
* says what is wrong and exits 2 when called wrongly, so a workflow step
  fails with a readable reason rather than a silent no-op;
* is idempotent where it sensibly can be, so a retried step is safe.

## Using them

Call them through the dispatcher: `aoex util …`. The scenario sandbox
(`util/scripts/lib.sh`) links the built `aoex-*` plugins onto the case's
PATH automatically.

## Dependencies / Dependents

This repo (the `util` family) sits in two dependency graphs. Edge
convention in both: an edge points dependency → dependent, so
dependencies are in-neighbours and dependents out-neighbours.

**The Rust graph** — repos (families) importing each other's crates by
git tag:

- **rust-dependencies:** `clap` (`command-spec`, the shared
  router/spec layer) and `fndn`; the generator is
  Python (stdlib; PIL when installed), the stand-ins are sh.
- **rust-dependents:** none — no downstream repo (family) imports a
  `util` crate; consumers call `aoex util …` instead.

One base card here: `testdata` (the generator; group `prove`). The demo
example cards and scenarios of other families call `aoex util testdata`
(and its `source`, `chain`, `policy`, `edit` subcommands); snap's
snapdiff proof runs `aoex util prvd-snap`.

## Diagrams

- Every picture below is generated by `aoex diag` from a source AO holds — never drawn by hand; `aoex diag export --docs` on this page redraws them, and the fleet gate check-doc-diagrams fails on a stale one.
- The terms: a DAG (directed acyclic graph) has arrows one way and no path that comes back — a card, a build order, a chain; a DG (directed graph) may have one — the families' needs, a network, a state machine.

- As a UML component: what it uses, what uses it, the daemons it ships.

<!-- diag:view uml_component_util -->
![UML: util — components](docs/diagrams/types/uml_component_util.svg)
