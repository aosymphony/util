//! UNDER THE DRY RUN'S LATCH (`AO_DRY_RUN=1`, ao-clap `command_spec::dry_run`)
//! `aoex util` never runs a change for real and never skips a read: `mark
//! testdata` (no dry run of its own) is reported and not run, even told
//! `--dry-run false`; `assert` still asserts — a false assertion FAILS
//! (reported as not run, it would pass silently) — and `check testdata`
//! still checks. A scratch AO_DATA, never the live estate.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn scratch() -> PathBuf {
    let d = std::env::temp_dir().join(format!("util-dry-run-latch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("data")).unwrap();
    d
}

fn util(t: &Path, latched: bool, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_aoex-util"));
    c.args(args).env("AO_DATA", t.join("data")).env("AO_MODE", "human");
    for v in ["AO_HOME", "AO_OUTPUT", "AO_DRY_RUN", "AO_WF_STEP"] {
        c.env_remove(v);
    }
    if latched {
        c.env("AO_DRY_RUN", "1");
    }
    c.output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn under_the_latch_a_change_is_reported_and_a_read_runs() {
    let t = scratch();
    let doc = t.join("doc.json");
    std::fs::write(&doc, "{\"a\": 1}").unwrap();
    let f = doc.to_str().unwrap();
    let tree = t.join("tree");
    let tr = tree.to_str().unwrap();

    for flag in [&[][..], &["--dry-run"], &["--dry-run", "false"], &["--dry-run=false"]] {
        // A READ: `assert` asserts — true passes, false fails
        let call: Vec<&str> = ["assert", "--file", f, "--path", "a", "--eq", "1"].iter().chain(flag).copied().collect();
        let o = util(&t, true, &call);
        assert!(o.status.success() && !out(&o).contains("DRY RUN"), "{call:?}: {}{}", out(&o), err(&o));
        let call: Vec<&str> = ["assert", "--file", f, "--path", "a", "--eq", "2"].iter().chain(flag).copied().collect();
        let o = util(&t, true, &call);
        assert!(!o.status.success() && err(&o).contains("assert failed") && !out(&o).contains("DRY RUN"), "{call:?}: {}{}", out(&o), err(&o));
        // `check testdata` checks (here: no tree, so it fails — it ran)
        let call: Vec<&str> = ["check", "testdata", "--target", tr, "--chain", "c"].iter().chain(flag).copied().collect();
        let o = util(&t, true, &call);
        assert!(!o.status.success() && err(&o).contains("no manifest") && !out(&o).contains("DRY RUN"), "{call:?}: {}{}", out(&o), err(&o));
        // A CHANGE with no dry run of its own: reported, not run (either order)
        for call in [&["mark", "testdata", "--target", tr, "--name", "m1"][..], &["testdata", "mark", "--target", tr, "--name", "m1"]] {
            let call: Vec<&str> = call.iter().chain(flag).copied().collect();
            let o = util(&t, true, &call);
            assert!(o.status.success() && out(&o).contains("DRY RUN") && out(&o).contains("it was not run"), "{call:?}: {}{}", out(&o), err(&o));
            assert!(err(&o).contains("UTIL8120I"), "{call:?}: {}", err(&o));
        }
    }
    // NOT latched: `mark testdata` runs (and fails here: no tree)
    let o = util(&t, false, &["mark", "testdata", "--target", tr, "--name", "m1", "--dry-run", "false"]);
    assert!(!o.status.success() && err(&o).contains("no manifest") && !out(&o).contains("DRY RUN"), "{}{}", out(&o), err(&o));
    let _ = std::fs::remove_dir_all(&t);
}
