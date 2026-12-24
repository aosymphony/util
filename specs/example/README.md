# UTIL examples

What ships under `specs/example`: one runnable workflow per example (`wf/`). This page is what the GUI's examples documents window shows for the util family.

- Every example runs in its own sandbox: `AO_HOME`, `AO_DATA` and `HOME` are directories of the run; every tree, snapshot and page is written under the run's `$WORK`.
- util is the fleet's test toolbox: the examples show the tools the scenarios of every family are built from.
- Addresses are fictitious: `192.0.2.10`, `192.0.2.11`, `www.example.org`.

## Run them

```sh
aoex sdlc run example --family util --list-only true          # the examples by name
aoex sdlc run example --family util             # every example, as a smoke test
aoex sdlc run example --family util --name testdata-delta
```

## Checks — group `execute`

| Example | Command | What it shows |
|---|---|---|
| `assert` | `assert` | equality, a numeric range, a length, a substring, presence and absence, a document on stdin; a failed check exits 1 with what it found |
| `acquire-port` | `acquire port` | two free TCP ports below the kernel's ephemeral range, each claimed by its file; a second call gets two others; one bound by a listener (a claim holds no socket); a UDP port |

## Test data — group `execute`

| Example | Command | What it shows |
|---|---|---|
| `testdata-scale` | `testdata --scale`, `testdata steps`, `edit testdata` | the every-type tree at scale tiny, the same seed giving the same files byte for byte, the ten edit steps, one applied, step 11 refused |
| `testdata-delta` | `testdata`, `change`, `report`, `mark`, `reset testdata` | a 20 MB volume tree with its manifest, a round of five change steps, what a crawl must find, a mark and a second round counted from it, the reset to the base |
| `testdata-fixtures` | `testdata source`, `testdata policy`, `testdata chain` | the deterministic three-file source, a minimal prot policy document, a real pkgm chain from the source (SKIP without pkgm) |

## Stand-ins and generators — group `execute`

| Example | Command | What it shows |
|---|---|---|
| `prvd-stand-ins` | `prvd-snap`, `prvd-sbatch` | two snapshots by copying, the snapdiff between them, a release (twice: idempotent); a Slurm array job run locally, a failing task exits 1 |
| `gen-man` | `gen-man` | the util CLI's man pages written to a scratch directory, the flags the template gate reads in them |

## Not covered

- `check testdata`: it compares a tree's changes with the diff a pkgm package recorded, which needs a full and a delta pack; the scenario `specs/test/cli/wf/testdata.yaml` and pkgm's own scenarios cover it.
- The shell-test core `scripts/lib.sh`: the sandbox every example runs in is built by it; `specs/test/cli/wf/sandbox-guard.yaml` shows its guard.

## Policies — group `govern`

| Example | Command | What it shows |
|---|---|---|
| `set-policy-get-policy` | `set policy`, `get policy` | the parameters of `testdata` (--scale tiny, --seed 7) stored as policy `tiny-tree`: a dry run, version 1, version 2, shown by `get policy` (all, by name, by name@version, JSON); a foreign flag and an unknown name refused |
