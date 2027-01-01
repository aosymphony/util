---
kind: reference
title: UTIL — examples of every command
---

# UTIL: examples of every command

32 commands, 95 examples. Find the task in the list, copy the call, change the names.

Names, paths and addresses are examples (`example.com`, `192.0.2.x`, `/srv/demo`). A secret is always a reference (`safe://…`, `file:…`, `env:…`), never a value.

What stands behind an example:

- **tested in** a scenario: the test suite runs a call with these parameters; names and paths are replaced here. *Needs the real system* means the scenario runs only where that system is present.
- **checked against the command's parameters**: every name and value is accepted, but nobody ran this call in a test.

Every parameter of a command: `aoex util <command> --help`. The tests: [`tests.md`](tests.md).

## Find a task

**Look** (see, changing nothing)

| You want to | Command |
|---|---|
| Print a file, or its first or last lines | [`show file`](#util-show-file) |
| Report the changes a crawl diff must find in the tree now | [`report testdata`](#util-report-testdata) |
| List the edit steps of a scale tree | [`testdata steps`](#util-testdata-steps) |
| A Slurm `sbatch` stand-in | [`prvd-sbatch`](#util-prvd-sbatch) |
| A snapshot-provider stand-in | [`prvd-snap`](#util-prvd-snap) |

**Check** (judge whether it is right)

| You want to | Command |
|---|---|
| Check how an aoex command ends | [`check command`](#util-check-command) |
| Check a file: it is there, its size, mode, content or SHA-256 | [`check file`](#util-check-file) |
| Check an output against a golden file | [`check output`](#util-check-output) |
| Check the calls a stand-in recorded | [`check stand-in`](#util-check-stand-in) |
| Check that a package found exactly the changes made to the tree | [`check testdata`](#util-check-testdata) |
| Check the lines of a text | [`check text`](#util-check-text) |
| Check a value | [`check value`](#util-check-value) |
| Assert on a field of a JSON document | [`assert`](#util-assert) |

**Run** (start or steer work)

| You want to | Command |
|---|---|
| Wait until a file is there, a port takes a connection or a URL answers | [`wait`](#util-wait) |

**Make & delete** (AO makes something new, or deletes it)

| You want to | Command |
|---|---|
| Make a directory, with the directories above it | [`create directory`](#util-create-directory) |
| Delete a directory tree with everything in it | [`delete directory`](#util-delete-directory) |
| Copy a directory tree | [`copy directory`](#util-copy-directory) |
| Copy a file to a name or into a directory | [`copy file`](#util-copy-file) |
| Write a stand-in for an external program | [`create stand-in`](#util-create-stand-in) |
| Generate a test data tree whose LAYOUT the parameters define | [`testdata`](#util-testdata) |
| Build a real pkgm chain from a fresh fixture source | [`testdata chain`](#util-testdata-chain) |
| Write a minimal valid prot policy document | [`testdata policy`](#util-testdata-policy) |
| Write the standard fixture tree every pack scenario starts from | [`testdata source`](#util-testdata-source) |
| Make a random token | [`create token`](#util-create-token) |

**Add & remove** (an existing thing in or out of a list)

| You want to | Command |
|---|---|
| Remove a file | [`remove file`](#util-remove-file) |
| Acquire free ports below the kernel's ephemeral range, held for a while | [`acquire port`](#util-acquire-port) |

**Change** (change something that exists)

| You want to | Command |
|---|---|
| Apply one edit step | [`edit testdata`](#util-edit-testdata) |
| Apply one recorded change step of a delta to the tree | [`change testdata`](#util-change-testdata) |
| Undo every change step and return the tree to its base | [`reset testdata`](#util-reset-testdata) |
| Remember the tree's current state under a name | [`mark testdata`](#util-mark-testdata) |

**Move data** (content in or out)

| You want to | Command |
|---|---|
| Write a file from a text or from another file | [`write file`](#util-write-file) |
| Send one HTTP request and print the answer's body, its status or its headers | [`fetch url`](#util-fetch-url) |

## Look

### util show file

**Print a file, or its first or last lines**

```sh
aoex util show file --file /srv/demo/log.txt
```

Result: Print a file, or its first or last lines. Tested in [`check-verbs`](../../specs/test/cli/wf/check-verbs.yaml).

**Only the first this many lines; Only the last this many lines**

```sh
aoex util show file --file /srv/demo/order-2301.txt --lines 1 --tail 1
```

Shows: `--lines`, `--tail`. Tested in [`file-verbs`](../../specs/test/cli/wf/file-verbs.yaml).

### util report testdata

**Report the changes a crawl diff must find in the tree now**

```sh
aoex util report testdata --target /srv/demo/src
```

Result: JSON with `changed` = `0`. Tested in [`chain-check`](../../specs/test/cli/wf/chain-check.yaml).

**Compare with this mark instead of the base**

```sh
aoex util report testdata --target /srv/demo/src --mark round-1
```

Shows: `--mark`. Result: JSON with `since` = `round-1`. Tested in [`testdata`](../../specs/test/cli/wf/testdata.yaml).

### util testdata steps

**List the edit steps of a scale tree**

```sh
aoex util testdata steps
```

Result: The edit steps `edit testdata` applies, one per line: the number, the kind of change and what it does to the tree. Tested in [`testdata`](../../specs/test/cli/wf/testdata.yaml).

### util prvd-sbatch

**A Slurm `sbatch` stand-in**

```sh
aoex util prvd-sbatch
```

Result: A Slurm `sbatch` stand-in: runs the batch script locally, prints a job id. Checked against the command's parameters.

### util prvd-snap

**A snapshot-provider stand-in**

```sh
aoex util prvd-snap supports-snapdiff fake
```

Tested in [`standins`](../../specs/test/cli/wf/standins.yaml).

## Check

### util check command

**Check how an aoex command ends**

```sh
aoex util check command -- ls /
```

Result: Check how an aoex command ends: its exit code, and what it prints. Tested in [`check-verbs`](../../specs/test/cli/wf/check-verbs.yaml).

**The exit code the command must end with**

```sh
aoex util check command --exit 0
```

Shows: `--exit`. Tested in [`check-verbs`](../../specs/test/cli/wf/check-verbs.yaml).

**Where the command runs**

```sh
aoex util check command --on web1 -- aoex util check value --value 1 --eq 1
```

Shows: `--on`. Tested in [`check-verbs`](../../specs/test/cli/wf/check-verbs.yaml).

**What the command prints**

```sh
aoex util check command --exit 2 --contains 'no check given' -- aoex util check value --value x
```

Shows: `--contains`. Tested in [`tree-value-token`](../../specs/test/cli/wf/tree-value-token.yaml).

### util check file

**Check a file: it is there, its size, mode, content or SHA-256**

```sh
aoex util check file --file /srv/demo/new.txt
```

Result: Prints `<file>: is there, 6 byte(s), mode 0640`. Tested in [`check-verbs`](../../specs/test/cli/wf/check-verbs.yaml).

**The answer as JSON, for a script; It must be at least this many bytes long**

```sh
aoex util check file --file /srv/demo/late.json --min-bytes 1 --retry-timeout 5s --output json
```

Shows: `--min-bytes`, `--retry-timeout`, `--output json`. Result: JSON with `tries` = `1`. Tested in [`retry`](../../specs/test/cli/wf/retry.yaml).

**Exists: it must be there**

```sh
aoex util check file --file /srv/demo/not-there.txt --exists true
```

Shows: `--exists true`. Result: JSON with `ok` = `true`, `exit` = `1`, `expected_exit` = `1`. Tested in [`check-verbs`](../../specs/test/cli/wf/check-verbs.yaml).

**It must be exactly this many bytes long; Its permission bits must be exactly these**

```sh
aoex util check file \
  --file /srv/demo/new.txt \
  --exists true \
  --bytes 4 \
  --min-bytes 1 \
  --file-mode 640 \
  --same-as /srv/demo/same.txt \
  --sha256 7aa7a5359173d05b63cfd682e3c38487f3cb4f7f1d60659fe59fab1505977d4c
```

Shows: `--bytes`, `--file-mode`, `--same-as`, `--sha256`. Result: JSON; its fields include `ok`, `file_mode`, `exit`, `expected_exit`. Tested in [`check-verbs`](../../specs/test/cli/wf/check-verbs.yaml).

**Switch off `--exists`**

```sh
aoex util check file --file /srv/demo/new.txt --exists false
```

Shows: `--exists false`. Result: JSON; its fields include `ok`, `file_mode`, `exit`, `expected_exit`. Tested in [`check-verbs`](../../specs/test/cli/wf/check-verbs.yaml).

### util check output

**Check an output against a golden file**

```sh
aoex util check output --file /srv/demo/run1.txt --golden /srv/demo/run.txt
```

Result: Exit 0 it matches (or was written), 1 it differs — the message is a line diff, `-` the golden file, `+` the output —, 2 the call is wrong. Tested in [`golden`](../../specs/test/cli/wf/golden.yaml).

**Write the output into the golden file where it differs; the answer as JSON, for a script**

```sh
aoex util check output \
  --file /srv/demo/run1.txt \
  --golden /srv/demo/wild.txt \
  --update true \
  --output json
```

Shows: `--update true`, `--output json`. Result: JSON with `updated` = `false`. Tested in [`golden`](../../specs/test/cli/wf/golden.yaml).

**`EXPRESSION=TOKEN`**

```sh
aoex util check output \
  --file /srv/demo/run2.txt \
  --golden /srv/demo/run.txt \
  --redact '[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:]+Z=[TIME]' \
  --redact 'id=[0-9]+=[ID]' \
  --output json
```

Shows: `--redact`. Result: JSON with `ok` = `true`, `updated` = `false`. Tested in [`golden`](../../specs/test/cli/wf/golden.yaml).

**See what would happen, and change nothing**

```sh
aoex util check output \
  --file /srv/demo/run1.txt \
  --golden /srv/demo/run.txt \
  --update true \
  --dry-run true
```

Shows: `--dry-run true`. Result: What it would do; nothing is changed. Tested in [`golden`](../../specs/test/cli/wf/golden.yaml).

**Try the check again until it holds or this long has passed**

```sh
aoex util check output --file /srv/demo/state.json --golden /srv/demo/golden.txt --retry-timeout 5s
```

Shows: `--retry-timeout`. Result: JSON; its fields include `ok`, `updated`. Tested in [`retry`](../../specs/test/cli/wf/retry.yaml).

### util check stand-in

**Check the calls a stand-in recorded**

```sh
aoex util check stand-in --program ssh --into /srv/demo/bin
```

Result: Exit 0 the check holds, 1 it does not — the message names the expected and the found count —, 2 the call is wrong. Tested in [`stand-in`](../../specs/test/cli/wf/stand-in.yaml).

**Exactly this many calls**

```sh
aoex util check stand-in --program ipmitool --into /srv/demo/bin --calls 3
```

Shows: `--calls`. Tested in [`stand-in`](../../specs/test/cli/wf/stand-in.yaml).

**The answer as JSON, for a script**

```sh
aoex util check stand-in --program ipmitool --into /srv/demo/bin --output json
```

Shows: `--output json`. Tested in [`stand-in`](../../specs/test/cli/wf/stand-in.yaml).

**Count only the calls whose words**

```sh
aoex util check stand-in --program ipmitool --into /srv/demo/bin --args-contain reset
```

Shows: `--args-contain`. Tested in [`stand-in`](../../specs/test/cli/wf/stand-in.yaml).

### util check testdata

**Check that a package found exactly the changes made to the tree**

```sh
aoex util check testdata --target /srv/demo/src --chain /srv/demo/chain
```

Result: JSON with `package_id` = `2`. Tested in [`chain-check`](../../specs/test/cli/wf/chain-check.yaml).

**Compare with this mark instead of the base**

```sh
aoex util check testdata --target /srv/demo/src --chain /srv/demo/chain --mark packed-2
```

Shows: `--mark`. Result: JSON; its fields include `package_id`, `differences[].count`. Tested in [`chain-check`](../../specs/test/cli/wf/chain-check.yaml).

### util check text

**Check the lines of a text**

```sh
aoex util check text --file /srv/demo/log.txt
```

Result: Prints `<file>: <n> line(s) containing `<text>``. Tested in [`check-verbs`](../../specs/test/cli/wf/check-verbs.yaml).

**The answer as JSON, for a script; Exactly this many lines must contain the text or match the expression**

```sh
aoex util check text --file /srv/demo/log.txt --count 4 --output json
```

Shows: `--count`, `--output json`. Result: JSON with `ok` = `true`, `lines` = `4`. Tested in [`check-verbs`](../../specs/test/cli/wf/check-verbs.yaml).

**A line must contain this text, as it is typed; Try the check again until it holds or this long has passed**

```sh
aoex util check text --file - --contains ready --retry-timeout 1s
```

Shows: `--contains`, `--retry-timeout`. Result: JSON; its fields include `ok`. Tested in [`retry`](../../specs/test/cli/wf/retry.yaml).

**A line must match this regular expression**

```sh
aoex util check text --file /srv/demo/log.txt --matches '('
```

Shows: `--matches`. Result: JSON; its fields include `ok`. Tested in [`check-verbs`](../../specs/test/cli/wf/check-verbs.yaml).

### util check value

**Check a value**

```sh
aoex util check value --value x
```

Result: Prints `value "<v>": = "b", greater than 0, as expected`. Tested in [`tree-value-token`](../../specs/test/cli/wf/tree-value-token.yaml).

**The answer as JSON, for a script; It must be a number greater than this**

```sh
aoex util check value --value 3 --gt 0 --output json
```

Shows: `--gt`, `--output json`. Result: JSON with `ok` = `true`, `held.0` = `greater`. Tested in [`tree-value-token`](../../specs/test/cli/wf/tree-value-token.yaml).

**It must equal this**

```sh
aoex util check value --value 1 --eq 1
```

Shows: `--eq`. Result: JSON; its fields include `ok`, `held.0`. Tested in [`check-verbs`](../../specs/test/cli/wf/check-verbs.yaml).

**It must not equal this**

```sh
aoex util check value --value 1 --ne 0
```

Shows: `--ne`. Result: JSON; its fields include `ok`, `held.0`. Checked against the command's parameters.

**`true` = the value must be empty**

```sh
aoex util check value --value x --empty true
```

Shows: `--empty`. Result: JSON; its fields include `ok`, `held.0`. Tested in [`tree-value-token`](../../specs/test/cli/wf/tree-value-token.yaml).

### util assert

**Assert on a field of a JSON document**

```sh
aoex util assert --file /srv/demo/input.yaml
```

Checked against the command's parameters.

**Dotted path to the field; The field must equal this, compared as text so `--eq true` and `--eq 3` read naturally**

```sh
aoex util assert \
  --file /srv/demo/late.json \
  --path state \
  --eq gone \
  --retry-timeout 500ms \
  --retry-sleep 100ms
```

Shows: `--path`, `--eq`, `--retry-timeout`, `--retry-sleep`. Tested in [`retry`](../../specs/test/cli/wf/retry.yaml).

**Exactly this many fields must match the path**

```sh
aoex util assert --file /srv/demo/q.json --path 'nodes[0' --count 1
```

Shows: `--count`. Tested in [`assert`](../../specs/test/cli/wf/assert.yaml).

**Numeric: the field must be >= this. Empty = not checked**

```sh
aoex util assert --file /srv/demo/d.json --path a.b.0.n --ge 2
```

Shows: `--ge`. Tested in [`assert`](../../specs/test/cli/wf/assert.yaml).

**Numeric: the field must be <= this. Empty = not checked**

```sh
aoex util assert --file /srv/demo/d.json --path a.b.0.n --le 3
```

Shows: `--le`. Tested in [`assert`](../../specs/test/cli/wf/assert.yaml).

## Run

### util wait

**Wait until a file is there, a port takes a connection or a URL answers**

```sh
aoex util wait --timeout 1s
```

Shows: `--timeout`. Result: Prints `<kind> <what>: there after <seconds>s`. Tested in [`wait-fetch`](../../specs/test/cli/wf/wait-fetch.yaml).

**The answer as JSON, for a script; take the definition from a file**

```sh
aoex util wait --file /srv/demo/ready --output json
```

Shows: `--file`, `--output json`. Result: JSON with `ok` = `true`, `kind` = `file`. Tested in [`wait-fetch`](../../specs/test/cli/wf/wait-fetch.yaml).

**Wait until this TCP port takes a connection**

```sh
aoex util wait --port 8443 --timeout 30s
```

Shows: `--port`. Result: JSON; its fields include `ok`. Tested in [`fetch-requests`](../../specs/test/cli/wf/fetch-requests.yaml).

**Wait until a GET of this URL is answered with a status below 400**

```sh
aoex util wait --url https://server01.example.com --timeout 1s
```

Shows: `--url`. Result: JSON; its fields include `ok`. Tested in [`wait-fetch`](../../specs/test/cli/wf/wait-fetch.yaml).

## Make & delete

### util create directory

**Make a directory, with the directories above it**

```sh
aoex util create directory --directory /srv/demo/archive
```

Result: Prints `created <directory>`. Tested in [`file-verbs`](../../specs/test/cli/wf/file-verbs.yaml).

**The answer as JSON, for a script**

```sh
aoex util create directory --directory /srv/demo/archive --output json
```

Shows: `--output json`. Result: JSON with `created` = `false`. Tested in [`file-verbs`](../../specs/test/cli/wf/file-verbs.yaml).

**The directory's mode**

```sh
aoex util create directory --directory /srv/demo/archive --file-mode 750
```

Shows: `--file-mode`. Result: JSON; its fields include `created`. Tested in [`file-verbs`](../../specs/test/cli/wf/file-verbs.yaml).

### util delete directory

**Delete a directory tree with everything in it**

```sh
aoex util delete directory --directory /srv/demo/backup
```

Result: A directory that is not there is no error (`<directory>: not there, nothing removed`, exit 0); a file or a link given is removed too (a link, never what it points to). Tested in [`tree-value-token`](../../specs/test/cli/wf/tree-value-token.yaml).

**The answer as JSON, for a script**

```sh
aoex util delete directory --directory /srv/demo/latest.txt --output json
```

Shows: `--output json`. Result: JSON with `kind` = `file`. Tested in [`tree-value-token`](../../specs/test/cli/wf/tree-value-token.yaml).

**See what would happen, and change nothing**

```sh
aoex util delete directory --directory / --dry-run true
```

Shows: `--dry-run true`. Result: What it would do; nothing is changed. Tested in [`tree-value-token`](../../specs/test/cli/wf/tree-value-token.yaml).

### util copy directory

**Copy a directory tree**

```sh
aoex util copy directory --source /srv/demo/shop --target /srv/demo/shop
```

Result: Prints `copied <source> to <target> (<n> file(s), <n> directory(ies), <n> link(s), <n> byte(s))`. Tested in [`tree-value-token`](../../specs/test/cli/wf/tree-value-token.yaml).

**The answer as JSON, for a script**

```sh
aoex util copy directory --source /srv/demo/shop --target /srv/demo/archive --output json
```

Shows: `--output json`. Result: JSON with `files` = `3`. Tested in [`tree-value-token`](../../specs/test/cli/wf/tree-value-token.yaml).

### util copy file

**Copy a file to a name or into a directory**

```sh
aoex util copy file --source /srv/demo/work --target /srv/demo/tree-copy
```

Result: Prints `copied <source> to <target> (<n> byte(s))`. Tested in [`file-verbs`](../../specs/test/cli/wf/file-verbs.yaml).

**The answer as JSON, for a script**

```sh
aoex util copy file --source /srv/demo/from.txt --target /srv/demo/name.txt --output json
```

Shows: `--output json`. Result: JSON with `bytes` = `9`. Tested in [`file-verbs`](../../specs/test/cli/wf/file-verbs.yaml).

### util create stand-in

**Write a stand-in for an external program**

```sh
aoex util create stand-in --program ipmitool --answers /srv/demo/bad.json --into /srv/demo/bin
```

Result: Exit 0 written, 1 it could not be, 2 the call is wrong (a path as the program, a table that is no list of answers). Tested in [`stand-in`](../../specs/test/cli/wf/stand-in.yaml).

**The answer as JSON, for a script**

```sh
aoex util create stand-in \
  --program ipmitool \
  --answers /srv/demo/answers \
  --into /srv/demo/into \
  --output json
```

Shows: `--output json`. Checked against the command's parameters.

### util testdata

**Generate a test data tree whose LAYOUT the parameters define**

```sh
aoex util testdata --target /srv/demo/target
```

Checked against the command's parameters.

**How large the tree is; The seed: the same seed and parameters, the same tree**

```sh
aoex util testdata --target /srv/demo/one --size 30MB --seed 23 --jobs 1
```

Shows: `--size`, `--seed`, `--jobs`. Tested in [`testdata-parallel-stress`](../../specs/test/cli/wf/testdata-parallel-stress.yaml).

**The every-type tree alone, at this scale; empty the target first**

```sh
aoex util testdata --target /srv/demo/tiny --scale tiny --seed 7 --clean true
```

Shows: `--scale`, `--clean`. Tested in [`testdata`](../../specs/test/cli/wf/testdata.yaml).

**Keep the tree when its manifest says these parameters made it, else generate it anew**

```sh
aoex util testdata --target /srv/demo/src --size 40MB --seed 11 --keep true
```

Shows: `--keep`. Tested in [`testdata`](../../specs/test/cli/wf/testdata.yaml).

**Exactly this many small files**

```sh
aoex util testdata --target /srv/demo/target --small-files 3000
```

Shows: `--small-files`. Checked against the command's parameters.

### util testdata chain

**Build a real pkgm chain from a fresh fixture source**

```sh
aoex util testdata chain --source /srv/demo/fx --target /srv/demo/fx-chain
```

Result: Exit 2 when no `aoex` is on PATH. Tested in [`chain-check`](../../specs/test/cli/wf/chain-check.yaml).

**A call that is refused**

```sh
aoex util testdata chain --source '' --target /srv/demo/none
```

Shows: a call the command does not accept. Result: The text `--source is a must`. Tested in [`chain-check`](../../specs/test/cli/wf/chain-check.yaml).

### util testdata policy

**Write a minimal valid prot policy document**

```sh
aoex util testdata policy --target /srv/demo/policy.yaml --name 3-2-1-1-0
```

Tested in [`fixtures`](../../specs/test/cli/wf/fixtures.yaml).

**The entry's source; The entry's chain**

```sh
aoex util testdata policy \
  --target /srv/demo/fs-daily.yaml \
  --name fs-daily \
  --entry-source /data/home \
  --entry-target /srv/demo/home
```

Shows: `--entry-source`, `--entry-target`. Tested in [`fixtures`](../../specs/test/cli/wf/fixtures.yaml).

### util testdata source

**Write the standard fixture tree every pack scenario starts from**

```sh
aoex util testdata source --target /srv/demo/s1
```

Tested in [`fixtures`](../../specs/test/cli/wf/fixtures.yaml).

### util create token

**Make a random token**

```sh
aoex util create token --bytes 0
```

Result: Exit 0 made, 1 the file could not be written, 2 the call is wrong (0 bytes, more than 4096). Tested in [`tree-value-token`](../../specs/test/cli/wf/tree-value-token.yaml).

**The answer as JSON, for a script**

```sh
aoex util create token --bytes 8 --output json
```

Shows: `--output json`. Result: JSON with `format` = `hex`. Tested in [`tree-value-token`](../../specs/test/cli/wf/tree-value-token.yaml).

**Write the answer to a file**

```sh
aoex util create token --bytes 24 --output-file /srv/demo/secret
```

Shows: `--output-file`. Result: JSON; its fields include `format`. Tested in [`tree-value-token`](../../specs/test/cli/wf/tree-value-token.yaml).

## Add & remove

### util remove file

**Remove a file**

```sh
aoex util remove file --file /srv/demo/work
```

Result: A file that is not there is no error (`<file>: not there, nothing removed`, exit 0): a step run again is safe. Tested in [`file-verbs`](../../specs/test/cli/wf/file-verbs.yaml).

**The answer as JSON, for a script**

```sh
aoex util remove file --file /srv/demo/piped.txt --output json
```

Shows: `--output json`. Result: JSON with `removed` = `false`, `existed` = `false`. Tested in [`file-verbs`](../../specs/test/cli/wf/file-verbs.yaml).

**See what would happen, and change nothing**

```sh
aoex util remove file --file /srv/demo/piped.txt --dry-run true
```

Shows: `--dry-run true`. Result: What it would do; nothing is changed. Tested in [`file-verbs`](../../specs/test/cli/wf/file-verbs.yaml).

### util acquire port

**Acquire free ports below the kernel's ephemeral range, held for a while**

```sh
aoex util acquire port
```

Result: Prints the ports on one line, separated by spaces. Tested in [`fetch-requests`](../../specs/test/cli/wf/fetch-requests.yaml).

**How many distinct ports**

```sh
aoex util acquire port --count 3
```

Shows: `--count`. Tested in [`acquire-port`](../../specs/test/cli/wf/acquire-port.yaml).

**The protocol the ports are probed free for**

```sh
aoex util acquire port --protocol udp
```

Shows: `--protocol udp`. Tested in [`acquire-port`](../../specs/test/cli/wf/acquire-port.yaml).

## Change

### util edit testdata

**Apply one edit step**

```sh
aoex util edit testdata --target /srv/demo/tiny --edit-step 3
```

Result: The text `step 3 (move)`. Tested in [`testdata`](../../specs/test/cli/wf/testdata.yaml).

**The seed the step draws from**

```sh
aoex util edit testdata --target /srv/demo/target --edit-step 1 --seed 7
```

Shows: `--seed`. Checked against the command's parameters.

### util change testdata

**Apply one recorded change step of a delta to the tree**

```sh
aoex util change testdata --target /srv/demo/target --data-step modify
```

Result: Prints the step's report (JSON). Checked against the command's parameters.

**For data step `add`: a new directory of files; The round of change steps**

```sh
aoex util change testdata --target /srv/demo/src --data-step add --round 2
```

Shows: `--data-step add`, `--round`. Tested in [`chain-check`](../../specs/test/cli/wf/chain-check.yaml).

**For data step `attrs`: modes and mtimes**

```sh
aoex util change testdata --target /srv/demo/src --data-step attrs --round 1
```

Shows: `--data-step attrs`. Tested in [`testdata`](../../specs/test/cli/wf/testdata.yaml).

**For data step `delete`**

```sh
aoex util change testdata --target /srv/demo/src --data-step delete --round 1
```

Shows: `--data-step delete`. Tested in [`testdata`](../../specs/test/cli/wf/testdata.yaml).

**For data step `rename`: a directory and files**

```sh
aoex util change testdata --target /srv/demo/src --data-step rename --round 1
```

Shows: `--data-step rename`. Tested in [`testdata`](../../specs/test/cli/wf/testdata.yaml).

### util reset testdata

**Undo every change step and return the tree to its base**

```sh
aoex util reset testdata --target /srv/demo/src
```

Result: JSON with `reset` = `true`. Tested in [`chain-check`](../../specs/test/cli/wf/chain-check.yaml).

### util mark testdata

**Remember the tree's current state under a name**

```sh
aoex util mark testdata --target /srv/demo/src --name round-1
```

Tested in [`testdata`](../../specs/test/cli/wf/testdata.yaml).

## Move data

### util write file

**Write a file from a text or from another file**

```sh
aoex util write file --file /srv/demo/empty.txt
```

Result: Prints `wrote <n> byte(s) <file>`. Tested in [`file-verbs`](../../specs/test/cli/wf/file-verbs.yaml).

**Add to the end of the file instead of replacing it; the answer as JSON, for a script**

```sh
aoex util write file \
  --file /srv/demo/order-2301.txt \
  --text 'checked and agreed' \
  --append true \
  --output json
```

Shows: `--text`, `--append true`, `--output json`. Result: JSON with `appended` = `true`, `bytes` = `7`. Tested in [`file-verbs`](../../specs/test/cli/wf/file-verbs.yaml).

**From a day on**

```sh
aoex util write file --file /srv/demo/no.txt --from /srv/demo/not-there.txt
```

Shows: `--from`. Result: JSON; its fields include `bytes`. Tested in [`file-verbs`](../../specs/test/cli/wf/file-verbs.yaml).

**The file's mode after the write**

```sh
aoex util write file --file /srv/demo/no.txt --text 'checked and agreed' --file-mode rw
```

Shows: `--file-mode`. Result: JSON; its fields include `bytes`. Tested in [`file-verbs`](../../specs/test/cli/wf/file-verbs.yaml).

### util fetch url

**Send one HTTP request and print the answer's body, its status or its headers**

```sh
aoex util fetch url --url https://server01.example.com
```

Result: Send one HTTP request and print the answer's body, its status or its headers. Tested in [`fetch-requests`](../../specs/test/cli/wf/fetch-requests.yaml).

**The request's method; A file of request headers, one**

```sh
aoex util fetch url \
  --url /srv/demo/secret \
  --method GET \
  --header-file /srv/demo/token.hdr \
  --user alice:pw
```

Shows: `--method`, `--header-file`, `--user`. Result: JSON with `headers.x-vault-token` = `s.stand-in`, `headers.authorization` = `Basic`. Tested in [`fetch-requests`](../../specs/test/cli/wf/fetch-requests.yaml).

**The request's body, as it is typed; header: a request header**

```sh
aoex util fetch url \
  --url /srv/demo/orders \
  --data '{"id":2301}' \
  --header 'Content-Type: application/json' \
  --header 'X-One: 1'
```

Shows: `--data`, `--header`. Result: JSON with `method` = `POST`, `body` = `{id:2301}`, `headers.content-type` = `application/json`. Tested in [`fetch-requests`](../../specs/test/cli/wf/fetch-requests.yaml).

**A query parameter `NAME=VALUE`, its value URL-encoded and added to the URL**

```sh
aoex util fetch url --url /srv/demo/search --query 'q=a b&c' --query n=1
```

Shows: `--query`. Result: JSON with `path` = `/search?q=a%20b%26c`. Tested in [`fetch-requests`](../../specs/test/cli/wf/fetch-requests.yaml).

**A form field `NAME=VALUE`, or `NAME@FILE`**

```sh
aoex util fetch url --url /srv/demo/login --form user=alice --form username=anna
```

Shows: `--form`. Result: JSON with `body` = `user=alice`, `headers.content-type` = `application/x-www-form-urlencoded`. Tested in [`fetch-requests`](../../specs/test/cli/wf/fetch-requests.yaml).

**A call that is refused**

```sh
aoex util fetch url --url https://server01.example.com --output-file /srv/demo/plain.html
```

Shows: a call the command does not accept. Result: The text `found status 400`. Tested in `idpr:live-keycloak-saml-encrypted` (needs the real system).

## Without an example

- `delete policy`, `get policy`, `set policy`: the same in every family
