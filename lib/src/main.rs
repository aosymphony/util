//! `aoex util` — the fleet's utility commands.
//!
//! Utility verbs are not test-only: an assertion on a JSON report is just
//! as at home in a verify step or any workflow as in a scenario — a step
//! that fails when a field's claim is false, wherever that claim is made.
//!
//! A scenario is a workflow, and every step of one is a command: the fixture,
//! the subject, and the checks. Checking a plain path is already a command
//! (`test -f`, `cmp`), but checking a FIELD of a command's JSON report was
//! not — so scenarios inlined a `python3 -c` snippet, and the same JSON-walk
//! logic was restated in every one of them.
//!
//! This is that command. The check belongs to a tool, not to each test —
//! the same argument that put `--verify-run`/`--verify-log` on `pack` rather
//! than in the one scenario that happened to assert them.
//!
//! ```text
//! aoex util assert --file report.json --path package_id      --eq 1
//! aoex util assert --file report.json --path orphans_deleted --ge 2
//! aoex util assert --file report.json --path targets.0       --contains worm
//! aoex util assert --file -           --path warnings        --len 0
//! ```
//!
//! Exit 0 when the claim holds, 1 when it does not — and the failure names
//! the path, what was expected and what was found, because a scenario that
//! fails without saying which field disagreed costs more than it saves.

#![forbid(unsafe_code)]

mod harness;
mod ports;
mod verbs;
#[cfg(test)]
mod prim_roots_diff;

use clap::{Parser, Subcommand};
use serde_json::Value;

#[derive(Parser)]
#[command(name = "aoex-util", version, about = "AO Platform — utility commands")]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Write the roff man pages for this CLI to a directory.
    ///
    /// The fleet template gate reads flags out of these pages to check that a
    /// workflow step names flags the command actually has. Without them an
    /// `aoex util assert` step is waved through unchecked — which is how a
    /// typo'd flag reaches a scenario and fails at step N instead of at the
    /// gate.
    GenMan {
        /// Output directory for the generated `*.1` roff pages.
        #[arg(long, default_value = "man")]
        out: std::path::PathBuf,
    },
    /// Dump the full-fidelity CLI surface spec (`specs/run/cli/cli.yaml`).
    #[command(hide = true, name = "gen-specs-cli")]
    GenSpecsCli {
        #[arg(long, default_value = "specs/run/cli/cli.yaml")]
        out: std::path::PathBuf,
    },
    /// Acquire free ports for a test's own listeners — `acquire port`.
    #[command(subcommand)]
    Acquire(AcquireCmd),
    /// Assert on a field of a JSON document.
    ///
    /// `--path` is dotted, with integers indexing arrays: `targets.0`,
    /// `per_package.2.package_id`. A path that names no nested field is read
    /// as a literal key that contains the dots (`net.rx.bytes` in a flat map
    /// of gauge names); the nested reading wins where both exist. Every
    /// comparison given is checked (`--exists` given decides alone); none
    /// given = the field must exist.
    Assert(AssertArgs),
    /// Generate a test data tree whose LAYOUT the parameters define.
    ///
    /// A volume tree of `--size` bytes: the every-type tree (every shape a
    /// filesystem has: symlinks relative/absolute/dangling/to a directory,
    /// hard links, a fifo, sparse files, setuid/setgid/sticky, xattrs,
    /// unicode, 200-character names, deep paths) plus a corpus of many file
    /// kinds and sizes — small source/text/binary files in a wide directory
    /// and a fan-out tree, medium files of every kind (csv, log, json, xml,
    /// sql, docx, xlsx, pptx, pdf, png, jpg, zip, tar.gz, tar.zst, sqlite,
    /// parquet, .so, raw data, sparse images), a few large ones (a VM disk
    /// that is a real xfs image, media, a log, an SQL dump, a csv). A
    /// manifest is written beside it (`<target>.manifest.json`).
    ///
    /// The same parameters and seed make the same tree, byte for byte. A
    /// parameter not given is the generator's default (the 20 GB demo
    /// layout, scaled to `--size`). `--scale tiny|small|demo|big` writes
    /// the every-type tree alone instead (~40–105 files), whose edit steps
    /// are `edit testdata`. What is done to a tree once it is there names
    /// the verb first: `change testdata` (one recorded change step of a
    /// delta), `reset testdata` (the base again), `mark testdata`, `report
    /// testdata` (what a crawl diff must find), `check testdata` (did a
    /// package find exactly that), `edit testdata` (one edit step of a scale
    /// tree); `testdata steps` lists the edit steps. The scenarios' fixtures
    /// are subcommands: `source` (the three-file tree every pack scenario
    /// starts from), `chain` (a chain packed from it) and `policy` (a
    /// minimal prot policy document).
    Testdata(TestdataArgs),
    /// Apply one recorded change step of a delta to a test data tree — `change testdata`.
    #[command(subcommand)]
    Change(ChangeCmd),
    /// Undo every change step of a test data tree — `reset testdata`.
    #[command(subcommand)]
    Reset(ResetCmd),
    /// Remember a test data tree's current state under a name — `mark testdata`.
    #[command(subcommand)]
    Mark(MarkCmd),
    /// Report the changes a crawl diff must find in a test data tree — `report testdata`.
    #[command(subcommand)]
    Report(ReportCmd),
    /// Check a text, a file, a value, how a command ends, or a test data tree's package — `check text | file | value | command | testdata`.
    #[command(subcommand)]
    Check(CheckCmd),
    /// Apply one edit step to a scale test data tree — `edit testdata`.
    #[command(subcommand)]
    Edit(EditCmd),
    /// Write a file from a text or from another file — `write file`.
    #[command(subcommand)]
    Write(WriteCmd),
    /// Copy a file or a directory tree — `copy file | directory`.
    #[command(subcommand)]
    Copy(CopyCmd),
    /// Remove a file — `remove file`.
    #[command(subcommand)]
    Remove(RemoveCmd),
    /// Delete a directory tree — `delete directory`.
    #[command(subcommand)]
    Delete(DeleteCmd),
    /// Make a directory or a random token — `create directory | token`.
    #[command(subcommand)]
    Create(CreateCmd),
    /// Print a file, or its first or last lines — `show file`.
    #[command(subcommand)]
    Show(ShowCmd),
    /// Wait until a file is there, a port takes a connection or a URL answers.
    ///
    /// A CONDITION, NEVER A SLEEP: the command looks every 100 ms and ends
    /// the moment the condition holds — `--file` (a file or directory is
    /// there), `--port` (a TCP connection to `--host`, 127.0.0.1 unless
    /// named, is taken) or `--url` (a GET is answered with a status below
    /// 400). Exactly one of the three. Prints `<kind> <what>: there after
    /// <seconds>s`. Exit 0 when the condition holds, 1 when `--timeout`
    /// (60s unless named) passed first — the message says what was waited
    /// for and for how long —, 2 when the call is wrong.
    Wait(verbs::WaitArgs),
    /// Fetch a URL — `fetch url`.
    #[command(subcommand)]
    Fetch(FetchCmd),
    /// A snapshot-provider stand-in: snapshots by copying, snapdiff by comparing.
    ///
    /// What a scenario runs where no real snapshot provider is (it was
    /// util/bin's ao-prvd-snap): `create <provider> --source <dir> -o
    /// <descriptor>` copies the source (`cp -a`, metadata kept) into the
    /// store and writes the descriptor
    /// (`{"provider":"fake","snapshot_id":"fake@<n>","path":…}`);
    /// `supports-snapdiff <provider>` exits 0 for `fake`; `snapdiff
    /// <provider> --prev <id> --curr <id>` lists `+`/`M`/`-` TAB path for the
    /// files added, changed (content, mode, owner, mtime or xattrs) or
    /// deleted; `release <provider> --source <descriptor|id>` removes the
    /// snapshot (idempotent). The store is the directory AO_PRVD_SNAP_STORE
    /// names (its `map` file: one `<id> <dir>` line per snapshot). A snap
    /// setting names it as a command line: `AOEX_SNAP_BIN='aoex util
    /// prvd-snap'`.
    #[command(name = "prvd-snap")]
    PrvdSnap(PrvdArgv),
    /// A Slurm `sbatch` stand-in: runs the batch script locally, prints a job id.
    ///
    /// What a scenario runs where no Slurm is (it was util/bin's
    /// ao-prvd-sbatch). The last argument is the batch script. With
    /// `--array=<lo>-<hi>[%<n>]` every task 0…hi runs in turn with
    /// SLURM_ARRAY_TASK_ID set; without it (a dependency or gather job) the
    /// script runs once. The scripts' output goes to stderr; stdout is the
    /// job id (`1000`). Exit 1 when a task fails. The sbatch setting names
    /// it as a command line: `PKMG_SBATCH_BIN='aoex util prvd-sbatch'`.
    #[command(name = "prvd-sbatch")]
    PrvdSbatch(PrvdArgv),
}

/// THE STAND-INS (user 2026-11-14: "i prefer that you change how those
/// settings work" — they were util/bin's ao-prvd-snap and ao-prvd-sbatch on
/// PATH; a setting that selects an external program now takes a command
/// line, so it names the verb). Their text is compiled into this binary
/// and run by `/bin/sh`, so they behave, print and exit exactly as the
/// scripts did — external tools emulated with the shell's own semantics
/// (cp -a, stat, getfattr, sort). NOT `aoex util prvd snap`: `aoex <family>
/// prvd …` is the dispatcher's provider form (`aoex prvd <family> …`,
/// user-ruled 2026-10-19), so the stand-ins are `prvd-snap` and
/// `prvd-sbatch`, the scripts' own names.
#[derive(clap::Args)]
struct PrvdArgv {
    /// The external program's own arguments, passed as they are.
    #[arg(value_name = "PROGRAM_ARGS", num_args = 0.., trailing_var_arg = true, allow_hyphen_values = true)]
    program_args: Vec<String>,
}

const PRVD_SNAP: &str = include_str!("prvd/snap.sh");
const PRVD_SBATCH: &str = include_str!("prvd/sbatch.sh");

/// Run a stand-in: its text written to a private temporary file and run as
/// `/bin/sh <file> <args…>` — a script FILE, as it always ran (`sh -c` is
/// not the same shell: bash exits 127, not 1, on an unset `${VAR:?}`
/// there; and stdin stays the caller's) — stdio inherited, the file removed
/// after; its exit code.
fn prvd(name: &str, args: &[String]) -> i32 {
    let text = if name == "snap" { PRVD_SNAP } else { PRVD_SBATCH };
    let file = match prvd_script_file(name, text) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("aoex util prvd-{name}: write its script to {}: {e}", std::env::temp_dir().display());
            return 2;
        }
    };
    let code = match std::process::Command::new("/bin/sh").arg(&file).args(args).status() {
        Ok(st) => exit_code(st),
        Err(e) => {
            eprintln!("aoex util prvd-{name}: run /bin/sh: {e}");
            2
        }
    };
    let _ = std::fs::remove_file(&file);
    code
}

/// A new file of this process's own (`aoex-util-prvd-<name>-<pid>-<n>.sh`
/// in the temp dir, created exclusively, mode 0600) holding the script.
fn prvd_script_file(name: &str, text: &str) -> std::io::Result<std::path::PathBuf> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let dir = std::env::temp_dir();
    let mut n = 0u32;
    loop {
        let p = dir.join(format!("aoex-util-prvd-{name}-{}-{n}.sh", std::process::id()));
        match std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&p) {
            Ok(mut f) => {
                f.write_all(text.as_bytes())?;
                return Ok(p);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 100 => n += 1,
            Err(e) => return Err(e),
        }
    }
}

/// The layout of a test data tree — every field optional but the target;
/// an empty value is "not given" (a card passes `--files ""`).
///
/// THE TREE'S NAMES SAY WHAT THEY ARE ABOUT (2026-10-28): size, files,
/// depth, seed and keep are other commands' parameters in the fleet
/// vocabulary (ao-ao/specs/params) — a resource's count, the JSON files to
/// ingest, a discovery's metadata depth, the worklist seeding switch, the
/// queue's prune count — with other kinds, and a policy's values are checked
/// by the NAME's kind. One name, one meaning: the tree's own are TREE_*.
/// (The generator, `scripts/make-testdata.py`, keeps its own flags;
/// testdata_argv maps them.)
#[derive(clap::Args)]
#[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
struct TestdataArgs {
    /// The fixtures and the steps (none = generate the tree).
    #[command(subcommand)]
    op: Option<TestdataCmd>,
    /// Where the tree is written (a directory; its manifest goes beside it).
    // (an Option only so a subcommand may stand without it; clap requires
    // it of the generating call)
    #[arg(value_hint = clap::ValueHint::AnyPath, long, required = true)]
    target: Option<String>,
    /// The every-type tree alone, at this scale: tiny (~40 files, a few
    /// KB) · small (~40 files, ~0.3 MB) · demo (~55 files, ~3 MB) · big
    /// (~105 files, ~40 MB) — every file type a filesystem has, no corpus,
    /// no manifest; its edit steps are `edit testdata`. Only --seed and
    /// --clean apply to it. Empty = a volume tree of --size.
    #[arg(long, value_name = "SCALE", default_value = "")]
    scale: String,
    /// How large the tree is: 1GB, 500MB, 20GB, 2GiB.
    #[arg(long, value_name = "SIZE", default_value = "1GB")]
    size: String,
    /// About this many files in all; the small files are what the medium
    /// and large files and the fixed sets leave. Empty = 11 000 per GB.
    #[arg(long, value_name = "FILES", default_value = "")]
    files: String,
    /// Exactly this many small files (instead of --files).
    #[arg(long, default_value = "")]
    small_files: String,
    /// Weigh the kinds: `KIND=W,…`, W multiplies the kind's default amount
    /// (0 = none, 3 = three times as many). KIND is an extension (csv,
    /// docx, sqlite, png …), a group (text, source, binary, image, office,
    /// archive, database) or a shape (sparse, empty, hardlink, symlink,
    /// names = the long/unicode/special-character names, deep, every-type).
    #[arg(long, default_value = "")]
    mix: String,
    /// The shares of the bytes: `small=S,medium=M,large=L` (normalized).
    /// Empty = the default split (large files scale with --size, the
    /// small files are drawn up to 32KB, the medium files take the rest).
    #[arg(long, default_value = "")]
    size_distribution: String,
    /// The largest a small file is drawn (4KB, 16KB; default 32KB).
    #[arg(long, default_value = "")]
    small_max: String,
    /// The largest a medium file is drawn (2MB, 32MB; default 192MB).
    #[arg(long, default_value = "")]
    medium_max: String,
    /// The deep chain's levels (default 64).
    #[arg(long, value_name = "DEPTH", default_value = "")]
    depth: String,
    /// The seed: the same seed and parameters, the same tree.
    #[arg(long, value_name = "SEED", default_value = "20260902")]
    seed: String,
    /// Writer processes (the tree does not depend on it; default: the
    /// cores, at most 8).
    #[arg(long, default_value = "")]
    jobs: String,
    /// true = keep the tree when its manifest says these parameters made
    /// it, else generate it anew (a demo's source step).
    #[arg(long, value_name = "KEEP", default_value = "false")]
    keep: String,
    /// true = empty the target first.
    #[arg(long, default_value = "false")]
    clean: String,
    /// true = take the EXISTING tree at the target as the one these
    /// parameters describe: its journalled change steps undone where they
    /// can be, its current state the new base, a manifest with these
    /// parameters. Nothing is generated (a tree trimmed or grown by hand
    /// is reused as it is).
    #[arg(long, default_value = "false")]
    adopt: String,
    /// Refuse (exit 3) unless this many GB stay free beside the tree it
    /// writes (the tree's size on top). Empty = no check.
    #[arg(long, default_value = "")]
    need_free_gb: String,
    /// The manifest (default: `<target>.manifest.json`).
    #[arg(value_hint = clap::ValueHint::AnyPath, long, default_value = "")]
    manifest: String,
}

/// THE FIXTURES AND THE STEPS of the test data (`testdata source | chain |
/// policy | steps`); what is done to a tree that is there names the verb
/// first (`change | reset | mark | report | check | edit testdata`).
#[derive(Subcommand)]
enum TestdataCmd {
    /// List the edit steps of a scale tree.
    ///
    /// The edit steps `edit testdata` applies, one per line: the number,
    /// the kind of change and what it does to the tree.
    Steps,
    /// Write the standard fixture tree every pack scenario starts from.
    ///
    /// The three-file source tree (`etc/a.conf`, `etc/b.conf`,
    /// `readme.txt`) every pack scenario starts from — DETERMINISTIC: the
    /// same bytes every time, so every suite's diffs can rely on it.
    /// Idempotent: a second run overwrites the same contents (a retried
    /// step is safe). Prints nothing.
    Source(TdSource),
    /// Build a real pkmg chain from a fresh fixture source.
    ///
    /// The fixture tree written at --source (as `testdata source`), packed
    /// once into a new chain at --target by `aoex pkmg pack --mode full
    /// --source-type fs --target-type fs --target-copy-policy none --inline` — the COMPILED pack, so a fixture depends on pack
    /// producing a chain, not on the pack workflow's shape. The pack's
    /// report is dropped; its exit code is this command's. Exit 2 when no
    /// `aoex` is on PATH.
    Chain(TdChain),
    /// Write a minimal valid prot policy document.
    ///
    /// The fleet policy shape prot stores: a header — its `layers` (an
    /// OAIS seal) and `retention` — and one entry, a filesystem: `fs-<name>`,
    /// kind fs, its source and its chain. Every field follows from the
    /// name, so two policies never collide in one store; the file is what
    /// `aoex prot set policy --name N --file F` takes.
    Policy(TdPolicy),
}

#[derive(Subcommand)]
enum AcquireCmd {
    /// Acquire free ports below the kernel's ephemeral range, held for a while.
    ///
    /// A program that cannot listen on port 0 and say the port it got (sshd,
    /// a server in a container on the host's network, a callback URL written
    /// into a configuration) needs a port chosen for it. A port bound and let
    /// go (`bind(0)`) lies in the kernel's ephemeral range, where any
    /// process's next outgoing connection may take it before the program
    /// binds — the flake of a busy gate. These ports come from below that
    /// range (it starts at /proc/sys/net/ipv4/ip_local_port_range's first
    /// value), each probed free (TCP: 127.0.0.1 and 0.0.0.0; UDP likewise)
    /// and CLAIMED for --hold-secs by a file in /tmp/ao-acquired-ports
    /// (AO_PORT_CLAIMS_DIR; created exclusively, one directory for every
    /// account; a claim past its hold is taken over), so two tests running
    /// at once never get the same port. Prints the ports
    /// on one line, separated by spaces. A program that can listen on port 0
    /// and say its port should do that instead.
    Port(AcquirePort),
}

#[derive(clap::Args)]
struct AcquirePort {
    /// How many distinct ports.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u16).range(1..=64))]
    count: u16,
    /// tcp | udp — the protocol the ports are probed free for.
    #[arg(long, value_name = "PORT_PROTOCOL", default_value = "tcp", value_parser = ["tcp", "udp"])]
    protocol: String,
    /// How long the claim keeps the ports from another test (seconds).
    #[arg(long, default_value_t = 900)]
    hold_secs: u64,
}

#[derive(Subcommand)]
enum ChangeCmd {
    /// Apply one recorded change step of a delta to the tree.
    ///
    /// Apply ONE recorded change step of a delta to the tree.
    ///
    /// modify · add · delete · rename · attrs — each deterministic for the
    /// seed, each journalled apart (`<target>.undo/journal-<step>[-<round>].jsonl`)
    /// so `reset testdata` puts the base back. The steps of a round own disjoint paths
    /// (a fixed partition of path and seed): they may run in any order or all
    /// at once and make the same tree. A step already applied changes nothing
    /// more. Prints the step's report (JSON).
    Testdata(TdChange),
}

#[derive(Subcommand)]
enum ResetCmd {
    /// Undo every change step and return the tree to its base.
    ///
    /// Undo every change step of every round: the tree is its base again
    /// (content, modes, times); the marks are dropped. Prints a JSON report.
    Testdata(TdTarget),
}

#[derive(Subcommand)]
enum MarkCmd {
    /// Remember the tree's current state under a name.
    ///
    /// Remember the tree as it is now under a name: `report testdata --mark NAME`
    /// and `check testdata --mark NAME` compare with it instead of the base.
    Testdata(TdMark),
}

#[derive(Subcommand)]
enum ReportCmd {
    /// Report the changes a crawl diff must find in the tree now.
    ///
    /// What a crawl diff must find now: the tree compared with its base (or
    /// a mark) — added, changed, deleted, unchanged entries — and the change
    /// steps applied. JSON.
    Testdata(TdReport),
}

#[derive(Subcommand)]
enum WriteCmd {
    /// Write a file from a text or from another file.
    ///
    /// What `echo text > file`, `printf … >> file` and `cat > file` did in
    /// a demo, an example or a scenario. `--text` writes the text and a
    /// newline at its end (none where it ends in one); `--from` takes the
    /// content from another file byte for byte (`-` = what is piped in);
    /// neither = an empty file. The file is replaced, with `--append`
    /// added to; the directories above it are made; `--file-mode` sets its
    /// mode. Prints `wrote <n> byte(s) <file>`. Exit 0 written, 1 a file
    /// could not be read or written, 2 the call is wrong (--text and
    /// --from together, a mode that is none).
    File(verbs::WriteFile),
}

#[derive(Subcommand)]
enum CopyCmd {
    /// Copy a file to a name or into a directory.
    ///
    /// What `cp` did. `--target` is the copy's name, or a directory that
    /// is there (the copy keeps the source's name in it; a target ending
    /// in `/` must be one). The copy has the source's content and mode; a
    /// file that is there is replaced; the directories above a name are
    /// made. Prints `copied <source> to <target> (<n> byte(s))`. Exit 0
    /// copied, 1 the source cannot be read or the target not written, 2
    /// the call is wrong (the source is a directory: a tree is packed and
    /// unpacked, `aoex pkmg`).
    File(verbs::CopyFile),
    /// Copy a directory tree: to a new name, or into a directory.
    ///
    /// What `cp -r` and `cp -a` did. The tree is copied with every file's
    /// content, mode and times, every directory's mode and times, and
    /// links as links (a link's own times are not kept; an owner is the
    /// account's). `--target` not there = it becomes the copy (the
    /// directories above it are made); a directory that is there = the
    /// copy goes into it under the source's name, as `cp -r` does (one
    /// there already is copied over, file by file). Prints `copied <source>
    /// to <target> (<n> file(s), <n> directory(ies), <n> link(s), <n>
    /// byte(s))`. Exit 0 copied, 1 the source cannot be read, the target
    /// is a file or cannot be written, 2 the call is wrong (the source is
    /// a file: `copy file`; the target is inside the source).
    Directory(verbs::CopyDirectory),
}

#[derive(Subcommand)]
enum RemoveCmd {
    /// Remove a file.
    ///
    /// What `rm` did, for one file or link. A file that is not there is
    /// no error (`<file>: not there, nothing removed`, exit 0): a step
    /// run again is safe. A directory is refused — this command removes
    /// no tree. `--dry-run` removes nothing and says what would be
    /// removed. Prints `removed <file> (<n> byte(s))`. Exit 0 removed or
    /// not there, 1 it could not be removed, 2 the call is wrong (a
    /// directory).
    File(verbs::RemoveFile),
}

#[derive(Subcommand)]
enum DeleteCmd {
    /// Delete a directory tree with everything in it — the pair of `create
    /// directory`.
    ///
    /// What `rm -rf` did. A directory that is not there is no error
    /// (`<directory>: not there, nothing removed`, exit 0); a file or a
    /// link given is removed too (a link, never what it points to). `/`,
    /// an empty value and the account's home directory are refused.
    /// `--dry-run` removes nothing and says what would be removed. Prints
    /// `removed <directory> (<n> file(s), <n> directory(ies), <n> link(s),
    /// <n> byte(s))`. Exit 0 removed or not there, 1 it could not be
    /// removed, 2 the call is wrong (a refused directory).
    Directory(verbs::DeleteDirectory),
}

#[derive(Subcommand)]
enum CreateCmd {
    /// Make a directory, with the directories above it.
    ///
    /// What `mkdir -p` did. A directory that is there is no error
    /// (`<directory>: already there`). `--file-mode` sets its mode.
    /// Prints `created <directory>`. Exit 0 it is there now, 1 it could
    /// not be made (a file stands in its place), 2 the call is wrong.
    Directory(verbs::CreateDirectory),
    /// Make a random token: N bytes from the system's random source.
    ///
    /// What `openssl rand -hex N` and `openssl rand -base64 N` did: N
    /// random bytes (1 to 4096) from the operating system's source,
    /// written as hex (two digits a byte, the default), base64 (padded) or
    /// base64url (the URL-safe alphabet, unpadded).
    /// Without `--output-file` the token is the output — one line, as
    /// `openssl rand` printed it (`--output json`: `{"token": …}`); with
    /// it the token goes into the file (mode 0600, a newline at its end,
    /// the directories above it made; a file there is replaced) and one
    /// line says where, never the token. Exit 0 made, 1 the file could not
    /// be written, 2 the call is wrong (0 bytes, more than 4096).
    Token(verbs::CreateToken),
    /// Write a stand-in for an external program: it answers from a table and records its calls.
    ///
    /// What a scenario did with a script named `ssh` first on PATH. The
    /// stand-in is written into `--into` (the directory the case puts first
    /// on PATH) under the program's name; every call is recorded there and
    /// answered by the first entry of the `--answers` table (JSON: `[{"args":
    /// RE, "stdout": T, "stderr": T, "exit": N}]`) whose `args` expression
    /// matches the call's words, joined by spaces — an entry without `args`
    /// answers every call; no entry: exit 127. Written again, a stand-in
    /// starts with no calls. `check stand-in` counts them. Exit 0 written, 1
    /// it could not be, 2 the call is wrong (a path as the program, a table
    /// that is no list of answers).
    #[command(name = "stand-in")]
    StandIn(harness::CreateStandIn),
}

#[derive(Subcommand)]
enum ShowCmd {
    /// Print a file, or its first or last lines.
    ///
    /// What `cat`, `head -n` and `tail -n` did: the file's content on
    /// stdout as it is — whole, its first `--lines` lines or its last
    /// `--tail` lines (one of the two). Exit 0 printed, 1 the file cannot
    /// be read, 2 the call is wrong.
    File(verbs::ShowFile),
}

#[derive(Subcommand)]
enum FetchCmd {
    /// Send one HTTP request and print the answer's body, its status or its headers.
    ///
    /// What `curl` did in a scenario. One request — GET unless `--method`
    /// names another (POST where `--data`, `--data-file` or `--form` gives
    /// a body, as `curl -d`) —; a redirect is followed only with
    /// `--follow` (at most 10, `curl -L`); http:// is this command's
    /// own client (HTTP/1.1), https:// goes through `curl` where it is
    /// installed (`--tls-ca`, `--tls-cert`, `--tls-key`, `--http-version 2`
    /// are its flags). `--header` and `--header-file` add headers (the
    /// file's stay off the command line and are never printed, through
    /// curl too), `--query` adds URL-encoded parameters, `--user` basic
    /// authentication. `--print` says what goes to stdout: body (the
    /// default; with `--output-file` the body goes there and one line says
    /// `fetched <url>: status <n>, <n> byte(s) written to <file>`), status
    /// (the code alone, what `curl -s -o /dev/null -w '%{http_code}'`
    /// printed), headers, none; `--headers-file` keeps the status line and
    /// headers (`curl -D`). Exit 0 when the status is the one
    /// `--expect-status` names (any from 200 to 299 unless named; with
    /// `--print status` and no `--expect-status`, ANY status: a probe that
    /// reports the code does not fail on it), 1 when it is another — the
    /// message names both and begins the body — or nothing answered within
    /// `--timeout` (30s unless named), 2 when the call is wrong. A
    /// product's API has its own verb in its family; this one reads a
    /// stand-in, a health endpoint or a service under test.
    Url(verbs::FetchUrl),
}

#[derive(Subcommand)]
enum CheckCmd {
    /// Check that a package found exactly the changes made to the tree.
    ///
    /// Did the package find exactly the changes? The tree's change report
    /// (since its base, or `--mark` a mark) against the crawl diff the
    /// package recorded — its added, changed and deleted counts, read from the
    /// chain by `aoex pkmg report` (a chain in a directory or in a bucket;
    /// the package metadata pack's diff wrote them into). Exit 1 when
    /// they differ (an `unchanged` difference is noted, not failed: the
    /// crawl does not carry every entry the tree holds), 2 when the package
    /// recorded no diff (a full, or packed before the counts were recorded).
    /// A JSON report.
    Testdata(TdCheck),
    /// Check the lines of a text: one contains or matches, or exactly N do.
    ///
    /// What `grep -q`, `grep -c` and `wc -l` checked. The text is a file,
    /// or `-` = what is piped in. `--contains` looks for a text as it is
    /// typed, `--matches` for a regular expression; both given, one line
    /// must satisfy both. Without `--count` at least one line must;
    /// `--count N` wants exactly N such lines (`--count 0`: no line has
    /// it), and alone it is the number of lines of the text. Prints
    /// `<file>: <n> line(s) containing `<text>``. Exit 0 the check holds,
    /// 1 it does not — `check text failed: <file>: expected … found …` —
    /// or the text cannot be read, 2 the call is wrong (no check named, an
    /// expression that is none).
    Text(verbs::CheckText),
    /// Check a file: it is there, its size, mode, content or SHA-256.
    ///
    /// What `test -f | -d | -e | -s`, `stat`, `cmp` and `sha256sum`
    /// checked. Every check named must hold: `--exists` (true: a file, a
    /// directory or a link is there; false: nothing is), `--bytes` (its
    /// exact size), `--min-bytes` (1 = not empty), `--file-mode` (its
    /// permission bits), `--same-as` (another file's content, byte for
    /// byte), `--sha256`. Prints `<file>: is there, 6 byte(s), mode 0640`.
    /// Exit 0 every check holds, 1 one does not — `check file failed:
    /// <file>: expected … found …` names the first —, 2 the call is wrong
    /// (no check named).
    File(verbs::CheckFile),
    /// Check how an aoex command ends: its exit code, and what it prints.
    ///
    /// What `rc=0; aoex … || rc=$?; test "$rc" -eq 2` checked — a refusal
    /// is a result to test like any other. The command after `--` (on a
    /// card: the one value of `--command-line`) is run — an aoex command,
    /// nothing else; it must end with `--exit` (0
    /// unless named), and with `--contains` what it printed — stdout or
    /// stderr — must contain the text. Its output is not passed on: one
    /// line says the outcome, `--output json` carries exit, stdout and
    /// stderr. Exit 0 the check holds, 1 it does not — the message names
    /// both exit codes and shows what the command printed —, 2 the call
    /// is wrong (no command, no aoex command) or the command could not be
    /// started.
    Command(verbs::CheckCommand),
    /// Check a value: equal to, other than, above or below, empty or not.
    ///
    /// What `test "$a" = b`, `[ "$rc" -ne 0 ]`, `[ -n "$x" ]` and `[ -z
    /// "$x" ]` checked. Every check named must hold, and one must be
    /// named: `--eq` and `--ne` compare as numbers where both sides are
    /// integers (`007` = `7`), else as text; `--gt`, `--ge`, `--lt` and
    /// `--le` compare numbers (the value and the bound must be numbers);
    /// `--empty true | false`. An empty `--eq` … is no check (a card
    /// passes every flag): an empty value is checked with `--empty`.
    /// Prints `value "<v>": = "b", greater than 0, as expected`. Exit 0
    /// every check holds, 1 one does not — `check value failed: value
    /// "<v>": expected …, found "<v>"` —, 2 the call is wrong (no check
    /// named, a bound or a value compared as a number that is none).
    Value(verbs::CheckValue),
    /// Check an output against a golden file: the same, or the difference.
    ///
    /// What trycmd's and snapbox's snapshots checked. The output (a file,
    /// or `-` = what is piped in) must be the golden file's text, line for
    /// line, where `[..]` in a golden line matches any text and a golden
    /// line `...` any number of lines. `--redact EXPRESSION=TOKEN` replaces
    /// what changes from run to run (a time, an id, a path) in the output
    /// first. `--update true` — or `AO_GOLDEN_UPDATE=1` for every check of
    /// a run — writes the output into the golden file where it differs or
    /// is not there yet (the bless step; `--dry-run` says what it would
    /// write). Exit 0 it matches (or was written), 1 it differs — the
    /// message is a line diff, `-` the golden file, `+` the output —, 2
    /// the call is wrong.
    Output(harness::CheckOutput),
    /// Check the calls a stand-in recorded: how many, with which words.
    ///
    /// What ShellSpec's mocks and bats' stubs asserted. `--calls N` wants
    /// exactly N calls (0 = not called), without it at least one;
    /// `--args-contain T` counts only the calls whose words contain T.
    /// Exit 0 the check holds, 1 it does not — the message names the
    /// expected and the found count —, 2 the call is wrong.
    #[command(name = "stand-in")]
    StandIn(harness::CheckStandIn),
}

#[derive(Subcommand)]
enum EditCmd {
    /// Apply one edit step (1–10) to a scale tree.
    ///
    /// Apply ONE edit step to a tree written with `--scale`: each step is
    /// one kind of change a delta pack has to catch — content, a deletion,
    /// a move, a mode, a symlink target, an xattr, a hard link, new files,
    /// a touch (mtime only), a type change (`testdata steps` lists them). A
    /// chain of N packages is the base tree plus steps 1…N-1. Deterministic
    /// for the step and the seed. Prints `<target>: step N (kind): what`.
    Testdata(TdEdit),
}

/// WHAT IS DONE TO A TREE (user 2026-10-29: "create a command make-testdata
/// in util; then the command can be executed like aoex util make-testdata"):
/// the fixtures, the steps and the operations on a tree that is there —
/// what the generator runs (`testdata_op`). The demos' change steps, mark
/// and checks call these instead of the generator's script and
/// `ao-demo-check`. Every value may be given empty (a card passes every
/// flag): empty is "not given".
enum TestdataOp {
    Change(TdChange),
    Reset(TdTarget),
    Mark(TdMark),
    Report(TdReport),
    Check(TdCheck),
    Edit(TdEdit),
    Steps,
    Source(TdSource),
    Chain(TdChain),
    Policy(TdPolicy),
}

#[derive(clap::Args)]
struct TdEdit {
    /// The scale tree (made by `aoex util testdata --scale …`).
    #[arg(value_hint = clap::ValueHint::AnyPath, long, value_name = "TARGET")]
    target: String,
    /// The edit step, 1–10 (`testdata steps` lists them).
    #[arg(long = "edit-step", value_name = "EDIT_STEP")]
    edit_step: String,
    /// The seed the step draws from (empty = 20260902, the tree's default).
    #[arg(long, value_name = "SEED", default_value = "20260902")]
    seed: String,
}

#[derive(clap::Args)]
struct TdSource {
    /// The directory the fixture tree is written to (created when missing).
    #[arg(value_hint = clap::ValueHint::AnyPath, long, value_name = "TARGET")]
    target: String,
}

#[derive(clap::Args)]
struct TdChain {
    /// The directory the fixture tree is written to — the pack's source.
    #[arg(value_hint = clap::ValueHint::AnyPath, long, value_name = "SOURCE")]
    source: String,
    /// The chain the source is packed into (a new chain: a full).
    #[arg(value_hint = clap::ValueHint::AnyPath, long, value_name = "TARGET")]
    target: String,
    /// The pack's scratch (empty = `<target>.work`).
    #[arg(value_hint = clap::ValueHint::AnyPath, long, value_name = "WORK", default_value = "")]
    work: String,
}

#[derive(clap::Args)]
struct TdPolicy {
    /// The policy file written (its directory created when missing).
    #[arg(value_hint = clap::ValueHint::AnyPath, long, value_name = "TARGET")]
    target: String,
    /// The policy's name — its entry is `fs-<name>`.
    #[arg(long, value_name = "NAME")]
    name: String,
    /// The entry's source (empty = `/srv/<name>`).
    #[arg(value_hint = clap::ValueHint::AnyPath, long = "entry-source", value_name = "ENTRY_SOURCE", default_value = "")]
    entry_source: String,
    /// The entry's chain (empty = `/srv/chains/<name>`).
    #[arg(value_hint = clap::ValueHint::AnyPath, long = "entry-target", value_name = "ENTRY_TARGET", default_value = "")]
    entry_target: String,
}

#[derive(clap::Args)]
struct TdTarget {
    /// The test data tree (made by `aoex util testdata`).
    #[arg(value_hint = clap::ValueHint::AnyPath, long, value_name = "TARGET")]
    target: String,
}

#[derive(clap::Args)]
struct TdChange {
    /// The test data tree (made by `aoex util testdata`).
    #[arg(value_hint = clap::ValueHint::AnyPath, long, value_name = "TARGET")]
    target: String,
    /// The change step: modify (files grow, symlinks retargeted) · add (a new
    /// directory of files) · delete · rename (a directory and files) · attrs
    /// (modes and mtimes).
    #[arg(long = "data-step", value_name = "DATA_STEP", value_parser = ["modify", "add", "delete", "rename", "attrs"])]
    step: String,
    /// The round of change steps (empty = 1): a later round changes paths no
    /// earlier round touched, with a seed and a later mtime of its own.
    #[arg(long, value_name = "ROUND", default_value = "")]
    round: String,
}

#[derive(clap::Args)]
struct TdMark {
    /// The test data tree (made by `aoex util testdata`).
    #[arg(value_hint = clap::ValueHint::AnyPath, long, value_name = "TARGET")]
    target: String,
    /// The mark's name (letters, digits, `.`, `_`, `-`).
    #[arg(long, value_name = "MARK")]
    name: String,
}

#[derive(clap::Args)]
struct TdReport {
    /// The test data tree (made by `aoex util testdata`).
    #[arg(value_hint = clap::ValueHint::AnyPath, long, value_name = "TARGET")]
    target: String,
    /// Compare with this mark instead of the base (empty = the base).
    #[arg(long, value_name = "MARK", default_value = "")]
    mark: String,
}

#[derive(clap::Args)]
struct TdCheck {
    /// The test data tree the package was packed from.
    #[arg(value_hint = clap::ValueHint::AnyPath, long, value_name = "TARGET")]
    target: String,
    /// Compare with this mark instead of the base (empty = the base): the
    /// tree as the pack before this package saw it.
    #[arg(long, value_name = "MARK", default_value = "")]
    mark: String,
    /// The chain the package is in: a directory that contains a chain, or
    /// an object chain (`s3://<bucket>/<prefix>?endpoint=<url>`) — read
    /// through `aoex pkmg report`.
    #[arg(value_hint = clap::ValueHint::AnyPath, long, value_name = "CHAIN")]
    chain: String,
    /// The package (empty = the chain's head, the newest package).
    #[arg(long, value_name = "PACKAGE_ID", default_value = "")]
    package_id: String,
}

/// The generator's command line for a subcommand.
fn testdata_op_argv(op: &TestdataOp) -> Result<Vec<String>, String> {
    let must = |name: &str, v: &str| -> Result<String, String> {
        if v.trim().is_empty() {
            Err(format!("--{name} is a must"))
        } else {
            Ok(v.to_string())
        }
    };
    Ok(match op {
        TestdataOp::Change(c) => {
            let round = if c.round.trim().is_empty() { "1".to_string() } else { c.round.trim().to_string() };
            if !round.parse::<u32>().is_ok_and(|n| n >= 1) {
                return Err(format!("--round {round}: a whole number, 1 or more"));
            }
            vec![must("target", &c.target)?, "--change".into(), must("step", &c.step)?, "--round".into(), round]
        }
        TestdataOp::Reset(t) => vec![must("target", &t.target)?, "--reset".into()],
        TestdataOp::Mark(m) => vec![must("target", &m.target)?, "--mark".into(), must("name", &m.name)?],
        TestdataOp::Report(r) => report_argv(&r.target, &r.mark)?,
        TestdataOp::Check(c) => report_argv(&c.target, &c.mark)?,
        TestdataOp::Edit(e) => {
            let n = e.edit_step.trim();
            if !n.parse::<u32>().is_ok_and(|n| (1..=EDIT_STEPS).contains(&n)) {
                return Err(if n.is_empty() {
                    "--edit-step is a must".to_string()
                } else {
                    format!("--edit-step {n}: a whole number, 1 to {EDIT_STEPS}")
                });
            }
            let seed = if e.seed.trim().is_empty() { "20260902" } else { e.seed.trim() };
            if seed.parse::<u64>().is_err() {
                return Err(format!("--seed {seed}: a whole number"));
            }
            vec![must("target", &e.target)?, "--step".into(), n.to_string(), "--seed".into(), seed.to_string()]
        }
        TestdataOp::Steps => vec!["--steps".into()],
        // in-process, no generator
        TestdataOp::Source(_) | TestdataOp::Chain(_) | TestdataOp::Policy(_) => {
            return Err("in-process subcommand — not the generator's".into())
        }
    })
}

/// The edit steps the generator has (its `STEPS`; a unit test keeps the two
/// in step).
const EDIT_STEPS: u32 = 10;

/// `testdata source`: the standard fixture tree — the three files every
/// pack scenario starts from, the same bytes every time (every suite's
/// diffs depend on them). Idempotent: the files are rewritten in place.
fn make_source(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir.join("etc"))?;
    std::fs::write(dir.join("etc/a.conf"), b"alpha-content")?;
    std::fs::write(dir.join("etc/b.conf"), b"bravo-content")?;
    std::fs::write(dir.join("readme.txt"), b"hello ao\n")?;
    Ok(())
}

/// `testdata policy`: the document — header, one fs entry, every field
/// from the name (the source and chain default to `/srv/<name>` and
/// `/srv/chains/<name>`).
fn policy_text(name: &str, source: &str, target: &str) -> String {
    let source = if source.is_empty() { format!("/srv/{name}") } else { source.to_string() };
    let target = if target.is_empty() { format!("/srv/chains/{name}") } else { target.to_string() };
    format!(
        "name: {name}\n\
         description: \"Test protection — {name}\"\n\
         layers:\n  seal-signer: ao-protect-signer\n  seal-algorithm: ed25519\n\
         retention:\n  keep-days: 30\n\
         entries:\n- name: fs-{name}\n  kind: fs\n  source: {source}\n  target: {target}\n"
    )
}

/// The `aoex` a subcommand calls: `$AO_AOEX`, else `aoex` (on PATH).
fn aoex_command() -> String {
    std::env::var("AO_AOEX").ok().filter(|a| !a.trim().is_empty()).unwrap_or_else(|| "aoex".to_string())
}

/// An executable by that name: a path as it is, a bare name on PATH.
fn on_path(name: &str) -> Option<std::path::PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let exec = |p: &std::path::Path| p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    if name.contains('/') {
        let p = std::path::PathBuf::from(name);
        return exec(&p).then_some(p);
    }
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(name)).find(|p| exec(p))
}

/// The exit code of a finished child: its code, or 128 + the signal that
/// ended it (as a shell reports it).
fn exit_code(st: std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    st.code().or_else(|| st.signal().map(|s| 128 + s)).unwrap_or(1)
}

/// The fixtures that need no generator: `source`, `chain`, `policy`.
fn testdata_fixture(op: &TestdataOp) -> Option<i32> {
    let must = |cmd: &str, name: &str, v: &str| -> Result<(), i32> {
        if v.is_empty() {
            eprintln!("testdata {cmd}: --{name} is a must");
            Err(2)
        } else {
            Ok(())
        }
    };
    Some(match op {
        TestdataOp::Source(s) => {
            if let Err(c) = must("source", "target", &s.target) {
                return Some(c);
            }
            match make_source(std::path::Path::new(&s.target)) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("testdata source: {}: {e}", s.target);
                    1
                }
            }
        }
        TestdataOp::Policy(p) => {
            if let Err(c) = must("policy", "target", &p.target).and_then(|_| must("policy", "name", &p.name)) {
                return Some(c);
            }
            let path = std::path::Path::new(&p.target);
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                if let Err(e) = std::fs::create_dir_all(dir) {
                    eprintln!("testdata policy: {}: {e}", dir.display());
                    return Some(1);
                }
            }
            match std::fs::write(path, policy_text(&p.name, &p.entry_source, &p.entry_target)) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("testdata policy: {}: {e}", p.target);
                    1
                }
            }
        }
        TestdataOp::Chain(c) => {
            if let Err(code) = must("chain", "source", &c.source).and_then(|_| must("chain", "target", &c.target)) {
                return Some(code);
            }
            let aoex = aoex_command();
            let Some(aoex) = on_path(&aoex) else {
                eprintln!("testdata chain: no {aoex} on PATH — cannot build a chain");
                return Some(2);
            };
            if let Err(e) = make_source(std::path::Path::new(&c.source)) {
                eprintln!("testdata chain: {}: {e}", c.source);
                return Some(1);
            }
            let work = if c.work.is_empty() { format!("{}.work", c.target) } else { c.work.clone() };
            // --mode IS REQUIRED (user-ruled 2026-09-25): it names the card
            // the router runs, so it cannot default. A fixture chain starts
            // with a full.
            // THE PACK IS A CALL OF ITS OWN: a step that is this one command
            // carries the engine's marks for THIS command — the leaf mark
            // (AO_WF_STEP: "the family command of this step runs itself")
            // and, run as a single command, the compiled selector
            // (AO_RESOLVE=0, as <PREFIX>_COMPILED=1). Inherited, pkmg's
            // router took the pack for that leaf (the compiled `pack`
            // refused --inline) or resolved its card's steps compiled
            // (`chain.ready` has no compiled form). The shared router drops
            // the selectors for what it runs on another's behalf
            // (`clear_compiled_selectors`); this command has no router, so it
            // drops them here: the pack is called as a shell calls it — as it
            // was from the script step this command replaces.
            match std::process::Command::new(&aoex)
                // pack's musts (user-ruled 2026-11-21): the fixture tree and its chain are
                // directories on this host; the fixture writes no copy
                .args(["pkmg", "pack", "--mode", "full", "--source", &c.source, "--source-type", "fs", "--target", &c.target])
                .args(["--target-type", "fs", "--target-copy-policy", "none", "--work", &work, "--inline"])
                .env_remove("AO_WF_STEP")
                .env_remove("AO_RESOLVE")
                .env_remove("PKMG_COMPILED")
                .stdout(std::process::Stdio::null())
                .status()
            {
                Ok(st) => exit_code(st),
                Err(e) => {
                    eprintln!("testdata chain: run {}: {e}", aoex.display());
                    2
                }
            }
        }
        _ => return None,
    })
}

fn report_argv(target: &str, since: &str) -> Result<Vec<String>, String> {
    if target.trim().is_empty() {
        return Err("--target is a must".into());
    }
    let mut v = vec![target.to_string(), "--change-report".into()];
    if !since.trim().is_empty() {
        v.push("--since".into());
        v.push(since.trim().to_string());
    }
    Ok(v)
}

/// THE CRAWL DIFF A PACKAGE RECORDED: `pkmg.diff.added|changed|deleted|unchanged`
/// among the properties of its `source` section, written by pack's finalize
/// from its diff — READ BY THE CHAIN'S OWN READER, `aoex pkmg report --target
/// <chain> --package-id <id>` (its `diff`): a chain in a directory and a
/// chain in a bucket (`s3://…?endpoint=…`, read through pkcm's object-chain
/// store, its keys from the environment or `$AO_DATA/pkmg/s3-credentials`)
/// alike — util keeps no chain reader of its own. The package is `id`, or
/// the chain's head. Returns its id and the counts (`None` when it recorded
/// none).
fn package_diff(chain: &str, id: &str) -> Result<(String, Option<serde_json::Map<String, Value>>), String> {
    let aoex = aoex_command();
    let mut cmd = std::process::Command::new(&aoex);
    cmd.args(["pkmg", "report", "--target", chain]);
    if !id.trim().is_empty() {
        cmd.args(["--package-id", id.trim()]);
    }
    // the report is the JSON; the report's own messages stay on stderr
    let out = cmd
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(|e| format!("run {aoex} pkmg report: {e} — install ao-pkmg"))?;
    if !out.status.success() {
        return Err(format!("{aoex} pkmg report --target {chain} exited {} — no package{} to read there", out.status.code().unwrap_or(-1), if id.trim().is_empty() { String::new() } else { format!(" {}", id.trim()) }));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().rev().find(|l| l.trim_start().starts_with('{')).ok_or_else(|| format!("{aoex} pkmg report printed no report"))?;
    let report: Value = serde_json::from_str(line).map_err(|e| format!("the package report is no JSON: {e}"))?;
    diff_of_report(&report)
}

/// The package id and the recorded diff (`None` when none, or not all four
/// counts) of a `pkmg report`.
fn diff_of_report(report: &Value) -> Result<(String, Option<serde_json::Map<String, Value>>), String> {
    let pid = report.get("package_id").and_then(Value::as_str).ok_or("the package report names no package")?.to_string();
    let mut counts = serde_json::Map::new();
    if let Some(d) = report.get("diff").and_then(Value::as_object) {
        for k in ["added", "changed", "deleted", "unchanged"] {
            if let Some(n) = d.get(k).and_then(Value::as_u64) {
                counts.insert(k.into(), Value::from(n));
            }
        }
    }
    Ok((pid, (counts.len() == 4).then_some(counts)))
}

/// Compare the tree's change report with the package's recorded diff: the
/// JSON report and whether they agree (added, changed and deleted; an
/// unchanged difference is a note).
fn compare_diff(report: &Value, package_id: &str, recorded: &serde_json::Map<String, Value>, since: &str) -> (Value, bool) {
    let n = |v: Option<&Value>| v.and_then(Value::as_u64).unwrap_or(0);
    let mut differences = Vec::new();
    for k in ["added", "changed", "deleted"] {
        let (want, got) = (n(report.get(k)), n(recorded.get(k)));
        if want != got {
            differences.push(serde_json::json!({"count": k, "change_report": want, "package": got}));
        }
    }
    let (want_u, got_u) = (n(report.get("unchanged")), n(recorded.get("unchanged")));
    let ok = differences.is_empty();
    let mut notes = Vec::new();
    if want_u != got_u {
        notes.push(format!("unchanged {got_u} ≠ {want_u} (entries the crawl does not carry)"));
    }
    let out = serde_json::json!({
        "package_id": package_id,
        "since": if since.trim().is_empty() { Value::Null } else { Value::from(since.trim()) },
        "change_report": {"added": n(report.get("added")), "changed": n(report.get("changed")),
                          "deleted": n(report.get("deleted")), "unchanged": want_u},
        "package": recorded,
        "steps": report.get("steps").cloned().unwrap_or(Value::Null),
        "differences": differences,
        "notes": notes,
        "matches": ok,
    });
    (out, ok)
}

fn testdata_op(op: &TestdataOp) -> i32 {
    if let Some(code) = testdata_fixture(op) {
        return code;
    }
    let argv = match testdata_op_argv(op) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("testdata: {e}");
            return 2;
        }
    };
    let Some(g) = generator() else {
        eprintln!("testdata: {GENERATOR_MISSING}");
        return 2;
    };
    let TestdataOp::Check(c) = op else {
        return match generator_command(&g).args(&argv).status() {
            Ok(st) => exit_code(st),
            Err(e) => {
                eprintln!("testdata: run python3 {}: {e}", g.display());
                2
            }
        };
    };
    if c.chain.trim().is_empty() {
        eprintln!("testdata check: --chain is a must");
        return 2;
    }
    let out = match generator_command(&g).args(&argv).stderr(std::process::Stdio::inherit()).output() {
        Ok(o) if o.status.success() => o.stdout,
        Ok(o) => return exit_code(o.status),
        Err(e) => {
            eprintln!("testdata: run python3 {}: {e}", g.display());
            return 2;
        }
    };
    let report: Value = match serde_json::from_slice(&out) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("testdata check: the change report is no JSON: {e}");
            return 2;
        }
    };
    let (pid, recorded) = match package_diff(c.chain.trim(), &c.package_id) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("testdata check: {e}");
            return 2;
        }
    };
    let Some(recorded) = recorded else {
        eprintln!(
            "testdata check: package {pid} recorded no crawl diff (pkmg.diff.* in its package metadata) —              a full, or a delta packed before pack recorded its diff"
        );
        return 2;
    };
    let (rep, ok) = compare_diff(&report, &pid, &recorded, &c.mark);
    println!("{rep}");
    if !ok {
        eprintln!("testdata check: package {pid} did not find exactly the change steps' changes");
        return 1;
    }
    0
}

/// The generator's file in a `scripts/` directory of the util subtree.
const GENERATOR: &str = "make-testdata.py";
const GENERATOR_MISSING: &str = "the generator scripts/make-testdata.py is not found (AO_UTIL_SCRIPTS, \
     the util/scripts beside aoex-util, this checkout's scripts/, $AO_HOME/util/scripts) — install ao-util";

/// THE GENERATOR (`scripts/make-testdata.py`, the Python engine of
/// `testdata` — user-ruled 2026-11-14: no command on PATH, everything is
/// called as `aoex util …`): `$AO_UTIL_SCRIPTS`, then the util subtree this
/// binary is installed in (`$AO_HOME/util/bin/aoex-util` →
/// `$AO_HOME/util/scripts`), the checkout it was built from, and
/// `$AO_HOME/util/scripts`. The binary and its generator come from one
/// place, so a checkout's build never runs an installed generator.
fn generator() -> Option<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("AO_UTIL_SCRIPTS").filter(|d| !d.is_empty()) {
        dirs.push(d.into());
    }
    if let Some(bin) = std::env::current_exe()
        .ok()
        .map(|e| e.canonicalize().unwrap_or(e))
        .and_then(|e| e.parent().map(|d| d.to_path_buf()))
    {
        dirs.push(bin.join("../scripts"));
    }
    dirs.push(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts"));
    if let Some(h) = fndn_prim::place::home_given(&|k| std::env::var(k).ok()) {
        dirs.push(std::path::PathBuf::from(h).join("util/scripts"));
    }
    dirs.into_iter().map(|d| d.join(GENERATOR)).find(|p| p.is_file())
}

/// The generator run as it always ran (`#!/usr/bin/env python3`): the
/// `python3` on PATH, the user's site-packages included — PIL among them
/// makes the jpg files; without it they are written as png, a different
/// tree — and the script's own directory first on `sys.path`.
fn generator_command(g: &std::path::Path) -> std::process::Command {
    let mut c = std::process::Command::new("python3");
    c.arg(g);
    c
}

/// The scales of the every-type tree (the generator's `SCALES`).
const SCALES: [&str; 4] = ["tiny", "small", "demo", "big"];

/// The generator's command line for these arguments.
fn testdata_argv(a: &TestdataArgs) -> Result<Vec<String>, String> {
    let target = a.target.as_deref().unwrap_or("");
    if target.trim().is_empty() {
        return Err("--target is a must: the directory the tree is written to".into());
    }
    let truth = |name: &str, s: &str| -> Result<bool, String> {
        match s {
            "" | "false" | "no" | "0" => Ok(false),
            "true" | "yes" | "1" => Ok(true),
            o => Err(format!("--{name} {o}: true or false")),
        }
    };
    let num = |name: &str, s: &str| -> Result<(), String> {
        s.parse::<u64>().map(|_| ()).map_err(|_| format!("--{name} {s}: a whole number"))
    };
    // THE EVERY-TYPE TREE AT A SCALE: the generator's `--scale` mode — the
    // seed and clean apply, a volume layout parameter given is refused
    // (the card passes them all: empty, or the default, is "not given")
    let scale = a.scale.trim();
    if !scale.is_empty() {
        if !SCALES.contains(&scale) {
            return Err(format!("--scale {scale}: {}", SCALES.join(" | ")));
        }
        for (flag, val, default) in [
            ("size", &a.size, "1GB"),
            ("files", &a.files, ""),
            ("small-files", &a.small_files, ""),
            ("mix", &a.mix, ""),
            ("size-distribution", &a.size_distribution, ""),
            ("small-max", &a.small_max, ""),
            ("medium-max", &a.medium_max, ""),
            ("depth", &a.depth, ""),
            ("jobs", &a.jobs, ""),
            ("need-free-gb", &a.need_free_gb, ""),
            ("manifest", &a.manifest, ""),
        ] {
            if !val.is_empty() && val != default {
                return Err(format!("--{flag} lays out a volume tree: not with --scale"));
            }
        }
        if truth("keep", &a.keep)? || truth("adopt", &a.adopt)? {
            return Err("--keep and --adopt take a volume tree's manifest: not with --scale".into());
        }
        let seed = if a.seed.is_empty() { "20260902" } else { a.seed.as_str() };
        num("seed", seed)?;
        let mut v = vec![target.to_string(), "--scale".into(), scale.to_string(), "--seed".into(), seed.to_string()];
        if truth("clean", &a.clean)? {
            v.push("--clean".into());
        }
        return Ok(v);
    }
    let mut v = vec![target.to_string(), "--size".into(), if a.size.is_empty() { "1GB".into() } else { a.size.clone() }];
    // (this command's flag, the generator's flag, the value, a number?)
    for (flag, generator_flag, val, numeric) in [
        ("files", "files", &a.files, true),
        ("small-files", "small-files", &a.small_files, true),
        ("mix", "mix", &a.mix, false),
        ("size-distribution", "size-distribution", &a.size_distribution, false),
        ("small-max", "small-max", &a.small_max, false),
        ("medium-max", "medium-max", &a.medium_max, false),
        ("depth", "depth", &a.depth, true),
        ("seed", "seed", &a.seed, true),
        ("jobs", "jobs", &a.jobs, true),
        ("need-free-gb", "need-free-gb", &a.need_free_gb, true),
        ("manifest", "manifest", &a.manifest, false),
    ] {
        if val.is_empty() {
            continue;
        }
        if numeric {
            num(flag, val)?;
        }
        v.push(format!("--{generator_flag}"));
        v.push(val.clone());
    }
    if truth("keep", &a.keep)? {
        v.push("--keep".into());
    }
    if truth("clean", &a.clean)? {
        v.push("--clean".into());
    }
    if truth("adopt", &a.adopt)? {
        if truth("keep", &a.keep)? || truth("clean", &a.clean)? {
            return Err("--adopt takes the tree as it is: not with --keep or --clean".into());
        }
        v.push("--adopt".into());
    }
    Ok(v)
}

/// The tree operation a call names — `change | reset | mark | report |
/// check | edit testdata` or a `testdata` subcommand — else the call back.
fn tree_op(cmd: Cmd) -> Result<TestdataOp, Cmd> {
    Ok(match cmd {
        Cmd::Change(ChangeCmd::Testdata(c)) => TestdataOp::Change(c),
        Cmd::Reset(ResetCmd::Testdata(t)) => TestdataOp::Reset(t),
        Cmd::Mark(MarkCmd::Testdata(m)) => TestdataOp::Mark(m),
        Cmd::Report(ReportCmd::Testdata(r)) => TestdataOp::Report(r),
        Cmd::Check(CheckCmd::Testdata(c)) => TestdataOp::Check(c),
        Cmd::Edit(EditCmd::Testdata(e)) => TestdataOp::Edit(e),
        Cmd::Testdata(TestdataArgs { op: Some(op), .. }) => match op {
            TestdataCmd::Steps => TestdataOp::Steps,
            TestdataCmd::Source(s) => TestdataOp::Source(s),
            TestdataCmd::Chain(c) => TestdataOp::Chain(c),
            TestdataCmd::Policy(p) => TestdataOp::Policy(p),
        },
        other => return Err(other),
    })
}

fn testdata(a: &TestdataArgs) -> i32 {
    let argv = match testdata_argv(a) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("testdata: {e}");
            return 2;
        }
    };
    let Some(g) = generator() else {
        eprintln!("testdata: {GENERATOR_MISSING}");
        return 2;
    };
    match generator_command(&g).args(&argv).status() {
        Ok(st) => exit_code(st),
        Err(e) => {
            eprintln!("testdata: run python3 {}: {e}", g.display());
            2
        }
    }
}

#[derive(clap::Args)]
struct AssertArgs {
    /// JSON file to read, or `-` for stdin.
    #[arg(value_hint = clap::ValueHint::AnyPath, long)]
    file: String,
    /// Dotted path to the field: nested first, then a literal key that
    /// contains the dots. Empty selects the whole document.
    // (its value name is JSON_PATH: PATH is a filesystem path in the fleet
    // vocabulary)
    #[arg(long, value_name = "JSON_PATH", default_value = "")]
    path: String,
    /// The field must equal this, compared as text so `--eq true` and
    /// `--eq 3` read naturally against JSON bools and numbers. Empty =
    /// not checked.
    #[arg(long)]
    eq: Option<String>,
    /// The field must NOT equal this. Empty = not checked.
    #[arg(long)]
    ne: Option<String>,
    /// Numeric: the field must be >= this. Empty = not checked.
    #[arg(long)]
    ge: Option<f64>,
    /// Numeric: the field must be <= this. Empty = not checked.
    #[arg(long)]
    le: Option<f64>,
    /// The field's text must contain this substring. Empty = not checked.
    #[arg(long)]
    contains: Option<String>,
    /// The field must be an array or object of exactly this length.
    /// Empty = not checked.
    #[arg(long)]
    len: Option<usize>,
    /// The field must be present (`true`) or absent (`false`). Empty =
    /// not checked (the other comparisons need the field present).
    #[arg(long, num_args = 0..=1, default_missing_value = "true",
          action = clap::ArgAction::Set)]
    exists: Option<bool>,
    /// Exactly this many fields must match the path — a path with `*`,
    /// `[*]` or a filter `[?(@.state=='ok')]` selects several; every other
    /// comparison must hold for each. Empty = not checked.
    #[arg(long, value_name = "MATCH_COUNT")]
    count: Option<usize>,
    #[command(flatten)]
    retry: harness::Retry,
}

/// Walk a dotted path. Returns `None` for a missing field — distinct from a
/// field that is present and null, which `--exists` must be able to tell apart.
///
/// The nested reading comes first: every part is one step down. Where that
/// reading finds nothing, parts are read as ONE literal key that contains
/// dots — `net.rx.bytes` in a flat map of gauge names — at whichever level
/// the dotted key sits (`gauges.net.rx.bytes` finds it under `gauges` too).
fn lookup<'a>(doc: &'a Value, path: &str) -> Option<&'a Value> {
    if path.is_empty() {
        return Some(doc);
    }
    let parts: Vec<&str> = path.split('.').collect();
    walk(doc, &parts)
}

/// One level of [`lookup`]: the shortest key first (the nested reading), then
/// ever longer literal keys joined from the parts that follow. A key that is
/// there but leads nowhere does not end the search — the longer key is tried.
fn walk<'a>(cur: &'a Value, parts: &[&str]) -> Option<&'a Value> {
    if parts.is_empty() {
        return Some(cur);
    }
    if let Value::Array(a) = cur {
        // An array has indices only, never dotted keys.
        return walk(a.get(parts[0].parse::<usize>().ok()?)?, &parts[1..]);
    }
    (1..=parts.len()).find_map(|n| walk(cur.get(parts[..n].join("."))?, &parts[n..]))
}

/// Render a scalar the way a caller would write it on the command line: a
/// string unquoted, everything else as JSON. Without this, `--eq 1`
/// would have to be written `--eq '"1"'`.
fn as_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// A path with wildcards or filters (`items[*].id`, `items.*.state`,
/// `items[?(@.state=='ok')].id`, `items[2]`)? A plain dotted path keeps
/// [`lookup`]'s reading, the literal dotted key included.
fn is_query(path: &str) -> bool {
    path.contains('[') || path.split('.').any(|p| p == "*")
}

/// One step of a query path.
#[derive(Debug, PartialEq)]
enum Step {
    Key(String),
    Index(usize),
    All,
    /// `[?(@.k)]` (op None), `[?(@.k=='v')]`, `[?(@.k!=3)]`
    Filter(String, Option<(bool, String)>),
}

/// The steps of a query path, or why it is none.
fn steps(path: &str) -> Result<Vec<Step>, String> {
    let bad = |why: &str| format!("--path {path}: {why}");
    let mut out = Vec::new();
    let b = path.as_bytes();
    let mut i = 0;
    let mut name = String::new();
    let flush = |name: &mut String, out: &mut Vec<Step>| {
        if !name.is_empty() {
            out.push(if name == "*" { Step::All } else if let Ok(n) = name.parse::<usize>() { Step::Index(n) } else { Step::Key(std::mem::take(name)) });
            name.clear();
        }
    };
    while i < b.len() {
        match b[i] {
            b'.' => {
                flush(&mut name, &mut out);
                i += 1;
            }
            b'[' => {
                flush(&mut name, &mut out);
                let close = path[i..].find(']').map(|k| i + k).ok_or_else(|| bad("a `[` is not closed"))?;
                // a filter may hold `]` inside quotes: find the `)]` that ends it
                let (inner, next) = if path[i + 1..].starts_with("?(") {
                    let end = path[i..].find(")]").map(|k| i + k).ok_or_else(|| bad("a filter `[?(` is not closed by `)]`"))?;
                    (&path[i + 1..end + 1], end + 2)
                } else {
                    (&path[i + 1..close], close + 1)
                };
                let inner = inner.trim();
                if inner == "*" {
                    out.push(Step::All);
                } else if let Ok(n) = inner.parse::<usize>() {
                    out.push(Step::Index(n));
                } else if let Some(f) = inner.strip_prefix("?(").and_then(|f| f.strip_suffix(')')) {
                    let f = f.trim();
                    let f = f.strip_prefix("@.").ok_or_else(|| bad("a filter reads `@.field`"))?;
                    let (key, cmp) = if let Some((k, v)) = f.split_once("!=") {
                        (k, Some((false, v)))
                    } else if let Some((k, v)) = f.split_once("==") {
                        (k, Some((true, v)))
                    } else {
                        (f, None)
                    };
                    let unq = |v: &str| {
                        let v = v.trim();
                        v.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')).or_else(|| v.strip_prefix('"').and_then(|x| x.strip_suffix('"'))).unwrap_or(v).to_string()
                    };
                    out.push(Step::Filter(key.trim().to_string(), cmp.map(|(eq, v)| (eq, unq(v)))));
                } else if let Some(k) = inner.strip_prefix('\'').and_then(|k| k.strip_suffix('\'')) {
                    out.push(Step::Key(k.to_string()));
                } else {
                    return Err(bad(&format!("`[{inner}]` is no index, `*`, 'key' or filter `?(@.k=='v')`")));
                }
                i = next;
            }
            c => {
                name.push(c as char);
                i += 1;
            }
        }
    }
    flush(&mut name, &mut out);
    Ok(out)
}

/// Every field a path selects: one or none for a plain path, any number for
/// a query path.
fn query<'a>(doc: &'a Value, path: &str) -> Result<Vec<&'a Value>, String> {
    if !is_query(path) {
        return Ok(lookup(doc, path).into_iter().collect());
    }
    let mut cur = vec![doc];
    for step in steps(path)? {
        let mut next = Vec::new();
        for v in cur {
            match &step {
                Step::Key(k) => next.extend(v.get(k.as_str())),
                Step::Index(n) => next.extend(v.get(*n)),
                Step::All => match v {
                    Value::Array(a) => next.extend(a.iter()),
                    Value::Object(o) => next.extend(o.values()),
                    _ => {}
                },
                Step::Filter(k, cmp) => {
                    let items: Vec<&Value> = match v {
                        Value::Array(a) => a.iter().collect(),
                        Value::Object(o) => o.values().collect(),
                        _ => vec![],
                    };
                    next.extend(items.into_iter().filter(|it| match (lookup(it, k), cmp) {
                        (None, _) => false,
                        (Some(_), None) => true,
                        (Some(f), Some((eq, want))) => (as_text(f) == *want) == *eq,
                    }));
                }
            }
        }
        cur = next;
    }
    Ok(cur)
}

fn run(a: &AssertArgs) -> Result<(), verbs::Fail> {
    let wrong = |m: String| verbs::Fail { code: 2, message: m, json: None };
    let fails = |m: String| verbs::Fail { code: 1, message: m, json: Some(serde_json::json!({})) };
    if a.file == "-" && a.retry.given() {
        return Err(wrong("--retry-timeout needs a file: what is piped in is read once".into()));
    }
    // the path is read once, before any try: a wrong one is a wrong call
    if is_query(&a.path) {
        steps(&a.path).map_err(wrong)?;
    }
    let once = || -> Result<verbs::Done, verbs::Fail> {
        let raw = if a.file == "-" {
            std::io::read_to_string(std::io::stdin()).map_err(|e| fails(format!("read stdin: {e}")))?
        } else {
            std::fs::read_to_string(&a.file).map_err(|e| fails(format!("read {}: {e}", a.file)))?
        };
        let doc: Value = serde_json::from_str(&raw).map_err(|e| fails(format!("{} is not JSON: {e}", a.file)))?;
        check(a, &doc).map_err(fails)?;
        Ok(verbs::Done { line: String::new(), json: serde_json::json!({}) })
    };
    harness::retry(&a.retry, once).map(|_| ())
}

/// The comparisons of `assert` on a document read.
fn check(a: &AssertArgs, doc: &Value) -> Result<(), String> {
    let found = query(doc, &a.path)?;
    let where_ = if a.path.is_empty() { "<document>" } else { &a.path };

    if let Some(want) = a.count {
        if found.len() != want {
            return Err(format!("{where_}: expected {want} field(s), found {}", found.len()));
        }
    }
    if let Some(want) = a.exists {
        let is = !found.is_empty();
        return if is == want {
            Ok(())
        } else if want {
            Err(format!("{where_}: expected to exist, but it is absent"))
        } else {
            Err(format!("{where_}: expected to be absent, but it is {}", as_text(found[0])))
        };
    }
    let compared = a.eq.is_some() || a.ne.is_some() || a.ge.is_some() || a.le.is_some() || a.contains.is_some() || a.len.is_some();
    if found.is_empty() {
        return if a.count.is_some() && !compared { Ok(()) } else { Err(format!("{where_}: no such field")) };
    }
    let many = found.len() > 1 || is_query(&a.path);
    for (i, v) in found.iter().enumerate() {
        let at = if many { format!("{where_} (match {i})") } else { where_.to_string() };
        compare(a, v, &at)?;
    }
    Ok(())
}

/// The comparisons on one field.
fn compare(a: &AssertArgs, v: &Value, where_: &str) -> Result<(), String> {
    let got = as_text(v);
    if let Some(want) = &a.eq {
        if &got != want {
            return Err(format!("{where_}: expected `{want}`, found `{got}`"));
        }
    }
    if let Some(want) = &a.ne {
        if &got == want {
            return Err(format!("{where_}: expected anything but `{want}`"));
        }
    }
    if let Some(min) = a.ge {
        let n = v.as_f64().ok_or_else(|| format!("{where_}: `{got}` is not a number"))?;
        if n < min {
            return Err(format!("{where_}: expected >= {min}, found {n}"));
        }
    }
    if let Some(max) = a.le {
        let n = v.as_f64().ok_or_else(|| format!("{where_}: `{got}` is not a number"))?;
        if n > max {
            return Err(format!("{where_}: expected <= {max}, found {n}"));
        }
    }
    if let Some(sub) = &a.contains {
        if !got.contains(sub.as_str()) {
            return Err(format!("{where_}: expected to contain `{sub}`, found `{got}`"));
        }
    }
    if let Some(want) = a.len {
        let n = match v {
            Value::Array(x) => x.len(),
            Value::Object(x) => x.len(),
            _ => return Err(format!("{where_}: `{got}` has no length")),
        };
        if n != want {
            return Err(format!("{where_}: expected length {want}, found {n}"));
        }
    }
    Ok(())
}

/// `gen-specs-cli` — the CLI surface spec (`specs/run/cli/cli.yaml`) from the
/// live clap tree, the policy verbs included as the man pages carry them
/// (user-ruled 2026-10-28: every family with a CLI has a cli.yaml, and with
/// it at least a minimal GUI showing that CLI).
fn gen_specs_cli(out: &std::path::Path) -> Result<(), String> {
    use clap::CommandFactory;
    let cmd = command_spec::clap_bridge::with_policy(Cli::command(), "util");
    let spec = command_spec::clap_bridge::dump(&cmd, "util", "aoex-util", false);
    let head = "\
# `util` — CLI surface spec: the valid commands at every level (a
# level's children live under its `commands:` wrapper) and every
# parameter (help/type/default/env/possible values).
# Generated by the binary's gen-specs-cli verb from the live clap tree —
# the Rust source stays the single definition. Regenerate after any CLI
# surface change (like gen-man).
";
    let yaml = spec.to_spec_yaml().map_err(|e| e.to_string())?;
    let yaml = command_spec::stamp_kind_markers(&yaml, &[], &[]);
    if let Some(parent) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(out, format!("{head}{yaml}")).map_err(|e| e.to_string())?;
    println!("wrote {}", out.display());
    Ok(())
}


fn gen_man(out: &std::path::Path) -> Result<(), String> {
    use clap::CommandFactory;
    std::fs::create_dir_all(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let cmd = command_spec::clap_bridge::with_policy(Cli::command(), "util");
    let write = |name: &str, c: &clap::Command| -> Result<(), String> {
        let mut buf = Vec::new();
        clap_mangen::Man::new(c.clone())
            .render(&mut buf)
            .map_err(|e| format!("render {name}: {e}"))?;
        std::fs::write(out.join(format!("{name}.1")), buf)
            .map_err(|e| format!("write {name}.1: {e}"))
    };
    write("aoex-util", &cmd)?;
    // a hidden verb (gen-specs-cli, the generator seam) has no page; a
    // command's subcommands have theirs (the policy's set | get, testdata's
    // change | reset | mark | report | check)
    for sub in cmd.get_subcommands().filter(|s| !s.is_hide_set()) {
        write(&format!("aoex-util-{}", sub.get_name()), sub)?;
        for s in sub.get_subcommands().filter(|s| !s.is_hide_set() && s.get_name() != "help") {
            write(&format!("aoex-util-{}-{}", sub.get_name(), s.get_name()), s)?;
        }
    }
    Ok(())
}

/// THE READS whose verb is no read (the dry-run registry's
/// reads of util, ao-ao specs/catalogs/dry-run.yaml): under the dry run's
/// latch they run — an assertion reported as not run would pass silently.
const READS: &[&str] = &["assert", "acquire port", "wait"];

/// THE COMMANDS THE SHARED SWEEP PARSES (`--flag ""` = not given, so their
/// numbers and switches are typed): the file, check, wait and fetch verbs.
/// Not `assert` (an empty value IS its comparison: `--ne ""`) and not the
/// test data verbs (they read an empty value themselves).
const SWEPT: &[&str] = &["write", "copy", "remove", "delete", "create", "show", "wait", "fetch", "check text", "check file", "check command", "check output", "check stand-in"];

/// Is the call (in the parser's order) one of [`SWEPT`]?
fn swept(argv: &[std::ffi::OsString]) -> bool {
    let mut words = argv.iter().filter_map(|a| a.to_str()).take_while(|a| *a != "--").filter(|a| !a.starts_with('-'));
    let (first, second) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    SWEPT.iter().any(|c| *c == first || *c == format!("{first} {second}"))
}

/// THE COMMAND THAT WAS RENAMED to the word of its pair (`create directory`
/// … `delete directory`: what AO makes, AO deletes — the fleet's rule, op/ao
/// docs/md/commands.md). The old name runs as an alias for one release and
/// says the new one; the call is rewritten before anything reads it.
const RENAMED_COMMANDS: &[(&[&str; 2], &[&str; 2])] = &[(&["remove", "directory"], &["delete", "directory"])];

/// The call with a renamed command's old words replaced by today's — the
/// command first, or after `run` / `help`, in either syntax order; one line
/// on stderr names the new command.
fn renamed(mut argv: Vec<std::ffi::OsString>) -> Vec<std::ffi::OsString> {
    let at = usize::from(matches!(argv.first().and_then(|a| a.to_str()), Some("run" | "help")));
    let word = |i: usize| argv.get(i).and_then(|a| a.to_str()).unwrap_or("");
    let (a, b) = (word(at), word(at + 1));
    if let Some((old, new)) = RENAMED_COMMANDS.iter().find(|(old, _)| (old[0] == a && old[1] == b) || (old[0] == b && old[1] == a)) {
        eprintln!("util: `{}` is `aoex util {}` now — the old name is an alias for this release only", old.join(" "), new.join(" "));
        argv.splice(at..at + 2, new.iter().map(std::ffi::OsString::from));
    }
    argv
}

/// The hidden call of a stand-in, read by hand: `--program P --into D -- WORDS…`.
fn answer_stand_in_call(args: &[String]) -> i32 {
    let (mut program, mut into, mut i) = (String::new(), String::new(), 0);
    while i < args.len() {
        match args[i].as_str() {
            "--program" if i + 1 < args.len() => { program = args[i + 1].clone(); i += 2; }
            "--into" if i + 1 < args.len() => { into = args[i + 1].clone(); i += 2; }
            "--" => { i += 1; break; }
            other => { eprintln!("answer-stand-in: unexpected `{other}`"); return 2; }
        }
    }
    if program.is_empty() || into.is_empty() {
        eprintln!("answer-stand-in: --program and --into are needed");
        return 2;
    }
    harness::answer_stand_in(&harness::AnswerStandIn { program, into, args: args[i..].to_vec() })
}

fn main() {
    // the release this binary was built from: `--version`, `info`, the GUI
    command_spec::release_main!();
    // A STAND-IN'S CALL (`create stand-in` writes the script that makes it):
    // its words are the replaced program's, never parsed as this CLI's —
    // `answer-stand-in --program P --into D -- WORDS…`, no command of the
    // surface (no man page, no card)
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if raw.first().map(String::as_str) == Some("answer-stand-in") {
        std::process::exit(answer_stand_in_call(&raw[1..]));
    }
    // NOT `parse_nested_help`: that sweep drops `--flag ""` as "not given"
    // (the card-default rule), and for `assert` an empty string IS the
    // comparison — `--ne ""` says "not empty" (the classify and the
    // not-wired scenarios asserted nothing, then refused, 2026-09-20).
    let cmd = command_spec::clap_bridge::nested_help(<Cli as clap::CommandFactory>::command()).no_binary_name(true);
    // TWO SYNTAX ORDERS: a call in the other order (`testdata change`) in
    // the parser's (`change testdata`) — before anything reads it
    let argv = command_spec::clap_bridge::syntax_ordered(&cmd, renamed(std::env::args_os().skip(1).collect()));
    // THE OLD SPELLINGS (the registry's aliases: --since → --mark): rewritten
    // with a warning; the renamed variables handed over (command_spec::params)
    let argv = command_spec::params::rewrite_for_parser(&cmd, argv);
    // the fleet policy: set | get policy, --policy P | none, the default policy
    let argv = command_spec::clap_bridge::policy_args(&cmd, argv);
    // THE DRY RUN'S LATCH (AO_DRY_RUN, command_spec::dry_run): a change
    // with no dry run of its own is reported, not run; a read runs — the
    // assertions among them (READS) too, so an `assert` under the latch
    // still fails on a false assertion
    command_spec::dry_run::declare_reads(READS);
    let argv = command_spec::clap_bridge::dry_run_taken(&cmd, argv);
    // A VALUE MAY BEGIN WITH `-` (an id, an offset, a number): handed to
    // clap as a value (command_spec::clap_bridge::hyphen_values)
    // …and for the file, check, wait and fetch verbs AN EMPTY VALUE IS "NOT
    // GIVEN" (the card rule: a card passes every flag) — the shared sweep,
    // which ends with the same hyphen pass
    let argv = if swept(&argv) {
        command_spec::clap_bridge::sweep_argv(&cmd, argv).unwrap_or_else(|e| {
            eprintln!("aoex util: {e}");
            std::process::exit(2)
        })
    } else {
        command_spec::clap_bridge::hyphen_values(&cmd, argv)
    };
    let mut matches = command_spec::clap_bridge::policy_defaults(cmd, &argv).get_matches_from(argv);
    let cli = <Cli as clap::FromArgMatches>::from_arg_matches_mut(&mut matches).unwrap_or_else(|e| e.exit());
    // what is done to a test data tree (verb first: `change testdata`), and
    // the fixtures
    let cli = match tree_op(cli.command) {
        Ok(op) => std::process::exit(testdata_op(&op)),
        Err(command) => Cli { command },
    };
    let args = match &cli.command {
        Cmd::GenMan { out } => {
            if let Err(e) = gen_man(out) {
                eprintln!("gen-man: {e}");
                std::process::exit(1);
            }
            return;
        }
        Cmd::Testdata(t) => std::process::exit(testdata(t)),
        // taken by tree_op above
        Cmd::Change(_) | Cmd::Reset(_) | Cmd::Mark(_) | Cmd::Report(_) | Cmd::Check(CheckCmd::Testdata(_)) | Cmd::Edit(_) => unreachable!(),
        Cmd::PrvdSnap(a) => std::process::exit(prvd("snap", &a.program_args)),
        Cmd::PrvdSbatch(a) => std::process::exit(prvd("sbatch", &a.program_args)),
        Cmd::GenSpecsCli { out } => {
            if let Err(e) = gen_specs_cli(out) {
                eprintln!("gen-specs-cli: {e}");
                std::process::exit(1);
            }
            return;
        }
        Cmd::Acquire(AcquireCmd::Port(p)) => match ports::acquire(p.count, &p.protocol, p.hold_secs, &ports::claims_dir()) {
            Ok(v) => {
                println!("{}", v.iter().map(u16::to_string).collect::<Vec<_>>().join(" "));
                return;
            }
            Err(e) => {
                eprintln!("acquire port: {e}");
                std::process::exit(1);
            }
        },
        Cmd::Write(WriteCmd::File(a)) => std::process::exit(verbs::finish("write file", a.output, verbs::write_file(a))),
        Cmd::Copy(CopyCmd::File(a)) => std::process::exit(verbs::finish("copy file", a.output, verbs::copy_file(a))),
        Cmd::Remove(RemoveCmd::File(a)) => std::process::exit(verbs::finish("remove file", a.output, verbs::remove_file(a))),
        Cmd::Create(CreateCmd::Directory(a)) => std::process::exit(verbs::finish("create directory", a.output, verbs::create_directory(a))),
        Cmd::Show(ShowCmd::File(a)) => std::process::exit(verbs::show_file(a)),
        Cmd::Check(CheckCmd::Text(a)) => std::process::exit(verbs::finish("check text", a.output, verbs::check_text(a))),
        Cmd::Check(CheckCmd::File(a)) => std::process::exit(verbs::finish("check file", a.output, verbs::check_file(a))),
        Cmd::Check(CheckCmd::Output(a)) => std::process::exit(verbs::finish("check output", a.output, harness::check_output(a))),
        Cmd::Check(CheckCmd::StandIn(a)) => std::process::exit(verbs::finish("check stand-in", a.output, harness::check_stand_in(a))),
        Cmd::Create(CreateCmd::StandIn(a)) => std::process::exit(verbs::finish("create stand-in", a.output, harness::create_stand_in(a))),
        Cmd::Check(CheckCmd::Value(a)) => std::process::exit(verbs::finish("check value", a.output, verbs::check_value(a))),
        Cmd::Copy(CopyCmd::Directory(a)) => std::process::exit(verbs::finish("copy directory", a.output, verbs::copy_directory(a))),
        Cmd::Delete(DeleteCmd::Directory(a)) => std::process::exit(verbs::finish("delete directory", a.output, verbs::delete_directory(a))),
        Cmd::Create(CreateCmd::Token(a)) => std::process::exit(verbs::finish("create token", a.output, verbs::create_token(a))),
        Cmd::Check(CheckCmd::Command(a)) => std::process::exit(verbs::finish("check command", a.output, verbs::check_command(a, &aoex_command()))),
        Cmd::Wait(a) => std::process::exit(verbs::finish("wait", a.output, verbs::wait(a))),
        Cmd::Fetch(FetchCmd::Url(a)) => std::process::exit(verbs::fetch_url(a)),
        Cmd::Assert(a) => a,
    };
    // A comparison must be named. Without this an `assert` with no predicate
    // would exit 0 and look like a passing check while asserting nothing —
    // the vacuous-assertion failure mode, made structural.
    let named = [
        args.eq.is_some(), args.ne.is_some(), args.ge.is_some(),
        args.le.is_some(), args.contains.is_some(), args.len.is_some(),
        args.exists.is_some(), args.count.is_some(),
    ]
    .iter()
    .filter(|x| **x)
    .count();
    if named == 0 {
        eprintln!(
            "assert: no comparison given — name one of \
             --eq/--ne/--ge/--le/--contains/--len/--exists/--count, \
             or the check would pass without asserting anything"
        );
        std::process::exit(2);
    }
    if let Err(e) = run(args) {
        if e.code == 2 {
            eprintln!("assert: {}", e.message);
        } else {
            eprintln!("assert failed: {}", e.message);
        }
        std::process::exit(e.code);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// `remove directory` is `delete directory`: the old words are rewritten, in
    /// both orders and after `help`; `remove file` and every other call stay.
    #[test]
    fn the_old_name_of_delete_directory_is_rewritten() {
        let v = |a: &[&str]| a.iter().map(std::ffi::OsString::from).collect::<Vec<_>>();
        assert_eq!(renamed(v(&["remove", "directory", "--directory", "/x"])), v(&["delete", "directory", "--directory", "/x"]));
        assert_eq!(renamed(v(&["directory", "remove", "--directory", "/x"])), v(&["delete", "directory", "--directory", "/x"]));
        assert_eq!(renamed(v(&["help", "remove", "directory"])), v(&["help", "delete", "directory"]));
        for stays in [&["remove", "file", "--file", "f"][..], &["delete", "directory", "--directory", "d"], &["remove"], &[]] {
            assert_eq!(renamed(v(stays)), v(stays), "{stays:?}");
        }
        let cmd = <Cli as clap::CommandFactory>::command().no_binary_name(true);
        assert!(cmd.clone().try_get_matches_from(["delete", "directory", "--directory", "d"]).is_ok());
        assert!(cmd.clone().try_get_matches_from(["remove", "directory", "--directory", "d"]).is_err(), "no command of the parser any more");
        assert!(cmd.clone().try_get_matches_from(["remove", "file", "--file", "f"]).is_ok());
    }

    /// MAKE A FILE THIS TEST WROTE RUNNABLE, without "Text file busy": a file
    /// written by this process is, for a moment, open for writing in every child
    /// another test's thread forks just then (the descriptor is closed at that
    /// child's exec, not at its fork) — and running a file someone holds open for
    /// writing is ETXTBSY. So the file that is run is a fresh copy a child process
    /// (`install`) writes and this process only renames into place: no process of
    /// this test ever holds the executable open for writing.
    fn make_executable(path: impl AsRef<std::path::Path>) {
        let path = path.as_ref();
        let mut fresh = path.as_os_str().to_owned();
        fresh.push(".fresh");
        let st = std::process::Command::new("install").args(["-m", "755"]).arg(path).arg(&fresh).status().expect("run install");
        assert!(st.success(), "install {} failed", path.display());
        std::fs::rename(&fresh, path).unwrap();
    }

    fn args(path: &str) -> AssertArgs {
        AssertArgs {
            file: String::new(), path: path.into(), eq: None, ne: None,
            ge: None, le: None, contains: None, len: None, exists: None,
            count: None, retry: harness::Retry::default(),
        }
    }

    // tests: assert
    #[test]
    fn dotted_path_falls_back_to_a_literal_dotted_key() {
        // A flat map of gauge names, as `--emit gauges` prints it.
        let d = json!({"net.rx.bytes": 42, "host.up": 1, "_meta": {"source": "snmp"}});
        assert_eq!(lookup(&d, "net.rx.bytes").map(as_text).as_deref(), Some("42"));
        assert_eq!(lookup(&d, "host.up").map(as_text).as_deref(), Some("1"));
        assert_eq!(lookup(&d, "_meta.source").map(as_text).as_deref(), Some("snmp"));
        assert_eq!(lookup(&d, "net.tx.bytes"), None);
        assert_eq!(lookup(&d, "net.rx"), None, "a prefix of a flat key is no field");
        // The dotted key under a nested object, and a path that goes on below it.
        let d = json!({"gauges": {"net.rx.bytes": {"value": 7, "per.if": [3, 4]}}});
        assert_eq!(lookup(&d, "gauges.net.rx.bytes.value").map(as_text).as_deref(), Some("7"));
        assert_eq!(lookup(&d, "gauges.net.rx.bytes.per.if.1").map(as_text).as_deref(), Some("4"));
        assert_eq!(lookup(&d, "gauges.net.rx.bytes.nope"), None);
    }

    // tests: assert
    #[test]
    fn nested_path_wins_over_a_literal_dotted_key() {
        let d = json!({"a": {"b": "nested"}, "a.b": "flat"});
        assert_eq!(lookup(&d, "a.b").map(as_text).as_deref(), Some("nested"));
        // The nested reading dead-ends (`a` has no `c`): the literal key is read.
        let d = json!({"a": {"b": 1}, "a.c": "flat"});
        assert_eq!(lookup(&d, "a.c").map(as_text).as_deref(), Some("flat"));
        // A null at the end of the nested path is PRESENT — it still wins.
        let d = json!({"a": {"b": null}, "a.b": "flat"});
        assert_eq!(lookup(&d, "a.b"), Some(&Value::Null));
        // An array takes indices only.
        let d = json!({"a": [{"x.y": 5}]});
        assert_eq!(lookup(&d, "a.0.x.y").map(as_text).as_deref(), Some("5"));
        assert_eq!(lookup(&d, "a.x.y"), None);
    }

    // tests: assert
    #[test]
    fn dotted_path_walks_objects_and_array_indices() {
        let d = json!({"a": {"b": [10, 20, {"c": "hit"}]}});
        assert_eq!(lookup(&d, "a.b.2.c").map(as_text).as_deref(), Some("hit"));
        assert_eq!(lookup(&d, "a.b.1").map(as_text).as_deref(), Some("20"));
        assert_eq!(lookup(&d, "a.nope"), None);
        // The whole document, for asserting on a top-level array.
        assert!(lookup(&d, "").is_some());
    }

    // tests: assert
    #[test]
    fn scalars_render_as_a_caller_would_type_them() {
        // A string unquoted so `--eq 1` works; a bool and a number
        // as JSON so `--eq true` and `--eq 3` do too.
        assert_eq!(as_text(&json!("1")), "1");
        assert_eq!(as_text(&json!(true)), "true");
        assert_eq!(as_text(&json!(3)), "3");
    }

    fn td(target: &str) -> TestdataArgs {
        TestdataArgs {
            op: None,
            target: Some(target.into()), scale: String::new(), size: "1GB".into(), files: String::new(), small_files: String::new(),
            mix: String::new(), size_distribution: String::new(), small_max: String::new(),
            medium_max: String::new(), depth: String::new(), seed: "20260902".into(), jobs: String::new(),
            keep: "false".into(), clean: "false".into(), adopt: "false".into(), need_free_gb: String::new(), manifest: String::new(),
        }
    }

    #[test]
    fn testdata_empty_values_are_not_given() {
        // a card passes every flag; the empty ones must not reach the generator
        let v = testdata_argv(&td("/x")).unwrap();
        assert_eq!(v, ["/x", "--size", "1GB", "--seed", "20260902"]);
    }

    #[test]
    fn testdata_passes_the_layout() {
        let mut a = td("/x");
        a.files = "60000".into();
        a.mix = "office=3".into();
        a.keep = "true".into();
        let v = testdata_argv(&a).unwrap();
        assert!(v.windows(2).any(|w| w == ["--files", "60000"]));
        assert!(v.windows(2).any(|w| w == ["--mix", "office=3"]));
        assert!(v.contains(&"--keep".to_string()) && !v.contains(&"--clean".to_string()));
    }

    #[test]
    fn testdata_refuses_what_it_cannot_pass() {
        assert!(testdata_argv(&td("")).is_err(), "the target is a must");
        let mut a = td("/x");
        a.files = "many".into();
        assert!(testdata_argv(&a).unwrap_err().contains("--files"), "the error names this command's flag");
        let mut a = td("/x");
        a.keep = "maybe".into();
        assert!(testdata_argv(&a).is_err());
        let mut a = td("/x");
        a.adopt = "true".into();
        assert!(testdata_argv(&a).unwrap().contains(&"--adopt".to_string()));
        a.clean = "true".into();
        assert!(testdata_argv(&a).is_err(), "adopt keeps the tree: no clean");
    }

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        use clap::Parser;
        Cli::try_parse_from(std::iter::once("aoex-util").chain(args.iter().copied()))
    }

    #[test]
    fn testdata_subcommands_parse_without_the_layout() {
        let c = parse(&["change", "testdata", "--target", "/t", "--data-step", "rename", "--round", "2"]).unwrap();
        let op = tree_op(c.command).ok().expect("a tree operation");
        assert_eq!(testdata_op_argv(&op).unwrap(), ["/t", "--change", "rename", "--round", "2"]);
        // a card passes every flag, empty ones too
        let c = parse(&["change", "testdata", "--target", "/t", "--data-step", "add", "--round", ""]).unwrap();
        let op = tree_op(c.command).ok().expect("a tree operation");
        assert_eq!(testdata_op_argv(&op).unwrap(), ["/t", "--change", "add", "--round", "1"]);
        assert!(parse(&["change", "testdata", "--target", "/t", "--data-step", "shuffle"]).is_err(), "five steps only");
        let c = parse(&["report", "testdata", "--target", "/t", "--mark", ""]).unwrap();
        let op = tree_op(c.command).ok().expect("a tree operation");
        assert_eq!(testdata_op_argv(&op).unwrap(), ["/t", "--change-report"]);
        let c = parse(&["mark", "testdata", "--target", "/t", "--name", "delta-1"]).unwrap();
        let op = tree_op(c.command).ok().expect("a tree operation");
        assert_eq!(testdata_op_argv(&op).unwrap(), ["/t", "--mark", "delta-1"]);
        let c = parse(&["reset", "testdata", "--target", "/t"]).unwrap();
        let op = tree_op(c.command).ok().expect("a tree operation");
        assert_eq!(testdata_op_argv(&op).unwrap(), ["/t", "--reset"]);
        // generating still needs its target; a subcommand does not take the layout
        assert!(parse(&["testdata"]).is_err());
        assert!(parse(&["testdata", "--size", "1GB", "reset", "--target", "/t"]).is_err());
        let c = parse(&["testdata", "--target", "/t", "--size", "2GB"]).unwrap();
        let Cmd::Testdata(t) = c.command else { panic!() };
        assert!(t.op.is_none() && testdata_argv(&t).unwrap()[..3] == ["/t", "--size", "2GB"]);
    }

    /// The other order (`testdata change`) is the command (`change testdata`).
    #[test]
    fn the_other_order_is_the_command() {
        let cmd = <Cli as clap::CommandFactory>::command().no_binary_name(true);
        let v = |a: &[&str]| a.iter().map(std::ffi::OsString::from).collect::<Vec<_>>();
        for verb in ["change", "reset", "mark", "report", "check", "edit"] {
            assert_eq!(command_spec::clap_bridge::syntax_ordered(&cmd, v(&["testdata", verb, "--target", "/t"])), v(&[verb, "testdata", "--target", "/t"]), "{verb}");
        }
        assert_eq!(command_spec::clap_bridge::syntax_ordered(&cmd, v(&["testdata", "steps"])), v(&["testdata", "steps"]));
    }

    #[test]
    fn testdata_scale_is_the_every_type_tree() {
        let mut a = td("/x");
        a.scale = "tiny".into();
        a.seed = "7".into();
        a.clean = "true".into();
        assert_eq!(testdata_argv(&a).unwrap(), ["/x", "--scale", "tiny", "--seed", "7", "--clean"]);
        // the card passes every flag: the defaults and empties are "not given"
        a.clean = "false".into();
        a.seed = "20260902".into();
        assert_eq!(testdata_argv(&a).unwrap(), ["/x", "--scale", "tiny", "--seed", "20260902"]);
        a.scale = "huge".into();
        assert!(testdata_argv(&a).unwrap_err().contains("--scale"));
        // a volume layout given is refused, naming the flag
        let given: [(fn(&mut TestdataArgs), &str); 4] = [
            (|a| a.size = "20GB".into(), "--size"),
            (|a| a.files = "100".into(), "--files"),
            (|a| a.manifest = "/m".into(), "--manifest"),
            (|a| a.keep = "true".into(), "--keep"),
        ];
        for (set, flag) in given {
            let mut a = td("/x");
            a.scale = "small".into();
            set(&mut a);
            assert!(testdata_argv(&a).unwrap_err().contains(flag), "{flag}");
        }
    }

    #[test]
    fn testdata_edit_and_steps_reach_the_generator() {
        let c = parse(&["edit", "testdata", "--target", "/t", "--edit-step", "3"]).unwrap();
        let op = tree_op(c.command).ok().expect("a tree operation");
        assert_eq!(testdata_op_argv(&op).unwrap(), ["/t", "--step", "3", "--seed", "20260902"]);
        let c = parse(&["edit", "testdata", "--target", "/t", "--edit-step", "10", "--seed", ""]).unwrap();
        let op = tree_op(c.command).ok().expect("a tree operation");
        assert_eq!(testdata_op_argv(&op).unwrap(), ["/t", "--step", "10", "--seed", "20260902"]);
        for bad in ["0", "11", "two", ""] {
            let c = parse(&["edit", "testdata", "--target", "/t", "--edit-step", bad]).unwrap();
            let op = tree_op(c.command).ok().expect("a tree operation");
            assert!(testdata_op_argv(&op).unwrap_err().contains("--edit-step"), "{bad}");
        }
        let c = parse(&["testdata", "steps"]).unwrap();
        let op = tree_op(c.command).ok().expect("a tree operation");
        assert_eq!(testdata_op_argv(&op).unwrap(), ["--steps"]);
    }

    #[test]
    fn the_generator_has_the_steps_and_scales_this_command_names() {
        // EDIT_STEPS and SCALES restate the generator's STEPS and SCALES
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts").join(GENERATOR)).unwrap();
        let steps = src.split("\nSTEPS = [").nth(1).unwrap().split("\n]").next().unwrap();
        assert_eq!(steps.lines().filter(|l| l.trim_start().starts_with("(\"")).count() as u32, EDIT_STEPS);
        let scales = src.split("\nSCALES = {").nth(1).unwrap().split("\n}").next().unwrap();
        let names: Vec<&str> = scales.lines().filter_map(|l| l.trim().strip_prefix('"')?.split('"').next()).collect();
        assert_eq!(names, SCALES);
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("aoex-util-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    // tests: testdata source
    #[test]
    fn source_is_the_same_three_files_every_time() {
        let d = scratch("source");
        make_source(&d).unwrap();
        // idempotent: a second run rewrites the same bytes
        std::fs::write(d.join("etc/a.conf"), b"changed and longer").unwrap();
        make_source(&d).unwrap();
        assert_eq!(std::fs::read(d.join("etc/a.conf")).unwrap(), b"alpha-content");
        assert_eq!(std::fs::read(d.join("etc/b.conf")).unwrap(), b"bravo-content");
        assert_eq!(std::fs::read(d.join("readme.txt")).unwrap(), b"hello ao\n");
        let mut names: Vec<String> = walk(&d);
        names.sort();
        assert_eq!(names, ["etc", "etc/a.conf", "etc/b.conf", "readme.txt"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    fn walk(root: &std::path::Path) -> Vec<String> {
        let mut out = Vec::new();
        let mut todo = vec![root.to_path_buf()];
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                out.push(p.strip_prefix(root).unwrap().display().to_string());
                if p.is_dir() {
                    todo.push(p);
                }
            }
        }
        out
    }

    #[test]
    fn policy_is_the_pinned_document() {
        assert_eq!(
            policy_text("3-2-1-1-0", "", ""),
            "name: 3-2-1-1-0\ndescription: \"Test protection — 3-2-1-1-0\"\nlayers:\n  seal-signer: ao-protect-signer\n  \
             seal-algorithm: ed25519\nretention:\n  keep-days: 30\nentries:\n- name: fs-3-2-1-1-0\n  kind: fs\n  \
             source: /srv/3-2-1-1-0\n  target: /srv/chains/3-2-1-1-0\n"
        );
        let t = policy_text("p", "/data/home", "/x/chain");
        assert!(t.ends_with("  source: /data/home\n  target: /x/chain\n"), "{t}");
        // the file and its directory, through the command
        let d = scratch("policy");
        let c = parse(&["testdata", "policy", "--target", d.join("sub/p.yaml").to_str().unwrap(), "--name", "fs-daily"]).unwrap();
        let op = tree_op(c.command).ok().expect("a tree operation");
        assert_eq!(testdata_fixture(&op), Some(0));
        assert_eq!(std::fs::read_to_string(d.join("sub/p.yaml")).unwrap(), policy_text("fs-daily", "", ""));
        std::fs::remove_dir_all(&d).unwrap();
        // the musts
        let c = parse(&["testdata", "policy", "--target", "/x", "--name", ""]).unwrap();
        let op = tree_op(c.command).ok().expect("a tree operation");
        assert_eq!(testdata_fixture(&op), Some(2));
        assert!(parse(&["testdata", "policy", "--target", "/x"]).is_err(), "--name is required");
    }

    #[test]
    fn chain_needs_its_source_target_and_an_aoex() {
        let c = parse(&["testdata", "chain", "--source", "", "--target", "/c"]).unwrap();
        let op = tree_op(c.command).ok().expect("a tree operation");
        assert_eq!(testdata_fixture(&op), Some(2));
        // no aoex: exit 2 before anything is written
        let d = scratch("chain");
        let _env = ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("AO_AOEX", "/nonexistent/aoex");
        let c = parse(&["testdata", "chain", "--source", d.join("src").to_str().unwrap(), "--target", d.join("chain").to_str().unwrap()]).unwrap();
        let op = tree_op(c.command).ok().expect("a tree operation");
        let code = testdata_fixture(&op);
        std::env::remove_var("AO_AOEX");
        assert_eq!(code, Some(2));
        assert!(!d.join("src").exists(), "nothing written without an aoex");
        // the others are the generator's
        assert_eq!(testdata_fixture(&TestdataOp::Steps), None);
    }

    /// The pack is a call of its own: the engine's marks for THIS command
    /// (a step that is this one command) never reach it.
    #[test]
    fn chain_packs_without_this_steps_engine_marks() {
        let d = scratch("chain-env");
        std::fs::create_dir_all(&d).unwrap();
        let fake = d.join("aoex");
        std::fs::write(&fake, format!("#!/bin/sh\necho \"$@\" > {0}/argv\nenv > {0}/env\n", d.display())).unwrap();
        make_executable(&fake);
        let _env = ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("AO_AOEX", &fake);
        std::env::set_var("AO_WF_STEP", "1");
        std::env::set_var("AO_RESOLVE", "0");
        let c = parse(&["testdata", "chain", "--source", d.join("src").to_str().unwrap(), "--target", d.join("c").to_str().unwrap()]).unwrap();
        let op = tree_op(c.command).ok().expect("a tree operation");
        let code = testdata_fixture(&op);
        for k in ["AO_AOEX", "AO_WF_STEP", "AO_RESOLVE"] {
            std::env::remove_var(k);
        }
        assert_eq!(code, Some(0));
        let argv = std::fs::read_to_string(d.join("argv")).unwrap();
        assert_eq!(argv.trim(), format!("pkmg pack --mode full --source {0}/src --source-type fs --target {0}/c --target-type fs --target-copy-policy none --work {0}/c.work --inline", d.display()));
        let env = std::fs::read_to_string(d.join("env")).unwrap();
        assert!(!env.lines().any(|l| l.starts_with("AO_WF_STEP=") || l.starts_with("AO_RESOLVE=")), "{env}");
        assert_eq!(std::fs::read(d.join("src/readme.txt")).unwrap(), b"hello ao\n", "the source is the fixture tree");
        std::fs::remove_dir_all(&d).unwrap();
    }

    // tests: prvd-sbatch, prvd-snap
    #[test]
    fn prvd_passes_the_external_programs_arguments_as_they_are() {
        // sbatch's own flags (`--array=…`, `--dependency=…`) and snap's
        // (`--source`, `-o`) are the stand-in's arguments, not this CLI's
        let c = parse(&["prvd-sbatch", "--parsable", "--array=0-2%1", "--job-name=x", "/w/worker.sh"]).unwrap();
        let Cmd::PrvdSbatch(a) = c.command else { panic!() };
        assert_eq!(a.program_args, ["--parsable", "--array=0-2%1", "--job-name=x", "/w/worker.sh"]);
        let c = parse(&["prvd-snap", "create", "fake", "--source", "/s", "-o", "/w/a.json"]).unwrap();
        let Cmd::PrvdSnap(a) = c.command else { panic!() };
        assert_eq!(a.program_args, ["create", "fake", "--source", "/s", "-o", "/w/a.json"]);
        // the scripts are the stand-ins' text (a sh script each)
        assert!(PRVD_SNAP.starts_with("#!/bin/sh") && PRVD_SNAP.contains("AO_PRVD_SNAP_STORE"));
        assert!(PRVD_SBATCH.starts_with("#!/bin/sh") && PRVD_SBATCH.contains("SLURM_ARRAY_TASK_ID"));
    }

    // tests: check testdata
    #[test]
    fn check_reads_the_recorded_diff_from_the_package_report() {
        let rep = json!({"package_id": "2", "delta": true, "diff": {"added": 24, "changed": 74, "deleted": 21, "unchanged": 4800}});
        let (pid, c) = diff_of_report(&rep).unwrap();
        assert_eq!(pid, "2");
        let rec = c.expect("the delta recorded its diff");
        assert_eq!(rec["changed"], 74);
        // a full records none; a partial record is none either
        assert_eq!(diff_of_report(&json!({"package_id": "1", "diff": null})).unwrap(), ("1".to_string(), None));
        assert_eq!(diff_of_report(&json!({"package_id": "1", "diff": {"added": 1}})).unwrap().1, None);
        assert!(diff_of_report(&json!({"diff": null})).is_err(), "no package named");
        let tree = json!({"added": 24, "changed": 74, "deleted": 21, "unchanged": 4807, "steps": []});
        let (out, ok) = compare_diff(&tree, "2", &rec, "");
        assert!(ok, "{out}");
        assert_eq!(out["notes"].as_array().unwrap().len(), 1, "unchanged differs: a note");
        let tree = json!({"added": 24, "changed": 75, "deleted": 21, "unchanged": 4807});
        let (out, ok) = compare_diff(&tree, "2", &rec, "delta-1");
        assert!(!ok);
        assert_eq!(out["differences"][0]["count"], "changed");
        assert_eq!(out["since"], "delta-1");
    }

    /// The tests that set AO_AOEX take turns: one test's remove must never
    /// let another reach a real `aoex`.
    static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

    // tests: check testdata
    #[test]
    fn check_says_why_when_the_report_cannot_run() {
        let _env = ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("AO_AOEX", "/nonexistent/aoex");
        let e = package_diff("/no/chain", "").unwrap_err();
        std::env::remove_var("AO_AOEX");
        assert!(e.contains("pkmg report"), "{e}");
    }

    // tests: assert
    #[test]
    fn exists_distinguishes_absent_from_present_and_null() {
        let d = json!({"present": null});
        assert!(lookup(&d, "present").is_some(), "a null field is PRESENT");
        assert!(lookup(&d, "absent").is_none());
    }
}
