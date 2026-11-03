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
    /// Assert on a field of a JSON document.
    ///
    /// `--path` is dotted, with integers indexing arrays: `targets.0`,
    /// `per_package.2.package_id`. Exactly one comparison must be given.
    Assert(AssertArgs),
    /// Generate a test data tree whose LAYOUT the parameters define.
    ///
    /// A volume tree of `--tree-size` bytes: the every-type tree (every shape a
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
    /// layout, scaled to `--tree-size`). What is done to a tree once it is
    /// there are the subcommands: `change` (one recorded change step of a
    /// delta), `reset` (the base again), `mark`, `report` (what a crawl
    /// diff must find) and `check` (did a package find exactly that).
    Testdata(TestdataArgs),
}

/// The layout of a test data tree — every field optional but the target;
/// an empty value is "not given" (a card passes `--tree-files ""`).
///
/// THE TREE'S NAMES SAY WHAT THEY ARE ABOUT (2026-10-28): size, files,
/// depth, seed and keep are other commands' parameters in the fleet
/// vocabulary (ao-ao/specs/params) — a resource's count, the JSON files to
/// ingest, a discovery's metadata depth, the worklist seeding switch, the
/// queue's prune count — with other kinds, and a policy's values are checked
/// by the NAME's kind. One name, one meaning: the tree's own are TREE_*.
/// (`ao-make-testdata` keeps its own flags; testdata_argv maps them.)
#[derive(clap::Args)]
#[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
struct TestdataArgs {
    /// What is done to a tree that is there (none = generate it).
    #[command(subcommand)]
    op: Option<TestdataOp>,
    /// Where the tree is written (a directory; its manifest goes beside it).
    // (an Option only so a subcommand may stand without it; clap requires
    // it of the generating call)
    #[arg(long, required = true)]
    target: Option<String>,
    /// How large the tree is: 1G, 500M, 20G, 2GiB.
    #[arg(long, value_name = "TREE_SIZE", default_value = "1G")]
    tree_size: String,
    /// About this many files in all; the small files are what the medium
    /// and large files and the fixed sets leave. Empty = 11 000 per GB.
    #[arg(long, value_name = "TREE_FILES", default_value = "")]
    tree_files: String,
    /// Exactly this many small files (instead of --tree-files).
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
    /// Empty = the default split (large files scale with --tree-size, the
    /// small files are drawn up to 32K, the medium files take the rest).
    #[arg(long, default_value = "")]
    size_distribution: String,
    /// The largest a small file is drawn (4K, 16K; default 32K).
    #[arg(long, default_value = "")]
    small_max: String,
    /// The largest a medium file is drawn (2M, 32M; default 192M).
    #[arg(long, default_value = "")]
    medium_max: String,
    /// The deep chain's levels (default 64).
    #[arg(long, value_name = "TREE_DEPTH", default_value = "")]
    tree_depth: String,
    /// The seed: the same seed and parameters, the same tree.
    #[arg(long, value_name = "TREE_SEED", default_value = "20260902")]
    tree_seed: String,
    /// Writer processes (the tree does not depend on it; default: the
    /// cores, at most 8).
    #[arg(long, default_value = "")]
    jobs: String,
    /// true = keep the tree when its manifest says these parameters made
    /// it, else generate it anew (a demo's source step).
    #[arg(long, value_name = "TREE_KEEP", default_value = "false")]
    tree_keep: String,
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
    #[arg(long, default_value = "")]
    manifest: String,
}

/// WHAT IS DONE TO A TREE THAT IS THERE (user 2026-10-29: "create a command
/// make-testdata in util; then the command can be executed like aoex util
/// make-testdata" — `testdata` is that tool's command already, so its
/// operations are its subcommands: one name for one tool). The demos' change
/// steps, mark and checks call these instead of the generator's script and
/// `ao-demo-check`. Every value may be given empty (a card passes every flag):
/// empty is "not given".
#[derive(Subcommand)]
enum TestdataOp {
    /// Apply one recorded change step of a delta to the tree.
    ///
    /// Apply ONE recorded change step of a delta to the tree.
    ///
    /// modify · add · delete · rename · attrs — each deterministic for the
    /// seed, each journalled apart (`<target>.undo/journal-<step>[-<round>].jsonl`)
    /// so `reset` puts the base back. The steps of a round own disjoint paths
    /// (a fixed partition of path and seed): they may run in any order or all
    /// at once and make the same tree. A step already applied changes nothing
    /// more. Prints the step's report (JSON).
    Change(TdChange),
    /// Undo every change step and return the tree to its base.
    ///
    /// Undo every change step of every round: the tree is its base again
    /// (content, modes, times); the marks are dropped. Prints a JSON report.
    Reset(TdTarget),
    /// Remember the tree's current state under a name.
    ///
    /// Remember the tree as it is now under a name: `report --since NAME`
    /// and `check --since NAME` compare with it instead of the base.
    Mark(TdMark),
    /// Report the changes a crawl diff must find in the tree now.
    ///
    /// What a crawl diff must find now: the tree compared with its base (or
    /// a mark) — added, changed, deleted, unchanged entries — and the change
    /// steps applied. JSON.
    Report(TdReport),
    /// Check that a package found exactly the changes made to the tree.
    ///
    /// Did the package find exactly the changes? The tree's change report
    /// (since its base, or `--since` a mark) against the crawl diff the
    /// package recorded — its added, changed and deleted counts, read from the
    /// chain (the package metadata pack's diff wrote them into). Exit 1 when
    /// they differ (an `unchanged` difference is noted, not failed: the
    /// crawl does not carry every entry the tree holds), 2 when the package
    /// recorded no diff (a full, or packed before the counts were recorded).
    /// A JSON report.
    Check(TdCheck),
}

#[derive(clap::Args)]
struct TdTarget {
    /// The test data tree (made by `aoex util testdata`).
    #[arg(long, value_name = "TARGET")]
    target: String,
}

#[derive(clap::Args)]
struct TdChange {
    /// The test data tree (made by `aoex util testdata`).
    #[arg(long, value_name = "TARGET")]
    target: String,
    /// The change step: modify (files grow, symlinks retargeted) · add (a new
    /// directory of files) · delete · rename (a directory and files) · attrs
    /// (modes and mtimes).
    #[arg(long, value_name = "TREE_STEP", value_parser = ["modify", "add", "delete", "rename", "attrs"])]
    step: String,
    /// The round of change steps (empty = 1): a later round changes paths no
    /// earlier round touched, with a seed and a later mtime of its own.
    #[arg(long, value_name = "TREE_ROUND", default_value = "")]
    round: String,
}

#[derive(clap::Args)]
struct TdMark {
    /// The test data tree (made by `aoex util testdata`).
    #[arg(long, value_name = "TARGET")]
    target: String,
    /// The mark's name (letters, digits, `.`, `_`, `-`).
    #[arg(long, value_name = "TREE_MARK")]
    name: String,
}

#[derive(clap::Args)]
struct TdReport {
    /// The test data tree (made by `aoex util testdata`).
    #[arg(long, value_name = "TARGET")]
    target: String,
    /// Compare with this mark instead of the base (empty = the base).
    #[arg(long, value_name = "TREE_MARK", default_value = "")]
    since: String,
}

#[derive(clap::Args)]
struct TdCheck {
    /// The test data tree the package was packed from.
    #[arg(long, value_name = "TARGET")]
    target: String,
    /// Compare with this mark instead of the base (empty = the base): the
    /// tree as the pack before this package saw it.
    #[arg(long, value_name = "TREE_MARK", default_value = "")]
    since: String,
    /// The chain the package is in (a directory holding `packages/`).
    #[arg(long, value_name = "CHAIN")]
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
        TestdataOp::Report(r) => report_argv(&r.target, &r.since)?,
        TestdataOp::Check(c) => report_argv(&c.target, &c.since)?,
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
/// among the properties of its `source` section (`package-meta.msgpack`,
/// written by pack's finalize from its diff). The package is `id`, or the
/// chain's head (the highest-numbered `packages/<n>`). Returns its id and the
/// counts (`None` when it recorded none).
fn package_diff(chain: &std::path::Path, id: &str) -> Result<(String, Option<serde_json::Map<String, Value>>), String> {
    let packages = chain.join("packages");
    let mut dirs: Vec<(u64, std::path::PathBuf)> = std::fs::read_dir(&packages)
        .map_err(|e| format!("{}: {e} — no chain there", packages.display()))?
        .filter_map(|e| e.ok())
        .filter_map(|e| Some((e.file_name().to_str()?.parse::<u64>().ok()?, e.path())))
        .filter(|(_, p)| p.join("package-meta.msgpack").is_file())
        .collect();
    dirs.sort();
    if dirs.is_empty() {
        return Err(format!("{}: no package in the chain", chain.display()));
    }
    let read = |dir: &std::path::Path| -> Result<rmpv::Value, String> {
        let p = dir.join("package-meta.msgpack");
        let b = std::fs::read(&p).map_err(|e| format!("read {}: {e}", p.display()))?;
        rmpv::decode::read_value(&mut &b[..]).map_err(|e| format!("decode {}: {e}", p.display()))
    };
    let get = |v: &rmpv::Value, path: &[&str]| -> Option<rmpv::Value> {
        let mut cur = v.clone();
        for k in path {
            cur = cur.as_map()?.iter().find(|(key, _)| key.as_str() == Some(k))?.1.clone();
        }
        Some(cur)
    };
    let id = id.trim();
    let mut found = None;
    for (_, d) in dirs.iter().rev() {
        let meta = read(d)?;
        let pid = get(&meta, &["package", "id"]).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        if id.is_empty() || pid == id {
            found = Some((pid, meta));
            break;
        }
    }
    let Some((pid, meta)) = found else {
        return Err(format!("{}: no package {id} in the chain", chain.display()));
    };
    let props = get(&meta, &["source", "fs", "additional_props"]);
    let mut counts = serde_json::Map::new();
    for k in ["added", "changed", "deleted", "unchanged"] {
        let v = props.as_ref().and_then(|p| get(p, &[&format!("pkmg.diff.{k}")])).and_then(|v| v.as_str().and_then(|s| s.parse::<u64>().ok()));
        if let Some(n) = v {
            counts.insert(k.into(), Value::from(n));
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
    let argv = match testdata_op_argv(op) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("testdata: {e}");
            return 2;
        }
    };
    let Some(g) = generator() else {
        eprintln!("testdata: ao-make-testdata not found (AO_UTIL_BIN, beside aoex-util, $AO_HOME/util/bin, PATH) — install ao-util");
        return 2;
    };
    let TestdataOp::Check(c) = op else {
        return match std::process::Command::new(&g).args(&argv).status() {
            Ok(st) => st.code().unwrap_or(1),
            Err(e) => {
                eprintln!("testdata: run {}: {e}", g.display());
                2
            }
        };
    };
    if c.chain.trim().is_empty() {
        eprintln!("testdata check: --chain is a must");
        return 2;
    }
    let out = match std::process::Command::new(&g).args(&argv).stderr(std::process::Stdio::inherit()).output() {
        Ok(o) if o.status.success() => o.stdout,
        Ok(o) => return o.status.code().unwrap_or(1),
        Err(e) => {
            eprintln!("testdata: run {}: {e}", g.display());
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
    let (pid, recorded) = match package_diff(std::path::Path::new(c.chain.trim()), &c.package_id) {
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
    let (rep, ok) = compare_diff(&report, &pid, &recorded, &c.since);
    println!("{rep}");
    if !ok {
        eprintln!("testdata check: package {pid} did not find exactly the change steps' changes");
        return 1;
    }
    0
}

/// The generator (`ao-make-testdata`, ao-util's `bin/`): AO_UTIL_BIN, then
/// beside this binary, the install's `util/bin`, this checkout's `bin/`,
/// then PATH.
fn generator() -> Option<std::path::PathBuf> {
    let name = "ao-make-testdata";
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("AO_UTIL_BIN") {
        dirs.push(d.into());
    }
    if let Some(exe) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())) {
        dirs.push(exe.clone());
        dirs.push(exe.join("../util/bin"));
    }
    if let Some(h) = std::env::var_os("AO_HOME") {
        dirs.push(std::path::PathBuf::from(h).join("util/bin"));
    }
    dirs.push(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../bin"));
    if let Some(p) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&p));
    }
    dirs.into_iter().map(|d| d.join(name)).find(|p| p.is_file())
}

/// The generator's command line for these arguments.
fn testdata_argv(a: &TestdataArgs) -> Result<Vec<String>, String> {
    let target = a.target.as_deref().unwrap_or("");
    if target.trim().is_empty() {
        return Err("--target is a must: the directory the tree is written to".into());
    }
    let mut v = vec![target.to_string(), "--size".into(), if a.tree_size.is_empty() { "1G".into() } else { a.tree_size.clone() }];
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
    // (this command's flag, the generator's flag, the value, a number?)
    for (flag, generator_flag, val, numeric) in [
        ("tree-files", "files", &a.tree_files, true),
        ("small-files", "small-files", &a.small_files, true),
        ("mix", "mix", &a.mix, false),
        ("size-distribution", "size-distribution", &a.size_distribution, false),
        ("small-max", "small-max", &a.small_max, false),
        ("medium-max", "medium-max", &a.medium_max, false),
        ("tree-depth", "depth", &a.tree_depth, true),
        ("tree-seed", "seed", &a.tree_seed, true),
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
    if truth("tree-keep", &a.tree_keep)? {
        v.push("--keep".into());
    }
    if truth("clean", &a.clean)? {
        v.push("--clean".into());
    }
    if truth("adopt", &a.adopt)? {
        if truth("tree-keep", &a.tree_keep)? || truth("clean", &a.clean)? {
            return Err("--adopt takes the tree as it is: not with --tree-keep or --clean".into());
        }
        v.push("--adopt".into());
    }
    Ok(v)
}

fn testdata(a: &TestdataArgs) -> i32 {
    if let Some(op) = &a.op {
        return testdata_op(op);
    }
    let argv = match testdata_argv(a) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("testdata: {e}");
            return 2;
        }
    };
    let Some(g) = generator() else {
        eprintln!("testdata: ao-make-testdata not found (AO_UTIL_BIN, beside aoex-util, $AO_HOME/util/bin, PATH) — install ao-util");
        return 2;
    };
    match std::process::Command::new(&g).args(&argv).status() {
        Ok(st) => st.code().unwrap_or(1),
        Err(e) => {
            eprintln!("testdata: run {}: {e}", g.display());
            2
        }
    }
}

#[derive(clap::Args)]
struct AssertArgs {
    /// JSON file to read, or `-` for stdin.
    #[arg(long)]
    file: String,
    /// Dotted path to the field. Empty selects the whole document.
    // (its value name is JSON_PATH: PATH is a filesystem path in the fleet
    // vocabulary)
    #[arg(long, value_name = "JSON_PATH", default_value = "")]
    path: String,
    /// The field must equal this, compared as text so `--eq true` and
    /// `--eq 3` read naturally against JSON bools and numbers.
    #[arg(long)]
    eq: Option<String>,
    /// The field must NOT equal this.
    #[arg(long)]
    ne: Option<String>,
    /// Numeric: the field must be >= this.
    #[arg(long)]
    ge: Option<f64>,
    /// Numeric: the field must be <= this.
    #[arg(long)]
    le: Option<f64>,
    /// The field's text must contain this substring.
    #[arg(long)]
    contains: Option<String>,
    /// The field must be an array or object of exactly this length.
    #[arg(long)]
    len: Option<usize>,
    /// The field must be present (`true`) or absent (`false`).
    #[arg(long, num_args = 0..=1, default_missing_value = "true",
          action = clap::ArgAction::Set)]
    exists: Option<bool>,
}

/// Walk a dotted path. Returns `None` for a missing field — distinct from a
/// field that is present and null, which `--exists` must be able to tell apart.
fn lookup<'a>(doc: &'a Value, path: &str) -> Option<&'a Value> {
    if path.is_empty() {
        return Some(doc);
    }
    let mut cur = doc;
    for part in path.split('.') {
        cur = match cur {
            Value::Array(a) => a.get(part.parse::<usize>().ok()?)?,
            _ => cur.get(part)?,
        };
    }
    Some(cur)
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

fn run(a: &AssertArgs) -> Result<(), String> {
    let raw = if a.file == "-" {
        std::io::read_to_string(std::io::stdin()).map_err(|e| format!("read stdin: {e}"))?
    } else {
        std::fs::read_to_string(&a.file).map_err(|e| format!("read {}: {e}", a.file))?
    };
    let doc: Value = serde_json::from_str(&raw)
        .map_err(|e| format!("{} is not JSON: {e}", a.file))?;
    let found = lookup(&doc, &a.path);
    let where_ = if a.path.is_empty() { "<document>" } else { &a.path };

    if let Some(want) = a.exists {
        let is = found.is_some();
        return if is == want {
            Ok(())
        } else if want {
            Err(format!("{where_}: expected to exist, but it is absent"))
        } else {
            Err(format!("{where_}: expected to be absent, but it is {}", as_text(found.unwrap())))
        };
    }

    let v = found.ok_or_else(|| format!("{where_}: no such field"))?;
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

fn main() {
    // NOT `parse_nested_help`: that sweep drops `--flag ""` as "not given"
    // (the card-default rule), and for `assert` an empty string IS the
    // comparison — `--ne ""` says "not empty" (the classify and the
    // not-wired scenarios asserted nothing, then refused, 2026-09-20).
    let cmd = command_spec::clap_bridge::nested_help(<Cli as clap::CommandFactory>::command()).no_binary_name(true);
    // the fleet policy: policy set | get, --policy P | none, the default policy
    let argv = command_spec::clap_bridge::policy_args(&cmd, std::env::args_os().skip(1));
    let mut matches = command_spec::clap_bridge::policy_defaults(cmd, &argv).get_matches_from(argv);
    let cli = <Cli as clap::FromArgMatches>::from_arg_matches_mut(&mut matches).unwrap_or_else(|e| e.exit());
    let args = match &cli.command {
        Cmd::GenMan { out } => {
            if let Err(e) = gen_man(out) {
                eprintln!("gen-man: {e}");
                std::process::exit(1);
            }
            return;
        }
        Cmd::Testdata(t) => std::process::exit(testdata(t)),
        Cmd::GenSpecsCli { out } => {
            if let Err(e) = gen_specs_cli(out) {
                eprintln!("gen-specs-cli: {e}");
                std::process::exit(1);
            }
            return;
        }
        Cmd::Assert(a) => a,
    };
    // A comparison must be named. Without this an `assert` with no predicate
    // would exit 0 and look like a passing check while asserting nothing —
    // the vacuous-assertion failure mode, made structural.
    let named = [
        args.eq.is_some(), args.ne.is_some(), args.ge.is_some(),
        args.le.is_some(), args.contains.is_some(), args.len.is_some(),
        args.exists.is_some(),
    ]
    .iter()
    .filter(|x| **x)
    .count();
    if named == 0 {
        eprintln!(
            "assert: no comparison given — name one of \
             --eq/--ne/--ge/--le/--contains/--len/--exists, \
             or the check would pass without asserting anything"
        );
        std::process::exit(2);
    }
    if let Err(e) = run(args) {
        eprintln!("assert failed: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn args(path: &str) -> AssertArgs {
        AssertArgs {
            file: String::new(), path: path.into(), eq: None, ne: None,
            ge: None, le: None, contains: None, len: None, exists: None,
        }
    }

    #[test]
    fn dotted_path_walks_objects_and_array_indices() {
        let d = json!({"a": {"b": [10, 20, {"c": "hit"}]}});
        assert_eq!(lookup(&d, "a.b.2.c").map(as_text).as_deref(), Some("hit"));
        assert_eq!(lookup(&d, "a.b.1").map(as_text).as_deref(), Some("20"));
        assert_eq!(lookup(&d, "a.nope"), None);
        // The whole document, for asserting on a top-level array.
        assert!(lookup(&d, "").is_some());
    }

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
            target: Some(target.into()), tree_size: "1G".into(), tree_files: String::new(), small_files: String::new(),
            mix: String::new(), size_distribution: String::new(), small_max: String::new(),
            medium_max: String::new(), tree_depth: String::new(), tree_seed: "20260902".into(), jobs: String::new(),
            tree_keep: "false".into(), clean: "false".into(), adopt: "false".into(), need_free_gb: String::new(), manifest: String::new(),
        }
    }

    #[test]
    fn testdata_empty_values_are_not_given() {
        // a card passes every flag; the empty ones must not reach the generator
        let v = testdata_argv(&td("/x")).unwrap();
        assert_eq!(v, ["/x", "--size", "1G", "--seed", "20260902"]);
    }

    #[test]
    fn testdata_passes_the_layout() {
        let mut a = td("/x");
        a.tree_files = "60000".into();
        a.mix = "office=3".into();
        a.tree_keep = "true".into();
        let v = testdata_argv(&a).unwrap();
        assert!(v.windows(2).any(|w| w == ["--files", "60000"]));
        assert!(v.windows(2).any(|w| w == ["--mix", "office=3"]));
        assert!(v.contains(&"--keep".to_string()) && !v.contains(&"--clean".to_string()));
    }

    #[test]
    fn testdata_refuses_what_it_cannot_pass() {
        assert!(testdata_argv(&td("")).is_err(), "the target is a must");
        let mut a = td("/x");
        a.tree_files = "many".into();
        assert!(testdata_argv(&a).unwrap_err().contains("--tree-files"), "the error names this command's flag");
        let mut a = td("/x");
        a.tree_keep = "maybe".into();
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
        let c = parse(&["testdata", "change", "--target", "/t", "--step", "rename", "--round", "2"]).unwrap();
        let Cmd::Testdata(t) = c.command else { panic!() };
        let op = t.op.expect("a subcommand");
        assert_eq!(testdata_op_argv(&op).unwrap(), ["/t", "--change", "rename", "--round", "2"]);
        // a card passes every flag, empty ones too
        let c = parse(&["testdata", "change", "--target", "/t", "--step", "add", "--round", ""]).unwrap();
        let Cmd::Testdata(t) = c.command else { panic!() };
        assert_eq!(testdata_op_argv(&t.op.unwrap()).unwrap(), ["/t", "--change", "add", "--round", "1"]);
        assert!(parse(&["testdata", "change", "--target", "/t", "--step", "shuffle"]).is_err(), "five steps only");
        let c = parse(&["testdata", "report", "--target", "/t", "--since", ""]).unwrap();
        let Cmd::Testdata(t) = c.command else { panic!() };
        assert_eq!(testdata_op_argv(&t.op.unwrap()).unwrap(), ["/t", "--change-report"]);
        let c = parse(&["testdata", "mark", "--target", "/t", "--name", "delta-1"]).unwrap();
        let Cmd::Testdata(t) = c.command else { panic!() };
        assert_eq!(testdata_op_argv(&t.op.unwrap()).unwrap(), ["/t", "--mark", "delta-1"]);
        let c = parse(&["testdata", "reset", "--target", "/t"]).unwrap();
        let Cmd::Testdata(t) = c.command else { panic!() };
        assert_eq!(testdata_op_argv(&t.op.unwrap()).unwrap(), ["/t", "--reset"]);
        // generating still needs its target; a subcommand does not take the layout
        assert!(parse(&["testdata"]).is_err());
        assert!(parse(&["testdata", "--tree-size", "1G", "reset", "--target", "/t"]).is_err());
        let c = parse(&["testdata", "--target", "/t", "--tree-size", "2G"]).unwrap();
        let Cmd::Testdata(t) = c.command else { panic!() };
        assert!(t.op.is_none() && testdata_argv(&t).unwrap()[..3] == ["/t", "--size", "2G"]);
    }

    /// A chain of two packages whose package-meta carries `props` in its
    /// `source` section (named-field msgpack, as finalize writes it).
    fn chain_with(dir: &std::path::Path, props: &[(&str, &str)]) {
        use rmpv::Value as M;
        for (n, id) in [(1, "1"), (2, "2")] {
            let d = dir.join(format!("packages/{n}"));
            std::fs::create_dir_all(&d).unwrap();
            let p: Vec<(M, M)> = if n == 2 { props.iter().map(|(k, v)| (M::from(*k), M::from(*v))).collect() } else { vec![] };
            let meta = M::Map(vec![
                (M::from("format_version"), M::from(2)),
                (M::from("package"), M::Map(vec![(M::from("id"), M::from(id))])),
                (M::from("source"), M::Map(vec![(M::from("fs"), M::Map(vec![(M::from("additional_props"), M::Map(p))]))])),
            ]);
            let mut b = Vec::new();
            rmpv::encode::write_value(&mut b, &meta).unwrap();
            std::fs::write(d.join("package-meta.msgpack"), b).unwrap();
        }
    }

    #[test]
    fn check_reads_the_recorded_diff_of_the_head_or_a_named_package() {
        let dir = std::env::temp_dir().join(format!("util-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        chain_with(&dir, &[("pkmg.diff.added", "24"), ("pkmg.diff.changed", "74"), ("pkmg.diff.deleted", "21"), ("pkmg.diff.unchanged", "4800")]);
        let (pid, c) = package_diff(&dir, "").unwrap();
        assert_eq!(pid, "2", "the head");
        let c = c.expect("the head recorded its diff");
        assert_eq!(c["changed"], 74);
        let (pid, c) = package_diff(&dir, "1").unwrap();
        assert_eq!((pid.as_str(), c), ("1", None), "the full recorded none");
        assert!(package_diff(&dir, "9").is_err());
        assert!(package_diff(&dir.join("nope"), "").is_err());
        let rep = json!({"added": 24, "changed": 74, "deleted": 21, "unchanged": 4807, "steps": []});
        let (_, rec) = package_diff(&dir, "").unwrap();
        let (out, ok) = compare_diff(&rep, "2", rec.as_ref().unwrap(), "");
        assert!(ok, "{out}");
        assert_eq!(out["notes"].as_array().unwrap().len(), 1, "unchanged differs: a note");
        let rep = json!({"added": 24, "changed": 75, "deleted": 21, "unchanged": 4807});
        let (out, ok) = compare_diff(&rep, "2", rec.as_ref().unwrap(), "delta-1");
        assert!(!ok);
        assert_eq!(out["differences"][0]["count"], "changed");
        assert_eq!(out["since"], "delta-1");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exists_distinguishes_absent_from_present_and_null() {
        let d = json!({"present": null});
        assert!(lookup(&d, "present").is_some(), "a null field is PRESENT");
        assert!(lookup(&d, "absent").is_none());
    }
}
