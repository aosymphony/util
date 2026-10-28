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
//! aoex util assert --file report.json --path package_id      --eq pkg-000001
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
    /// layout, scaled to `--tree-size`). The change steps of a delta (modify ·
    /// add · delete · rename · attrs) and `--reset` stay `ao-make-testdata`'s.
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
struct TestdataArgs {
    /// Where the tree is written (a directory; its manifest goes beside it).
    #[arg(long)]
    target: String,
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
    if a.target.trim().is_empty() {
        return Err("--target is a must: the directory the tree is written to".into());
    }
    let mut v = vec![a.target.clone(), "--size".into(), if a.tree_size.is_empty() { "1G".into() } else { a.tree_size.clone() }];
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
/// string unquoted, everything else as JSON. Without this, `--eq pkg-000001`
/// would have to be written `--eq '"pkg-000001"'`.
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
    // a hidden verb (gen-specs-cli, the generator seam) has no page
    for sub in cmd.get_subcommands().filter(|s| !s.is_hide_set()) {
        write(&format!("aoex-util-{}", sub.get_name()), sub)?;
        // the policy's set | get (the parse hook's, no subcommand of util's own)
        if sub.get_name() == "policy" {
            for s in sub.get_subcommands().filter(|s| !s.is_hide_set()) {
                write(&format!("aoex-util-policy-{}", s.get_name()), s)?;
            }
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
        // A string unquoted so `--eq pkg-000001` works; a bool and a number
        // as JSON so `--eq true` and `--eq 3` do too.
        assert_eq!(as_text(&json!("pkg-000001")), "pkg-000001");
        assert_eq!(as_text(&json!(true)), "true");
        assert_eq!(as_text(&json!(3)), "3");
    }

    fn td(target: &str) -> TestdataArgs {
        TestdataArgs {
            target: target.into(), tree_size: "1G".into(), tree_files: String::new(), small_files: String::new(),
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

    #[test]
    fn exists_distinguishes_absent_from_present_and_null() {
        let d = json!({"present": null});
        assert!(lookup(&d, "present").is_some(), "a null field is PRESENT");
        assert!(lookup(&d, "absent").is_none());
    }
}
