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
}

#[derive(clap::Args)]
struct AssertArgs {
    /// JSON file to read, or `-` for stdin.
    #[arg(long)]
    file: String,
    /// Dotted path to the field. Empty selects the whole document.
    #[arg(long, default_value = "")]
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
    for sub in cmd.get_subcommands() {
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

    #[test]
    fn exists_distinguishes_absent_from_present_and_null() {
        let d = json!({"present": null});
        assert!(lookup(&d, "present").is_some(), "a null field is PRESENT");
        assert!(lookup(&d, "absent").is_none());
    }
}
