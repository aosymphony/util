//! THE TEST HARNESS AROUND THE CHECK VERBS — what bats, trycmd, Goss and
//! ShellSpec give a test beside its plain checks, as aoex commands:
//!
//! ```text
//! aoex util check output   --file F|- --golden G [--update true] [--redact RE=TOKEN …] [--dry-run]
//! aoex util create stand-in --program NAME --answers F --into DIR
//! aoex util check stand-in  --program NAME --into DIR [--calls N] [--args-contain T]
//! … --retry-timeout S [--retry-sleep S]   on check text | file | command | output, assert, fetch url
//! ```
//!
//! A GOLDEN FILE is the output a command must print, kept beside the
//! scenario. Its lines may hold `[..]` (any text within the line) and a line
//! `...` alone (any number of lines, none too); `--redact RE=TOKEN` replaces
//! what changes from run to run (a time, an id, a path) in the output before
//! the comparison. `--update true` (or `AO_GOLDEN_UPDATE=1` for a whole
//! suite) writes the output into the golden file where it differs — the
//! bless step; a golden file that matches is left as it is, its wildcards
//! kept.
//!
//! A STAND-IN takes the place of an external program on a case's PATH: it
//! answers from a table (the first entry whose `args` expression matches the
//! call's words) and records every call, which `check stand-in` counts.
//!
//! A RETRY repeats a check that does not hold until it holds or the time is
//! up, and reports the last finding — `wait` for any check.

use crate::verbs::{span, Done, Fail};
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

type Res = Result<Done, Fail>;

fn usage(message: impl Into<String>) -> Fail {
    Fail { code: 2, message: message.into(), json: None }
}

fn failed(message: impl Into<String>) -> Fail {
    Fail { code: 1, message: message.into(), json: None }
}

fn differs(message: impl Into<String>, mut found: Value) -> Fail {
    let message = message.into();
    if let Value::Object(m) = &mut found {
        m.insert("ok".into(), json!(false));
        m.insert("reason".into(), json!(message));
    }
    Fail { code: 1, message, json: Some(found) }
}

// ─────────────────────────────── retry ────────────────────────────────

/// The two retry flags every check verb takes.
#[derive(clap::Args, Clone, Debug)]
pub struct Retry {
    /// Try the check again until it holds or this long has passed — 30s,
    /// 2m; a bare number = seconds. Past it the last finding is reported.
    /// Empty = checked once.
    #[arg(long = "retry-timeout", value_name = "RETRY_TIMEOUT", default_value = "")]
    pub retry_timeout: String,
    /// How long to wait between two tries — 500ms, 2s; used only with
    /// --retry-timeout.
    #[arg(long = "retry-sleep", value_name = "RETRY_SLEEP", default_value = "1s")]
    pub retry_sleep: String,
}

impl Default for Retry {
    fn default() -> Self {
        Retry { retry_timeout: String::new(), retry_sleep: "1s".into() }
    }
}

impl Retry {
    pub fn given(&self) -> bool {
        !self.retry_timeout.trim().is_empty()
    }
}

/// Run `check` once, or — `--retry-timeout` given — until it holds or the
/// time is up. A wrong call (exit 2) is never tried again. The finding of a
/// check that held on a later try says on which; the last failure says how
/// many tries it had.
pub fn retry(r: &Retry, mut check: impl FnMut() -> Res) -> Res {
    if !r.given() {
        if !matches!(r.retry_sleep.trim(), "" | "1s") {
            return Err(usage("--retry-sleep needs --retry-timeout: how long to try"));
        }
        return check();
    }
    let timeout = span("retry-timeout", &r.retry_timeout)?;
    let pause = if r.retry_sleep.trim().is_empty() { Duration::from_secs(1) } else { span("retry-sleep", &r.retry_sleep)? };
    if pause.is_zero() {
        return Err(usage("--retry-sleep 0: a pause between two tries is needed (100ms at least)"));
    }
    let start = Instant::now();
    let mut tries = 0u32;
    loop {
        tries += 1;
        match check() {
            Ok(mut d) => {
                if tries > 1 {
                    d.line = format!("{} (held on try {tries}, after {:.1}s)", d.line, start.elapsed().as_secs_f64());
                }
                if let Value::Object(m) = &mut d.json {
                    m.insert("tries".into(), json!(tries));
                }
                return Ok(d);
            }
            Err(f) if f.code == 2 => return Err(f),
            Err(mut f) => {
                let waited = start.elapsed();
                if waited >= timeout {
                    f.message = format!("{} (still so after {tries} tries in {:.1}s)", f.message, waited.as_secs_f64());
                    if let Some(Value::Object(m)) = &mut f.json {
                        m.insert("tries".into(), json!(tries));
                        m.insert("reason".into(), json!(f.message));
                    }
                    return Err(f);
                }
                std::thread::sleep(pause.min(timeout - waited).max(Duration::from_millis(10)));
            }
        }
    }
}

// ──────────────────────────── check output ────────────────────────────

#[derive(clap::Args)]
pub struct CheckOutput {
    /// The output to check: a file, or `-` = what is piped in.
    #[arg(long, value_name = "FILE", value_hint = clap::ValueHint::AnyPath)]
    pub file: String,
    /// The golden file: the output as it must be. `[..]` in a line matches
    /// any text, a line `...` any number of lines.
    #[arg(long, value_name = "GOLDEN_FILE", value_hint = clap::ValueHint::AnyPath)]
    pub golden: String,
    /// true = write the output into the golden file where it differs (or
    /// is not there yet) instead of failing — the bless step;
    /// `AO_GOLDEN_UPDATE=1` does the same for every check of a run.
    #[arg(long = "update", value_name = "UPDATE_GOLDEN", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub update: bool,
    /// `EXPRESSION=TOKEN`: what matches the regular expression in the
    /// output is replaced by the token before the comparison (a time, an
    /// id, a path: `[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:.]+Z=[TIME]`); the last
    /// `=` separates the two; the flag again for another.
    #[arg(long, value_name = "REDACT")]
    pub redact: Vec<String>,
    /// true = an update says what it would write and writes nothing.
    #[arg(long = "dry-run", value_name = "DRY_RUN", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub dry_run: bool,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: crate::verbs::Output,
    #[command(flatten)]
    pub retry: Retry,
}

/// The redactions as they are typed, compiled.
pub fn redactions(given: &[String]) -> Result<Vec<(regex::Regex, String)>, Fail> {
    given
        .iter()
        .filter(|g| !g.is_empty())
        .map(|g| {
            let (re, token) = g.rsplit_once('=').ok_or_else(|| usage(format!("--redact {g}: EXPRESSION=TOKEN (the last `=` separates them)")))?;
            if re.is_empty() {
                return Err(usage(format!("--redact {g}: the expression is empty")));
            }
            let r = regex::Regex::new(re).map_err(|e| usage(format!("--redact {g}: not a regular expression: {e}")))?;
            Ok((r, token.to_string()))
        })
        .collect()
}

/// The output with every redaction applied, in the order given.
pub fn redact(text: &str, rs: &[(regex::Regex, String)]) -> String {
    let mut t = text.to_string();
    for (r, token) in rs {
        t = r.replace_all(&t, regex::NoExpand(token)).into_owned();
    }
    t
}

/// Does one output line match one golden line (`[..]` = any text)?
pub fn line_matches(golden: &str, actual: &str) -> bool {
    if !golden.contains("[..]") {
        return golden == actual;
    }
    let parts: Vec<&str> = golden.split("[..]").collect();
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !actual.starts_with(first) || actual.len() < first.len() + last.len() || !actual.ends_with(last) {
        return false;
    }
    let mut rest = &actual[first.len()..actual.len() - last.len()];
    for p in &parts[1..parts.len() - 1] {
        match rest.find(p) {
            Some(i) => rest = &rest[i + p.len()..],
            None => return false,
        }
    }
    true
}

/// Does the output match the golden text? A golden line `...` takes any
/// number of output lines.
pub fn text_matches(golden: &[&str], actual: &[&str]) -> bool {
    // memo[g][a]: golden[g..] matches actual[a..] (None = not decided yet)
    let mut memo = vec![vec![None::<bool>; actual.len() + 1]; golden.len() + 1];
    fn go(g: usize, a: usize, golden: &[&str], actual: &[&str], memo: &mut Vec<Vec<Option<bool>>>) -> bool {
        if let Some(v) = memo[g][a] {
            return v;
        }
        let v = if g == golden.len() {
            a == actual.len()
        } else if golden[g].trim() == "..." {
            (a..=actual.len()).any(|k| go(g + 1, k, golden, actual, memo))
        } else {
            a < actual.len() && line_matches(golden[g], actual[a]) && go(g + 1, a + 1, golden, actual, memo)
        };
        memo[g][a] = Some(v);
        v
    }
    go(0, 0, golden, actual, &mut memo)
}

/// A line diff of the golden text against the output: `-` golden, `+`
/// output, ` ` both (a wildcard line that matches counts as both). At most
/// `max` lines are shown.
pub fn diff(golden: &[&str], actual: &[&str], max: usize) -> String {
    let (n, m) = (golden.len(), actual.len());
    if n * m > 4_000_000 {
        return format!("(too long to compare line by line: {n} golden line(s), {m} output line(s))\n");
    }
    // longest common subsequence, with `line_matches` as equality
    let mut l = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            l[i][j] = if line_matches(golden[i], actual[j]) { l[i + 1][j + 1] + 1 } else { l[i + 1][j].max(l[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut out, mut shown) = (0, 0, String::new(), 0usize);
    let mut push = |s: String, out: &mut String| {
        if shown < max {
            out.push_str(&s);
        }
        shown += 1;
    };
    while i < n || j < m {
        if i < n && j < m && line_matches(golden[i], actual[j]) {
            push(format!("  {}\n", actual[j]), &mut out);
            i += 1;
            j += 1;
        } else if j < m && (i == n || l[i][j + 1] >= l[i + 1][j]) {
            push(format!("+ {}\n", actual[j]), &mut out);
            j += 1;
        } else {
            push(format!("- {}\n", golden[i]), &mut out);
            i += 1;
        }
    }
    if shown > max {
        out.push_str(&format!("… {} more line(s)\n", shown - max));
    }
    out
}

fn update_from_env() -> bool {
    matches!(std::env::var("AO_GOLDEN_UPDATE").as_deref(), Ok("1" | "true" | "yes"))
}

/// `check output` on a text already read.
pub fn check_output_text(a: &CheckOutput, text: &str) -> Res {
    let rs = redactions(&a.redact)?;
    let name = if a.file == "-" { "<stdin>" } else { a.file.as_str() };
    let actual = redact(text, &rs);
    let update = a.update || update_from_env();
    let golden_text = match std::fs::read_to_string(&a.golden) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(failed(format!("read {}: {e}", a.golden))),
    };
    let alines: Vec<&str> = actual.lines().collect();
    let j = |ok: bool, updated: bool, d: &str| {
        json!({"ok": ok, "file": name, "golden": a.golden, "lines": alines.len(),
               "redactions": rs.len(), "updated": updated, "dry_run": a.dry_run, "diff": d})
    };
    if let Some(g) = &golden_text {
        let glines: Vec<&str> = g.lines().collect();
        if text_matches(&glines, &alines) {
            return Ok(Done { line: format!("{name}: matches {} ({} line(s))", a.golden, alines.len()), json: j(true, false, "") });
        }
        let d = diff(&glines, &alines, 200);
        if !update {
            return Err(differs(format!("{name}: differs from {} (- golden, + output):\n{}", a.golden, d.trim_end()), j(false, false, &d)));
        }
    } else if !update {
        return Err(differs(
            format!("{name}: no golden file {} — run once with --update true to write it", a.golden),
            j(false, false, ""),
        ));
    }
    // the bless step
    let what = if golden_text.is_some() { "updated" } else { "written" };
    if a.dry_run {
        command_spec::dry_run::say(
            "util",
            "check output",
            command_spec::dry_run::NOTHING_CHANGED,
            &[("command", "aoex util check output"), ("summary", &format!("{} would be {what} from {name} ({} line(s))", a.golden, alines.len()))],
        );
        return Ok(Done {
            line: format!("{name}: {} would be {what} ({} line(s))", a.golden, alines.len()),
            json: j(true, false, ""),
        });
    }
    let path = Path::new(&a.golden);
    if let Some(d) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(d).map_err(|e| failed(format!("create {}: {e}", d.display())))?;
    }
    let mut body = actual.clone();
    if !body.is_empty() && !body.ends_with('\n') {
        body.push('\n');
    }
    std::fs::write(path, body).map_err(|e| failed(format!("write {}: {e}", a.golden)))?;
    Ok(Done { line: format!("{name}: {} {what} ({} line(s))", a.golden, alines.len()), json: j(true, true, "") })
}

pub fn check_output(a: &CheckOutput) -> Res {
    if a.file.is_empty() || a.golden.is_empty() {
        return Err(usage("--file and --golden are needed: the output and the golden file it must match"));
    }
    if a.file == "-" && a.retry.given() {
        return Err(usage("--retry-timeout needs a file: what is piped in is read once"));
    }
    if a.file == "-" {
        let mut b = Vec::new();
        std::io::stdin().read_to_end(&mut b).map_err(|e| failed(format!("read stdin: {e}")))?;
        return check_output_text(a, &String::from_utf8_lossy(&b));
    }
    retry(&a.retry, || {
        let raw = std::fs::read(&a.file).map_err(|e| failed(format!("read {}: {e}", a.file)))?;
        check_output_text(a, &String::from_utf8_lossy(&raw))
    })
}

// ───────────────────────────── stand-ins ──────────────────────────────

#[derive(clap::Args)]
pub struct CreateStandIn {
    /// The program the stand-in replaces, by its name on PATH (`ssh`,
    /// `ipmitool`, `kubectl`).
    #[arg(long, value_name = "PROGRAM_NAME")]
    pub program: String,
    /// The answer table, JSON: a list of `{"args": RE, "stdout": T,
    /// "stderr": T, "exit": N}` — the first entry whose `args` expression
    /// matches the call's words (joined by spaces) answers; an entry
    /// without `args` answers every call. No entry matches: exit 127.
    #[arg(long = "answers", value_name = "ANSWERS_FILE", value_hint = clap::ValueHint::AnyPath)]
    pub answers: String,
    /// The directory the stand-in is written into — the one a case puts
    /// first on PATH; its calls are recorded there too.
    #[arg(long = "into", value_name = "STAND_IN_DIR", value_hint = clap::ValueHint::DirPath)]
    pub into: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: crate::verbs::Output,
}

#[derive(clap::Args)]
pub struct CheckStandIn {
    /// The program the stand-in replaces.
    #[arg(long, value_name = "PROGRAM_NAME")]
    pub program: String,
    /// The directory the stand-in was written into.
    #[arg(long = "into", value_name = "STAND_IN_DIR", value_hint = clap::ValueHint::DirPath)]
    pub into: String,
    /// Exactly this many calls (with --args-contain: of such calls); 0 = not
    /// called. Empty = at least one.
    #[arg(long, value_name = "CALL_COUNT")]
    pub calls: Option<u64>,
    /// Count only the calls whose words (joined by spaces) contain this
    /// text. Empty = every call.
    #[arg(long = "args-contain", value_name = "ARGS_CONTAIN", default_value = "")]
    pub args_contain: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: crate::verbs::Output,
    #[command(flatten)]
    pub retry: Retry,
}

/// The hidden call a stand-in makes: answer one call of PROGRAM.
pub struct AnswerStandIn {
    pub program: String,
    pub into: String,
    pub args: Vec<String>,
}

fn valid_program(p: &str) -> Result<(), Fail> {
    if p.is_empty() || p.contains('/') || p.starts_with('.') || !p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.+".contains(c)) {
        return Err(usage(format!("--program {p}: a program's name on PATH (letters, digits, - _ . +), no path")));
    }
    Ok(())
}

fn state_dir(into: &str) -> PathBuf {
    Path::new(into).join(".stand-in")
}

/// The answer table, checked: a list of objects with known keys.
pub fn load_answers(text: &str, from: &str) -> Result<Vec<Value>, Fail> {
    let v: Value = serde_json::from_str(text).map_err(|e| usage(format!("--answers {from}: not JSON: {e}")))?;
    let list = v.as_array().ok_or_else(|| usage(format!("--answers {from}: a list of answers is needed")))?;
    for (i, e) in list.iter().enumerate() {
        let o = e.as_object().ok_or_else(|| usage(format!("--answers {from}: answer {i} is no object")))?;
        for (k, val) in o {
            match k.as_str() {
                "args" | "stdout" | "stderr" => {
                    if !val.is_string() {
                        return Err(usage(format!("--answers {from}: answer {i}: `{k}` must be a text")));
                    }
                }
                "exit" => {
                    if !val.as_i64().is_some_and(|n| (0..=255).contains(&n)) {
                        return Err(usage(format!("--answers {from}: answer {i}: `exit` must be 0 … 255")));
                    }
                }
                other => return Err(usage(format!("--answers {from}: answer {i}: unknown key `{other}` (args, stdout, stderr, exit)"))),
            }
        }
        if let Some(re) = o.get("args").and_then(Value::as_str) {
            regex::Regex::new(re).map_err(|e| usage(format!("--answers {from}: answer {i}: args `{re}`: {e}")))?;
        }
    }
    Ok(list.clone())
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn create_stand_in(a: &CreateStandIn) -> Res {
    valid_program(&a.program)?;
    if a.into.is_empty() || a.answers.is_empty() {
        return Err(usage("--into and --answers are needed: where the stand-in goes and what it answers"));
    }
    let text = std::fs::read_to_string(&a.answers).map_err(|e| failed(format!("read {}: {e}", a.answers)))?;
    let answers = load_answers(&text, &a.answers)?;
    let into = std::path::absolute(&a.into).map_err(|e| failed(format!("{}: {e}", a.into)))?;
    let st = state_dir(&into.to_string_lossy());
    std::fs::create_dir_all(&st).map_err(|e| failed(format!("create {}: {e}", st.display())))?;
    std::fs::write(st.join(format!("{}.answers.json", a.program)), serde_json::to_string_pretty(&answers).unwrap_or_default())
        .map_err(|e| failed(format!("write the answers: {e}")))?;
    // a fresh stand-in has no calls yet
    let _ = std::fs::remove_file(st.join(format!("{}.calls.jsonl", a.program)));
    let me = std::env::current_exe().map_err(|e| failed(format!("this program's path: {e}")))?;
    let script = format!(
        "#!/bin/sh\n# stand-in for `{p}` — written by `aoex util create stand-in`; its answers and calls are in .stand-in/\nexec {me} answer-stand-in --program {p} --into {dir} -- \"$@\"\n",
        p = a.program,
        me = sh_quote(&me.to_string_lossy()),
        dir = sh_quote(&into.to_string_lossy()),
    );
    let target = into.join(&a.program);
    // written beside and renamed into place: no process holds it open for writing when it runs
    let tmp = into.join(format!(".{}.new", a.program));
    std::fs::write(&tmp, script).map_err(|e| failed(format!("write {}: {e}", tmp.display())))?;
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(|e| failed(format!("chmod {}: {e}", tmp.display())))?;
    }
    std::fs::rename(&tmp, &target).map_err(|e| failed(format!("write {}: {e}", target.display())))?;
    Ok(Done {
        line: format!("stand-in for {} written to {} ({} answer(s))", a.program, target.display(), answers.len()),
        json: json!({"ok": true, "program": a.program, "path": target, "answers": answers.len()}),
    })
}

/// Pick the answer for a call: the first whose `args` matches the words
/// joined by spaces (an entry without `args` matches every call).
pub fn pick_answer<'a>(answers: &'a [Value], words: &str) -> Option<(usize, &'a Value)> {
    answers.iter().enumerate().find(|(_, e)| match e.get("args").and_then(Value::as_str) {
        None => true,
        Some(re) => regex::Regex::new(re).is_ok_and(|r| r.is_match(words)),
    })
}

/// One call of a stand-in: record it, answer it. The exit code is the answer's.
pub fn answer_stand_in(a: &AnswerStandIn) -> i32 {
    use std::io::Write;
    let st = state_dir(&a.into);
    let words = a.args.join(" ");
    let answers = std::fs::read_to_string(st.join(format!("{}.answers.json", a.program)))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok())
        .unwrap_or_default();
    let picked = pick_answer(&answers, &words);
    let rec = json!({"args": a.args, "cwd": std::env::current_dir().ok(), "answer": picked.map(|(i, _)| i)});
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(st.join(format!("{}.calls.jsonl", a.program))) {
        let _ = writeln!(f, "{rec}");
    }
    match picked {
        Some((_, e)) => {
            let _ = std::io::stdout().write_all(e.get("stdout").and_then(Value::as_str).unwrap_or("").as_bytes());
            let _ = std::io::stderr().write_all(e.get("stderr").and_then(Value::as_str).unwrap_or("").as_bytes());
            e.get("exit").and_then(Value::as_i64).unwrap_or(0) as i32
        }
        None => {
            eprintln!("stand-in {}: no answer for `{words}`", a.program);
            127
        }
    }
}

pub fn check_stand_in(a: &CheckStandIn) -> Res {
    valid_program(&a.program)?;
    if a.into.is_empty() {
        return Err(usage("--into is needed: the directory the stand-in was written into"));
    }
    retry(&a.retry, || {
        let st = state_dir(&a.into);
        if !st.join(format!("{}.answers.json", a.program)).is_file() {
            return Err(failed(format!("no stand-in for {} in {}", a.program, a.into)));
        }
        let calls: Vec<Value> = std::fs::read_to_string(st.join(format!("{}.calls.jsonl", a.program)))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect();
        let words = |c: &Value| c["args"].as_array().map(|v| v.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")).unwrap_or_default();
        let hits: Vec<String> = calls.iter().map(words).filter(|w| a.args_contain.is_empty() || w.contains(&a.args_contain)).collect();
        let found = hits.len() as u64;
        let what = if a.args_contain.is_empty() { String::new() } else { format!(" with `{}`", a.args_contain) };
        let j = json!({"ok": true, "program": a.program, "calls": calls.len(), "found": found, "args_contain": a.args_contain, "expected": a.calls, "matching": hits});
        match a.calls {
            Some(want) if want == found => Ok(Done { line: format!("{}: {found} call(s){what}, as expected", a.program), json: j }),
            Some(want) => Err(differs(format!("{}: expected {want} call(s){what}, found {found} (of {} call(s))", a.program, calls.len()), j)),
            None if found > 0 => Ok(Done { line: format!("{}: {found} call(s){what}", a.program), json: j }),
            None => Err(differs(format!("{}: expected a call{what}, found none (of {} call(s))", a.program, calls.len()), j)),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verbs::Output;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("util-harness-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn out_args(file: &Path, golden: &Path) -> CheckOutput {
        CheckOutput {
            file: file.to_string_lossy().into(),
            golden: golden.to_string_lossy().into(),
            update: false,
            redact: vec![],
            dry_run: false,
            output: Output::Text,
            retry: Retry::default(),
        }
    }

    // tests: check output
    #[test]
    fn a_golden_line_wildcard_matches_any_text_within_the_line() {
        assert!(line_matches("id [..] done", "id 42 done"));
        assert!(line_matches("id [..] done", "id  done"));
        assert!(line_matches("[..]", "anything"));
        assert!(line_matches("a[..]b[..]c", "a-x-b-y-c"));
        assert!(!line_matches("a[..]b[..]c", "a-x-c"));
        assert!(!line_matches("ab[..]ba", "aba"), "prefix and suffix may not overlap");
        assert!(line_matches("plain", "plain") && !line_matches("plain", "plain "));
    }

    // tests: check output
    #[test]
    fn a_golden_dots_line_takes_any_number_of_lines() {
        assert!(text_matches(&["start", "...", "end"], &["start", "end"]));
        assert!(text_matches(&["start", "...", "end"], &["start", "1", "2", "end"]));
        assert!(!text_matches(&["start", "...", "end"], &["start", "1"]));
        assert!(text_matches(&["..."], &[]));
        assert!(!text_matches(&["a"], &["a", "b"]));
    }

    // tests: check output
    #[test]
    fn redaction_replaces_what_changes_from_run_to_run() {
        let rs = redactions(&["[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:]+Z=[TIME]".into(), "id=[0-9]+=[ID]".into()]).unwrap();
        assert_eq!(redact("at 2026-12-23T06:30:00Z id=77 ok", &rs), "at [TIME] [ID] ok");
        // the last `=` separates: an expression may hold one, the token not
        assert_eq!(redact("a=1", &redactions(&["a=[0-9]=X".into()]).unwrap()), "X");
        assert_eq!(redactions(&["noequals".into()]).unwrap_err().code, 2);
        assert_eq!(redactions(&["(=X".into()]).unwrap_err().code, 2);
    }

    // tests: check output
    #[test]
    fn check_output_matches_fails_with_a_diff_and_updates() {
        let d = scratch("golden");
        let (f, g) = (d.join("out.txt"), d.join("golden/out.txt"));
        std::fs::write(&f, "run 2026-12-23T06:30:00Z\nstep 1 ok\nstep 2 ok\n").unwrap();
        // no golden file: fails, says how to write it
        let e = check_output(&out_args(&f, &g)).unwrap_err();
        assert!(e.code == 1 && e.message.contains("--update true"), "{}", e.message);
        // the bless step under a dry run writes nothing
        let dry = check_output(&CheckOutput { update: true, dry_run: true, ..out_args(&f, &g) }).unwrap();
        assert!(!g.exists() && dry.line.contains("would be written"), "{}", dry.line);
        // the bless step, with a redaction
        let red = vec!["[0-9]{4}-[0-9-]+T[0-9:]+Z=[TIME]".to_string()];
        let w = check_output(&CheckOutput { update: true, redact: red.clone(), ..out_args(&f, &g) }).unwrap();
        assert!(w.json["updated"] == true);
        assert_eq!(std::fs::read_to_string(&g).unwrap(), "run [TIME]\nstep 1 ok\nstep 2 ok\n");
        // another time still matches through the redaction
        std::fs::write(&f, "run 2027-01-01T00:00:00Z\nstep 1 ok\nstep 2 ok\n").unwrap();
        assert!(check_output(&CheckOutput { redact: red.clone(), ..out_args(&f, &g) }).is_ok());
        // a changed line fails with a diff naming both sides
        std::fs::write(&f, "run 2027-01-01T00:00:00Z\nstep 1 ok\nstep 2 FAILED\n").unwrap();
        let e = check_output(&CheckOutput { redact: red.clone(), ..out_args(&f, &g) }).unwrap_err();
        assert!(e.message.contains("- step 2 ok") && e.message.contains("+ step 2 FAILED"), "{}", e.message);
        // a golden file with wildcards that matches is left as it is
        std::fs::write(&g, "run [..]\n...\n").unwrap();
        let k = check_output(&CheckOutput { update: true, ..out_args(&f, &g) }).unwrap();
        assert!(k.json["updated"] == false);
        assert_eq!(std::fs::read_to_string(&g).unwrap(), "run [..]\n...\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    // tests: retry
    #[test]
    fn retry_tries_until_the_check_holds_and_reports_the_last_finding() {
        let mut n = 0;
        let r = Retry { retry_timeout: "5s".into(), retry_sleep: "10ms".into() };
        let d = retry(&r, || {
            n += 1;
            if n < 3 { Err(differs("not yet", json!({}))) } else { Ok(Done { line: "held".into(), json: json!({"ok": true}) }) }
        })
        .unwrap();
        assert_eq!(n, 3);
        assert!(d.line.contains("held on try 3"), "{}", d.line);
        assert_eq!(d.json["tries"], 3);
        let r = Retry { retry_timeout: "200ms".into(), retry_sleep: "50ms".into() };
        let e = retry(&r, || Err(differs("never", json!({})))).unwrap_err();
        assert!(e.code == 1 && e.message.starts_with("never (still so after"), "{}", e.message);
        // a wrong call is not tried again
        let mut calls = 0;
        let e = retry(&r, || {
            calls += 1;
            Err(usage("wrong"))
        })
        .unwrap_err();
        assert!(e.code == 2 && calls == 1);
        // --retry-sleep alone is a wrong call
        assert_eq!(retry(&Retry { retry_timeout: String::new(), retry_sleep: "2s".into() }, || Ok(Done { line: String::new(), json: json!({}) })).unwrap_err().code, 2);
    }

    // tests: create stand-in, check stand-in
    #[test]
    fn a_stand_in_answers_from_its_table_and_its_calls_are_counted() {
        let answers = load_answers(r#"[{"args": "^-V", "stdout": "ipmitool 1.8\n"}, {"args": "power status", "stdout": "on\n", "exit": 0}, {"stderr": "unknown\n", "exit": 3}]"#, "t").unwrap();
        assert_eq!(pick_answer(&answers, "-V").unwrap().0, 0);
        assert_eq!(pick_answer(&answers, "-H bmc power status").unwrap().0, 1);
        assert_eq!(pick_answer(&answers, "chassis").unwrap().0, 2);
        assert_eq!(load_answers(r#"[{"argz": "x"}]"#, "t").unwrap_err().code, 2);
        assert_eq!(load_answers(r#"[{"exit": 300}]"#, "t").unwrap_err().code, 2);
        assert_eq!(load_answers(r#"{"args": "x"}"#, "t").unwrap_err().code, 2);
        assert_eq!(valid_program("../x").unwrap_err().code, 2);
        // recorded calls, counted
        let d = scratch("standin");
        let st = state_dir(&d.to_string_lossy());
        std::fs::create_dir_all(&st).unwrap();
        std::fs::write(st.join("ipmitool.answers.json"), "[]").unwrap();
        std::fs::write(st.join("ipmitool.calls.jsonl"), "{\"args\":[\"power\",\"status\"]}\n{\"args\":[\"-V\"]}\n").unwrap();
        let c = |calls: Option<u64>, t: &str| check_stand_in(&CheckStandIn { program: "ipmitool".into(), into: d.to_string_lossy().into(), calls, args_contain: t.into(), output: Output::Text, retry: Retry::default() });
        assert!(c(Some(2), "").is_ok());
        assert!(c(Some(1), "power").is_ok());
        assert!(c(None, "power").is_ok());
        assert_eq!(c(Some(0), "chassis").unwrap().json["found"], 0);
        assert!(c(None, "chassis").unwrap_err().message.contains("expected a call with `chassis`"));
        assert!(c(Some(3), "").unwrap_err().message.contains("expected 3 call(s), found 2"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
