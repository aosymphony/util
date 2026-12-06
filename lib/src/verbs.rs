//! THE FILE, CHECK, WAIT AND FETCH VERBS — what a demo, an example or a
//! scenario did with `echo >`, `cp`, `rm`, `mkdir`, `cat`, `grep`, `test`,
//! `cmp`, `sha256sum`, `sleep` loops and `curl` (user-ruled 2026-12-06: a
//! demo, an example and a test contain only aoex commands).
//!
//! ```text
//! aoex util write file       --file F (--text T | --from F2) [--append] [--file-mode M]
//! aoex util copy file        --source S --target T
//! aoex util remove file      --file F [--dry-run]
//! aoex util create directory --directory D [--file-mode M]
//! aoex util show file        --file F [--lines N | --tail N]
//! aoex util check text       --file F (--contains S | --matches RE) [--count N]
//! aoex util check file       --file F (--exists | --bytes N | --min-bytes N | --file-mode M | --same-as F2 | --sha256 H)
//! aoex util check command    --exit N [--contains T] -- aoex …
//! aoex util wait             (--file F | --port P | --url U) [--timeout S]
//! aoex util fetch url        --url U [--output-file F] [--expect-status N]
//! ```
//!
//! EXIT CODES, the same for every one of them: 0 done (a check: it holds),
//! 1 not done (a check: it does not hold — the message says what was
//! expected and what was found; `wait`: the timeout passed; a file that
//! cannot be read or written), 2 the call itself is wrong (a parameter
//! missing, two that exclude each other, a value that is no number).
//!
//! EVERY VALUE MAY BE GIVEN EMPTY (a card passes every flag): empty is "not
//! given" — the shared parser's sweep drops `--flag ""` for these commands
//! (main: `SWEPT`), so a number is a number and not a text to parse here. One line on stdout says what was done; `--output json` gives the
//! same as one JSON object.

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// text for a person, json for a program.
#[derive(clap::ValueEnum, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Output {
    Text,
    Json,
}

/// What a verb did: its one line and the same as JSON.
#[derive(Debug)]
pub struct Done {
    pub line: String,
    pub json: Value,
}

/// Why a verb ended without doing it: the exit code (1 not done / the check
/// does not hold, 2 the call is wrong), the message, and — a check — the
/// JSON of what was found.
#[derive(Debug)]
pub struct Fail {
    pub code: i32,
    pub message: String,
    pub json: Option<Value>,
}

type Res = Result<Done, Fail>;

fn usage(message: impl Into<String>) -> Fail {
    Fail { code: 2, message: message.into(), json: None }
}

fn failed(message: impl Into<String>) -> Fail {
    Fail { code: 1, message: message.into(), json: None }
}

/// A check that does not hold: exit 1, the message, the JSON with `ok: false`.
fn differs(message: impl Into<String>, mut found: Value) -> Fail {
    let message = message.into();
    if let Value::Object(m) = &mut found {
        m.insert("ok".into(), json!(false));
        m.insert("reason".into(), json!(message));
    }
    Fail { code: 1, message, json: Some(found) }
}

/// Print a verb's outcome and return its exit code: the line (or the JSON)
/// on stdout; a failure as `<command> failed: <message>` on stderr (exit 1)
/// or `<command>: <message>` (exit 2), its JSON — a check's — on stdout.
pub fn finish(command: &str, output: Output, r: Res) -> i32 {
    match r {
        Ok(d) => {
            match output {
                Output::Text => println!("{}", d.line),
                Output::Json => println!("{}", d.json),
            }
            0
        }
        Err(f) => {
            if let (Output::Json, Some(j)) = (output, &f.json) {
                println!("{j}");
            }
            if f.code == 2 {
                eprintln!("{command}: {}", f.message);
            } else {
                eprintln!("{command} failed: {}", f.message);
            }
            f.code
        }
    }
}

/// A mode as it is typed: `644`, `0644`, `0o644` — the permission bits.
fn mode_bits(v: &str) -> Result<Option<u32>, Fail> {
    let t = v.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let digits = t.strip_prefix("0o").unwrap_or(t);
    match u32::from_str_radix(digits, 8) {
        Ok(m) if m <= 0o7777 => Ok(Some(m)),
        _ => Err(usage(format!("--file-mode {v}: not a mode (octal: 644, 0750)"))),
    }
}

/// A span as it is typed: `90s`, `30m`, `2h`, `1d`, `500ms`; a bare number
/// is seconds (`0.5` too).
pub fn span(flag: &str, v: &str) -> Result<Duration, Fail> {
    let t = v.trim();
    let (num, unit) = match t.find(|c: char| !(c.is_ascii_digit() || c == '.')) {
        Some(i) => (&t[..i], &t[i..]),
        None => (t, "s"),
    };
    let per = match unit {
        "ms" => 0.001,
        "s" => 1.0,
        "m" => 60.0,
        "h" => 3600.0,
        "d" => 86400.0,
        _ => return Err(usage(format!("--{flag} {v}: not a span (90s, 30m, 2h; a bare number = seconds)"))),
    };
    match num.parse::<f64>() {
        Ok(n) if n.is_finite() && n >= 0.0 => Ok(Duration::from_secs_f64(n * per)),
        _ => Err(usage(format!("--{flag} {v}: not a span (90s, 30m, 2h; a bare number = seconds)"))),
    }
}

fn set_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
}

fn make_parent(path: &Path) -> Result<(), Fail> {
    match path.parent().filter(|d| !d.as_os_str().is_empty()) {
        Some(d) => std::fs::create_dir_all(d).map_err(|e| failed(format!("create {}: {e}", d.display()))),
        None => Ok(()),
    }
}

// ───────────────────────────── write file ─────────────────────────────

#[derive(clap::Args)]
pub struct WriteFile {
    /// The file to write; the directories above it are made.
    #[arg(long, value_name = "FILE", value_hint = clap::ValueHint::AnyPath)]
    pub file: String,
    /// The text to write: one line, or several (the newlines typed in
    /// it); a newline is added at its end where it has none. Empty with
    /// no --from = an empty file.
    #[arg(long, value_name = "FILE_TEXT", default_value = "")]
    pub text: String,
    /// Take the content from this file instead of --text, byte for byte;
    /// `-` = what is piped in.
    #[arg(long, value_name = "CONTENT_FROM", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub from: String,
    /// true = add to the end of the file instead of replacing it.
    #[arg(long, value_name = "APPEND", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub append: bool,
    /// The file's mode after the write (644, 0600); empty = as it is, a
    /// new file as the account's umask gives it.
    #[arg(long = "file-mode", value_name = "FILE_MODE", default_value = "")]
    pub file_mode: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

pub fn write_file(a: &WriteFile) -> Res {
    if a.file.is_empty() {
        return Err(usage("--file is needed: the file to write"));
    }
    if !a.text.is_empty() && !a.from.is_empty() {
        return Err(usage("--text and --from exclude each other: the content is typed or taken from a file"));
    }
    let mode = mode_bits(&a.file_mode)?;
    let content: Vec<u8> = if a.from == "-" {
        let mut b = Vec::new();
        std::io::stdin().read_to_end(&mut b).map_err(|e| failed(format!("read stdin: {e}")))?;
        b
    } else if !a.from.is_empty() {
        std::fs::read(&a.from).map_err(|e| failed(format!("read {}: {e}", a.from)))?
    } else {
        let mut t = a.text.clone().into_bytes();
        if !t.is_empty() && t.last() != Some(&b'\n') {
            t.push(b'\n');
        }
        t
    };
    let path = Path::new(&a.file);
    make_parent(path)?;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .append(a.append)
        .truncate(!a.append)
        .open(path)
        .map_err(|e| failed(format!("open {}: {e}", a.file)))?;
    f.write_all(&content).map_err(|e| failed(format!("write {}: {e}", a.file)))?;
    drop(f);
    if let Some(m) = mode {
        set_mode(path, m).map_err(|e| failed(format!("set the mode of {}: {e}", a.file)))?;
    }
    let n = content.len();
    let did = if a.append { "appended" } else { "wrote" };
    let to = if a.append { "to " } else { "" };
    Ok(Done {
        line: format!("{did} {n} byte(s) {to}{}", a.file),
        json: json!({"file": a.file, "bytes": n, "appended": a.append}),
    })
}

// ───────────────────────────── copy file ──────────────────────────────

#[derive(clap::Args)]
pub struct CopyFile {
    /// The file to copy.
    #[arg(long, value_name = "SOURCE", value_hint = clap::ValueHint::AnyPath)]
    pub source: String,
    /// Where the copy goes: a file name, or a directory that is there (the
    /// copy keeps the source's name in it). The directories above a file
    /// name are made; a file that is there is replaced.
    #[arg(long, value_name = "TARGET", value_hint = clap::ValueHint::AnyPath)]
    pub target: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

pub fn copy_file(a: &CopyFile) -> Res {
    if a.source.is_empty() || a.target.is_empty() {
        return Err(usage("--source and --target are needed: the file and where its copy goes"));
    }
    let src = Path::new(&a.source);
    let md = std::fs::metadata(src).map_err(|e| failed(format!("{}: {e}", a.source)))?;
    if md.is_dir() {
        return Err(usage(format!("{} is a directory: copy file copies one file (a tree: aoex pkmg pack | unpack, aoex util testdata)", a.source)));
    }
    let mut dst = PathBuf::from(&a.target);
    if dst.is_dir() || a.target.ends_with('/') {
        if !dst.is_dir() {
            return Err(failed(format!("{}: no such directory", a.target)));
        }
        dst = dst.join(src.file_name().ok_or_else(|| usage(format!("{}: no file name", a.source)))?);
    } else {
        make_parent(&dst)?;
    }
    // (std::fs::copy keeps the source's mode)
    let n = std::fs::copy(src, &dst).map_err(|e| failed(format!("copy {} to {}: {e}", a.source, dst.display())))?;
    Ok(Done {
        line: format!("copied {} to {} ({n} byte(s))", a.source, dst.display()),
        json: json!({"source": a.source, "target": dst.display().to_string(), "bytes": n}),
    })
}

// ───────────────────────────── remove file ────────────────────────────

#[derive(clap::Args)]
pub struct RemoveFile {
    /// The file (or link) to remove. A file that is not there is no
    /// error: the command says so and ends 0 (a step run again is safe).
    /// A directory is refused.
    #[arg(long, value_name = "FILE", value_hint = clap::ValueHint::AnyPath)]
    pub file: String,
    /// true = remove nothing: say what would be removed.
    #[arg(long = "dry-run", value_name = "DRY_RUN", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub dry_run: bool,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

pub fn remove_file(a: &RemoveFile) -> Res {
    if a.file.is_empty() {
        return Err(usage("--file is needed: the file to remove"));
    }
    let path = Path::new(&a.file);
    let md = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Done {
                line: format!("{}: not there, nothing removed", a.file),
                json: json!({"file": a.file, "removed": false, "existed": false, "dry_run": a.dry_run}),
            });
        }
        Err(e) => return Err(failed(format!("{}: {e}", a.file))),
    };
    if md.is_dir() {
        return Err(usage(format!("{} is a directory: remove file removes one file", a.file)));
    }
    let n = md.len();
    if a.dry_run {
        command_spec::dry_run::say(
            "util",
            "remove file",
            command_spec::dry_run::NOTHING_CHANGED,
            &[("command", "aoex util remove file"), ("summary", &format!("would remove {} ({n} byte(s))", a.file))],
        );
        return Ok(Done {
            line: format!("would remove {} ({n} byte(s))", a.file),
            json: json!({"file": a.file, "removed": false, "existed": true, "bytes": n, "dry_run": true}),
        });
    }
    std::fs::remove_file(path).map_err(|e| failed(format!("remove {}: {e}", a.file)))?;
    Ok(Done {
        line: format!("removed {} ({n} byte(s))", a.file),
        json: json!({"file": a.file, "removed": true, "existed": true, "bytes": n, "dry_run": false}),
    })
}

// ─────────────────────────── create directory ─────────────────────────

#[derive(clap::Args)]
pub struct CreateDirectory {
    /// The directory to make, with the directories above it. One that is
    /// there is no error.
    #[arg(long, value_name = "DIRECTORY", value_hint = clap::ValueHint::AnyPath)]
    pub directory: String,
    /// The directory's mode (750, 0700); empty = as the account's umask
    /// gives it, one that is there as it is.
    #[arg(long = "file-mode", value_name = "FILE_MODE", default_value = "")]
    pub file_mode: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

pub fn create_directory(a: &CreateDirectory) -> Res {
    if a.directory.is_empty() {
        return Err(usage("--directory is needed: the directory to make"));
    }
    let mode = mode_bits(&a.file_mode)?;
    let path = Path::new(&a.directory);
    let was = path.is_dir();
    if !was && path.exists() {
        return Err(failed(format!("{} is there and is no directory", a.directory)));
    }
    std::fs::create_dir_all(path).map_err(|e| failed(format!("create {}: {e}", a.directory)))?;
    if let Some(m) = mode {
        set_mode(path, m).map_err(|e| failed(format!("set the mode of {}: {e}", a.directory)))?;
    }
    Ok(Done {
        line: if was { format!("{}: already there", a.directory) } else { format!("created {}", a.directory) },
        json: json!({"directory": a.directory, "created": !was}),
    })
}

// ───────────────────────────── show file ──────────────────────────────

#[derive(clap::Args)]
pub struct ShowFile {
    /// The file to print.
    #[arg(long, value_name = "FILE", value_hint = clap::ValueHint::AnyPath)]
    pub file: String,
    /// Only the first this many lines; empty = the whole file.
    #[arg(long, value_name = "LINES")]
    pub lines: Option<u64>,
    /// Only the last this many lines; empty = the whole file.
    #[arg(long, value_name = "TAIL_LINES")]
    pub tail: Option<u64>,
}

/// The first `lines` or the last `tail` lines of `content` (a line keeps
/// its newline; the last line may have none).
pub fn cut_lines(content: &[u8], lines: Option<u64>, tail: Option<u64>) -> &[u8] {
    let ends: Vec<usize> = content.iter().enumerate().filter(|(_, b)| **b == b'\n').map(|(i, _)| i + 1).collect();
    // the start of every line
    let mut starts: Vec<usize> = std::iter::once(0).chain(ends.iter().copied()).filter(|s| *s < content.len()).collect();
    starts.dedup();
    if let Some(n) = lines {
        let n = n as usize;
        return if n >= starts.len() { content } else { &content[..starts[n]] };
    }
    if let Some(n) = tail {
        let n = n as usize;
        return if n >= starts.len() { content } else if n == 0 { &content[content.len()..] } else { &content[starts[starts.len() - n]..] };
    }
    content
}

/// `show file`: the file's bytes on stdout — its exit code.
pub fn show_file(a: &ShowFile) -> i32 {
    let run = || -> Result<(), Fail> {
        if a.file.is_empty() {
            return Err(usage("--file is needed: the file to print"));
        }
        let (lines, tail) = (a.lines, a.tail);
        if lines.is_some() && tail.is_some() {
            return Err(usage("--lines and --tail exclude each other: the first lines or the last"));
        }
        let content = std::fs::read(&a.file).map_err(|e| failed(format!("read {}: {e}", a.file)))?;
        let part = cut_lines(&content, lines, tail);
        let mut out = std::io::stdout().lock();
        // (a reader that closed the pipe has what it wanted)
        let _ = out.write_all(part).and_then(|()| out.flush());
        Ok(())
    };
    match run() {
        Ok(()) => 0,
        Err(f) => {
            if f.code == 2 {
                eprintln!("show file: {}", f.message);
            } else {
                eprintln!("show file failed: {}", f.message);
            }
            f.code
        }
    }
}

// ───────────────────────────── check text ─────────────────────────────

#[derive(clap::Args)]
pub struct CheckText {
    /// The text to check: a file, or `-` = what is piped in.
    #[arg(long, value_name = "FILE", value_hint = clap::ValueHint::AnyPath)]
    pub file: String,
    /// A line must contain this text, as it is typed (no pattern). Empty
    /// = not checked.
    #[arg(long, value_name = "CONTAINS", default_value = "")]
    pub contains: String,
    /// A line must match this regular expression (`^done`, `rc=[0-9]+$`).
    /// Empty = not checked.
    #[arg(long, value_name = "MATCHES", default_value = "")]
    pub matches: String,
    /// Exactly this many lines must contain the text or match the
    /// expression — 0 = no line does; with neither, the text has exactly
    /// this many lines. Empty = at least one line.
    #[arg(long, value_name = "LINE_COUNT")]
    pub count: Option<u64>,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

pub fn check_text(a: &CheckText) -> Res {
    if a.file.is_empty() {
        return Err(usage("--file is needed: the text to check (`-` = what is piped in)"));
    }
    let count = a.count;
    if a.contains.is_empty() && a.matches.is_empty() && count.is_none() {
        return Err(usage("no check given — name --contains, --matches or --count, or the check would pass without checking anything"));
    }
    let re = if a.matches.is_empty() {
        None
    } else {
        Some(regex::Regex::new(&a.matches).map_err(|e| usage(format!("--matches {}: not a regular expression: {e}", a.matches)))?)
    };
    let raw = if a.file == "-" {
        let mut b = Vec::new();
        std::io::stdin().read_to_end(&mut b).map_err(|e| failed(format!("read stdin: {e}")))?;
        b
    } else {
        std::fs::read(&a.file).map_err(|e| failed(format!("read {}: {e}", a.file)))?
    };
    let text = String::from_utf8_lossy(&raw);
    let name = if a.file == "-" { "<stdin>" } else { a.file.as_str() };
    check_text_in(name, &text, &a.contains, re.as_ref(), count)
}

/// The check itself, on the text read.
pub fn check_text_in(name: &str, text: &str, contains: &str, re: Option<&regex::Regex>, count: Option<u64>) -> Res {
    let total = text.lines().count() as u64;
    let hit = |l: &str| (contains.is_empty() || l.contains(contains)) && re.is_none_or(|r| r.is_match(l));
    let found = text.lines().filter(|l| hit(l)).count() as u64;
    let mut what = Vec::new();
    if !contains.is_empty() {
        what.push(format!("containing `{contains}`"));
    }
    if let Some(r) = re {
        what.push(format!("matching `{}`", r.as_str()));
    }
    let what = what.join(" and ");
    let j = json!({"ok": true, "file": name, "lines": total, "found": found,
                   "contains": contains, "matches": re.map(|r| r.as_str()).unwrap_or(""), "count": count});
    if what.is_empty() {
        // --count alone: the text's lines
        let want = count.unwrap_or(0);
        return if total == want {
            Ok(Done { line: format!("{name}: {total} line(s), as expected"), json: j })
        } else {
            Err(differs(format!("{name}: expected {want} line(s), found {total}"), j))
        };
    }
    match count {
        Some(want) if found == want => Ok(Done { line: format!("{name}: {found} line(s) {what}, as expected"), json: j }),
        Some(want) => Err(differs(format!("{name}: expected {want} line(s) {what}, found {found} (of {total} line(s))"), j)),
        None if found > 0 => Ok(Done { line: format!("{name}: {found} line(s) {what}"), json: j }),
        None => Err(differs(format!("{name}: expected a line {what}, found none (in {total} line(s))"), j)),
    }
}

// ───────────────────────────── check file ─────────────────────────────

#[derive(clap::Args)]
pub struct CheckFile {
    /// The file to check (--exists alone: a file, a directory or a link).
    #[arg(long, value_name = "FILE", value_hint = clap::ValueHint::AnyPath)]
    pub file: String,
    /// It must be there (`true`) or must not be there (`false`). Empty =
    /// not checked (every other check needs it there).
    #[arg(long, value_name = "EXISTS", num_args = 0..=1, default_missing_value = "true", action = clap::ArgAction::Set)]
    pub exists: Option<bool>,
    /// It must be exactly this many bytes long. Empty = not checked.
    #[arg(long, value_name = "BYTES")]
    pub bytes: Option<u64>,
    /// It must be at least this many bytes long (1 = not empty). Empty =
    /// not checked.
    #[arg(long = "min-bytes", value_name = "MIN_BYTES")]
    pub min_bytes: Option<u64>,
    /// Its permission bits must be exactly these (644, 0600). Empty =
    /// not checked.
    #[arg(long = "file-mode", value_name = "FILE_MODE", default_value = "")]
    pub file_mode: String,
    /// Its content must be this file's, byte for byte. Empty = not
    /// checked.
    #[arg(long = "same-as", value_name = "SAME_AS", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub same_as: String,
    /// Its SHA-256 must be this (64 hex digits; `sha256:` in front is
    /// taken). Empty = not checked.
    #[arg(long, value_name = "SHA256", default_value = "")]
    pub sha256: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn check_file(a: &CheckFile) -> Res {
    use std::os::unix::fs::PermissionsExt;
    if a.file.is_empty() {
        return Err(usage("--file is needed: the file to check"));
    }
    let (exists, bytes, min_bytes) = (a.exists, a.bytes, a.min_bytes);
    let mode = mode_bits(&a.file_mode)?;
    let sha = a.sha256.trim().trim_start_matches("sha256:").to_ascii_lowercase();
    if !sha.is_empty() && (sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err(usage(format!("--sha256 {}: not a SHA-256 (64 hex digits)", a.sha256)));
    }
    let others = bytes.is_some() || min_bytes.is_some() || mode.is_some() || !a.same_as.is_empty() || !sha.is_empty();
    if exists.is_none() && !others {
        return Err(usage("no check given — name --exists, --bytes, --min-bytes, --file-mode, --same-as or --sha256, or the check would pass without checking anything"));
    }
    if exists == Some(false) && others {
        return Err(usage("--exists false excludes every other check: a file that is not there has no size, mode or content"));
    }
    let f = &a.file;
    let path = Path::new(f);
    let md = std::fs::metadata(path).ok();
    // (a dangling link is there)
    let is = md.is_some() || std::fs::symlink_metadata(path).is_ok();
    let mut j = json!({"ok": true, "file": f, "exists": is});
    if exists == Some(false) {
        return if is { Err(differs(format!("{f}: expected not to be there, but it is"), j)) } else { Ok(Done { line: format!("{f}: not there, as expected"), json: j }) };
    }
    let Some(md) = md else {
        return Err(differs(format!("{f}: expected to be there, but it is not"), j));
    };
    let mut held = vec!["is there".to_string()];
    let size = md.len();
    j["bytes"] = json!(size);
    if let Some(want) = bytes {
        if size != want {
            return Err(differs(format!("{f}: expected {want} byte(s), found {size}"), j));
        }
        held.push(format!("{size} byte(s)"));
    }
    if let Some(min) = min_bytes {
        if size < min {
            return Err(differs(format!("{f}: expected at least {min} byte(s), found {size}"), j));
        }
        held.push(format!("{size} byte(s) (at least {min})"));
    }
    let has = md.permissions().mode() & 0o7777;
    j["file_mode"] = json!(format!("{has:04o}"));
    if let Some(want) = mode {
        if has != want {
            return Err(differs(format!("{f}: expected mode {want:04o}, found {has:04o}"), j));
        }
        held.push(format!("mode {has:04o}"));
    }
    if !a.same_as.is_empty() || !sha.is_empty() {
        if md.is_dir() {
            return Err(usage(format!("{f} is a directory: --same-as and --sha256 check one file's content")));
        }
        let mine = std::fs::read(path).map_err(|e| failed(format!("read {f}: {e}")))?;
        if !a.same_as.is_empty() {
            let other = std::fs::read(&a.same_as).map_err(|e| failed(format!("read {}: {e}", a.same_as)))?;
            if mine != other {
                let at = mine.iter().zip(other.iter()).position(|(x, y)| x != y).unwrap_or(mine.len().min(other.len()));
                let msg = if mine.len() != other.len() && at == mine.len().min(other.len()) {
                    format!("{f}: expected the content of {} ({} byte(s)), found {} byte(s) — the same up to byte {at}", a.same_as, other.len(), mine.len())
                } else {
                    format!("{f}: expected the content of {}, found another — the first difference is at byte {}", a.same_as, at + 1)
                };
                return Err(differs(msg, j));
            }
            held.push(format!("the same as {}", a.same_as));
        }
        if !sha.is_empty() {
            let got = sha256_hex(&mine);
            j["sha256"] = json!(got);
            if got != sha {
                return Err(differs(format!("{f}: expected sha256 {sha}, found {got}"), j));
            }
            held.push(format!("sha256 {got}"));
        }
    }
    Ok(Done { line: format!("{f}: {}", held.join(", ")), json: j })
}

// ──────────────────────────── check command ───────────────────────────

#[derive(clap::Args)]
pub struct CheckCommand {
    /// The exit code the command must end with (0 = it must succeed; 2,
    /// 3 … = the refusal it must answer with).
    #[arg(long, value_name = "EXIT_CODE", default_value_t = 0)]
    pub exit: i32,
    /// What the command prints (stdout and stderr) must contain this
    /// text. Empty = not checked.
    #[arg(long, value_name = "CONTAINS", default_value = "")]
    pub contains: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
    /// The command to run, as one value: an aoex command (`aoex <family>
    /// <command> …`), its words quoted as a shell quotes them; empty =
    /// the command follows `--`, word for word (a typed call).
    #[arg(long = "command-line", value_name = "COMMAND_LINE", default_value = "")]
    pub command_line: String,
    /// The command's words after `--` (the typed form of --command-line).
    #[arg(value_name = "COMMAND_WORDS", last = true, num_args = 0.., allow_hyphen_values = true, hide = true)]
    pub words: Vec<String>,
}

/// `check command`: run the aoex command, compare how it ended. `aoex` is
/// the program the caller names (`$AO_AOEX`, else `aoex` on PATH).
pub fn check_command(a: &CheckCommand, aoex: &str) -> Res {
    let want = a.exit;
    if !a.command_line.trim().is_empty() && !a.words.is_empty() {
        return Err(usage("the command is given twice: --command-line and after `--`"));
    }
    let words: Vec<String> = if a.words.is_empty() {
        shlex::split(&a.command_line).ok_or_else(|| usage(format!("--command-line {}: a quote is left open", a.command_line)))?
    } else {
        a.words.clone()
    };
    let Some(first) = words.first() else {
        return Err(usage("no command given — after `--`: aoex <family> <command> …"));
    };
    if Path::new(first).file_name().and_then(|n| n.to_str()) != Some("aoex") {
        return Err(usage(format!("`{first}` is no aoex command: check command runs `aoex <family> <command> …` only")));
    }
    let shown = words.join(" ");
    let program = if first == "aoex" { aoex } else { first.as_str() };
    let out = std::process::Command::new(program)
        .args(&words[1..])
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| Fail { code: 2, message: format!("run {program}: {e}"), json: None })?;
    let got = {
        use std::os::unix::process::ExitStatusExt;
        out.status.code().or_else(|| out.status.signal().map(|s| 128 + s)).unwrap_or(1)
    };
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let j = json!({"ok": true, "command": words, "exit": got, "expected_exit": want,
                   "contains": a.contains, "stdout": stdout, "stderr": stderr});
    let printed = || {
        let mut s = String::new();
        for (name, t) in [("stdout", &stdout), ("stderr", &stderr)] {
            if !t.trim().is_empty() {
                s.push_str(&format!("\n--- its {name} ---\n{}", t.trim_end()));
            }
        }
        s
    };
    if got != want {
        return Err(differs(format!("`{shown}`: expected exit {want}, found {got}{}", printed()), j));
    }
    if !a.contains.is_empty() && !stdout.contains(a.contains.as_str()) && !stderr.contains(a.contains.as_str()) {
        return Err(differs(format!("`{shown}`: exit {got} as expected, but its output does not contain `{}`{}", a.contains, printed()), j));
    }
    let with = if a.contains.is_empty() { String::new() } else { format!(", its output contains `{}`", a.contains) };
    Ok(Done { line: format!("`{shown}`: exit {got}, as expected{with}"), json: j })
}

// ──────────────────────────────── wait ────────────────────────────────

#[derive(clap::Args)]
pub struct WaitArgs {
    /// Wait until this file (or directory) is there; empty = another
    /// condition is named.
    #[arg(long, value_name = "FILE", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub file: String,
    /// Wait until this TCP port takes a connection (on --host); empty =
    /// another condition is named.
    #[arg(long, value_name = "PORT")]
    pub port: Option<u16>,
    /// The host of --port.
    #[arg(long, value_name = "HOST", default_value = "127.0.0.1")]
    pub host: String,
    /// Wait until a GET of this URL is answered with a status below 400
    /// (http://; https:// through curl); empty = another condition is
    /// named.
    #[arg(long, value_name = "URL", default_value = "")]
    pub url: String,
    /// The longest it waits — 90s, 5m; a bare number = seconds. Past it
    /// the command ends 1.
    #[arg(long, value_name = "TIMEOUT", default_value = "60s")]
    pub timeout: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

/// How long `wait` sleeps between two looks.
const WAIT_STEP: Duration = Duration::from_millis(100);

pub fn wait(a: &WaitArgs) -> Res {
    let given = [!a.file.is_empty(), a.port.is_some(), !a.url.is_empty()].iter().filter(|x| **x).count();
    if given != 1 {
        return Err(usage("name exactly one condition: --file, --port or --url"));
    }
    let timeout_text = if a.timeout.trim().is_empty() { "60s" } else { a.timeout.trim() };
    let timeout = span("timeout", timeout_text)?;
    // (a bare number is seconds: say so)
    let timeout_text = if timeout_text.ends_with(|c: char| c.is_ascii_digit()) { format!("{timeout_text}s") } else { timeout_text.to_string() };
    let (what, kind): (String, &str) = if !a.file.is_empty() {
        (a.file.clone(), "file")
    } else if let Some(p) = a.port {
        (format!("{}:{p}", a.host), "port")
    } else {
        parse_url(&a.url)?;
        (a.url.clone(), "url")
    };
    let holds = |left: Duration| -> bool {
        let one = left.clamp(Duration::from_millis(50), Duration::from_secs(2));
        match kind {
            "file" => std::fs::symlink_metadata(&a.file).is_ok(),
            "port" => connect(&what, one).is_ok(),
            _ => get(&a.url, one.max(Duration::from_secs(1))).is_ok_and(|r| r.status < 400),
        }
    };
    let start = Instant::now();
    loop {
        let waited = start.elapsed();
        if holds(timeout.saturating_sub(waited)) {
            let waited = start.elapsed().as_secs_f64();
            return Ok(Done {
                line: format!("{kind} {what}: there after {waited:.1}s"),
                json: json!({"ok": true, "kind": kind, "what": what, "waited_seconds": waited}),
            });
        }
        if start.elapsed() >= timeout {
            let waited = start.elapsed().as_secs_f64();
            let state = match kind {
                "file" => "not there",
                "port" => "takes no connection",
                _ => "gives no answer below status 400",
            };
            return Err(differs(
                format!("{kind} {what}: {state} after {timeout_text}"),
                json!({"kind": kind, "what": what, "waited_seconds": waited}),
            ));
        }
        std::thread::sleep(WAIT_STEP.min(timeout.saturating_sub(start.elapsed())));
    }
}

fn connect(addr: &str, timeout: Duration) -> std::io::Result<std::net::TcpStream> {
    use std::net::ToSocketAddrs;
    let mut last = std::io::Error::new(std::io::ErrorKind::NotFound, format!("{addr}: no address"));
    for sa in addr.to_socket_addrs()? {
        match std::net::TcpStream::connect_timeout(&sa, timeout) {
            Ok(s) => return Ok(s),
            Err(e) => last = e,
        }
    }
    Err(last)
}

// ────────────────────────────── fetch url ─────────────────────────────

#[derive(clap::Args)]
pub struct FetchUrl {
    /// The URL to GET: http://HOST[:PORT]/PATH (https:// through curl,
    /// where it is installed).
    #[arg(long, value_name = "URL")]
    pub url: String,
    /// Write the answer's body into this file; empty = print it.
    #[arg(long = "output-file", value_name = "OUTPUT_FILE", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub output_file: String,
    /// The status the answer must have (200, 404, 503); empty = any
    /// status from 200 to 299.
    #[arg(long = "expect-status", value_name = "EXPECT_STATUS")]
    pub expect_status: Option<u16>,
    /// The longest the request may take — 30s, 2m; a bare number =
    /// seconds.
    #[arg(long, value_name = "TIMEOUT", default_value = "30s")]
    pub timeout: String,
}

/// An HTTP answer: its status and body.
#[derive(Debug)]
pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
}

/// The parts of an http:// or https:// URL: (tls, host, port, path).
pub fn parse_url(url: &str) -> Result<(bool, String, u16, String), Fail> {
    let (tls, rest) = if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else {
        return Err(usage(format!("--url {url}: not a URL (http://HOST[:PORT]/PATH or https://…)")));
    };
    let (authority, path) = match rest.find(['/', '?']) {
        Some(i) if rest.as_bytes()[i] == b'/' => (&rest[..i], rest[i..].to_string()),
        Some(i) => (&rest[..i], format!("/{}", &rest[i..])),
        None => (rest, "/".to_string()),
    };
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let (host, port) = if let Some(end) = authority.strip_prefix('[').and_then(|a| a.find(']')) {
        // [v6]:port
        let host = &authority[1..=end];
        (host.to_string(), authority[end + 2..].strip_prefix(':').map(str::to_string))
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), Some(p.to_string())),
            None => (authority.to_string(), None),
        }
    };
    if host.is_empty() {
        return Err(usage(format!("--url {url}: no host")));
    }
    let port = match port {
        Some(p) => p.parse::<u16>().map_err(|_| usage(format!("--url {url}: `{p}` is no port")))?,
        None if tls => 443,
        None => 80,
    };
    Ok((tls, host, port, path))
}

/// GET `url`: http:// with this process's own client (HTTP/1.1, one
/// request, the connection closed), https:// through `curl`. No redirect
/// is followed: the answer is what the URL itself gives.
pub fn get(url: &str, timeout: Duration) -> Result<Answer, Fail> {
    let (tls, host, port, path) = parse_url(url)?;
    if tls {
        return get_curl(url, timeout);
    }
    let io = |what: &str, e: std::io::Error| failed(format!("{url}: {what}: {e}"));
    let addr = if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") };
    let mut s = connect(&addr, timeout).map_err(|e| io("connect", e))?;
    s.set_read_timeout(Some(timeout)).and_then(|()| s.set_write_timeout(Some(timeout))).map_err(|e| io("connect", e))?;
    let host_header = if port == 80 { host.clone() } else { addr.clone() };
    let req = format!("GET {path} HTTP/1.1\r\nHost: {host_header}\r\nUser-Agent: aoex-util\r\nAccept: */*\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).map_err(|e| io("send", e))?;
    let mut raw = Vec::new();
    // (a server that resets after its answer has still answered)
    if let Err(e) = s.read_to_end(&mut raw) {
        if raw.is_empty() {
            return Err(io("read", e));
        }
    }
    parse_answer(&raw).ok_or_else(|| failed(format!("{url}: the answer is no HTTP ({} byte(s))", raw.len())))
}

/// An HTTP/1.x answer read to its end: the status and the body (chunked
/// or by its length).
pub fn parse_answer(raw: &[u8]) -> Option<Answer> {
    let head_end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&raw[..head_end]);
    let mut lines = head.split("\r\n");
    let status: u16 = lines.next()?.strip_prefix("HTTP/")?.split_whitespace().nth(1)?.parse().ok()?;
    let header = |name: &str| {
        head.split("\r\n").skip(1).find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim().eq_ignore_ascii_case(name).then(|| v.trim().to_string())
        })
    };
    let rest = &raw[head_end + 4..];
    let body = if header("transfer-encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked")) {
        let mut out = Vec::new();
        let mut at = 0;
        loop {
            let nl = rest[at..].windows(2).position(|w| w == b"\r\n")? + at;
            let size_text = String::from_utf8_lossy(&rest[at..nl]);
            let size = usize::from_str_radix(size_text.split(';').next()?.trim(), 16).ok()?;
            if size == 0 {
                break;
            }
            let from = nl + 2;
            out.extend_from_slice(rest.get(from..from + size)?);
            at = from + size + 2;
            if at > rest.len() {
                break;
            }
        }
        out
    } else {
        match header("content-length").and_then(|v| v.parse::<usize>().ok()) {
            Some(n) if n <= rest.len() => rest[..n].to_vec(),
            _ => rest.to_vec(),
        }
    };
    Some(Answer { status, body })
}

fn get_curl(url: &str, timeout: Duration) -> Result<Answer, Fail> {
    let secs = format!("{:.3}", timeout.as_secs_f64().max(0.001));
    let out = std::process::Command::new("curl")
        .args(["--silent", "--show-error", "--max-time", &secs, "--write-out", "\n%{http_code}", "--", url])
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| Fail { code: 2, message: format!("{url}: an https:// URL is fetched through curl: {e}"), json: None })?;
    if !out.status.success() {
        return Err(failed(format!("{url}: {}", String::from_utf8_lossy(&out.stderr).trim())));
    }
    let cut = out.stdout.iter().rposition(|b| *b == b'\n').ok_or_else(|| failed(format!("{url}: no answer")))?;
    let status = String::from_utf8_lossy(&out.stdout[cut + 1..]).trim().parse::<u16>().map_err(|_| failed(format!("{url}: no status")))?;
    Ok(Answer { status, body: out.stdout[..cut].to_vec() })
}

/// `fetch url`: the body on stdout (or in --output-file, then one line) —
/// its exit code.
pub fn fetch_url(a: &FetchUrl) -> i32 {
    let run = || -> Result<Option<String>, Fail> {
        if a.url.is_empty() {
            return Err(usage("--url is needed: the URL to GET"));
        }
        let want = a.expect_status;
        let timeout = span("timeout", if a.timeout.trim().is_empty() { "30s" } else { &a.timeout })?;
        let ans = get(&a.url, timeout)?;
        let ok = match want {
            Some(w) => ans.status == w,
            None => (200..300).contains(&ans.status),
        };
        if !ok {
            let expected = want.map_or_else(|| "a status from 200 to 299".to_string(), |w| format!("status {w}"));
            let body = String::from_utf8_lossy(&ans.body);
            let body = body.trim();
            let shown = if body.is_empty() { String::new() } else { format!(" — {}", body.chars().take(300).collect::<String>()) };
            return Err(failed(format!("{}: expected {expected}, found status {}{shown}", a.url, ans.status)));
        }
        if a.output_file.is_empty() {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(&ans.body).and_then(|()| out.flush());
            return Ok(None);
        }
        let path = Path::new(&a.output_file);
        make_parent(path)?;
        std::fs::write(path, &ans.body).map_err(|e| failed(format!("write {}: {e}", a.output_file)))?;
        Ok(Some(format!("fetched {}: status {}, {} byte(s) written to {}", a.url, ans.status, ans.body.len(), a.output_file)))
    };
    match run() {
        Ok(line) => {
            if let Some(l) = line {
                println!("{l}");
            }
            0
        }
        Err(f) => {
            if f.code == 2 {
                eprintln!("fetch url: {}", f.message);
            } else {
                eprintln!("fetch url failed: {}", f.message);
            }
            f.code
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("util-verbs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn s(p: &Path) -> String {
        p.to_str().unwrap().to_string()
    }

    fn write_args(file: &Path) -> WriteFile {
        WriteFile { file: s(file), text: String::new(), from: String::new(), append: false, file_mode: String::new(), output: Output::Text }
    }

    // tests: write file
    #[test]
    fn write_file_writes_text_with_a_newline_appends_copies_and_sets_the_mode() {
        let d = scratch("write");
        let f = d.join("deep/er/a.txt");
        let done = write_file(&WriteFile { text: "new".into(), ..write_args(&f) }).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "new\n");
        assert_eq!(done.line, format!("wrote 4 byte(s) {}", f.display()));
        assert_eq!(done.json["bytes"], 4);
        // a text that ends in a newline gets no second one; append adds
        write_file(&WriteFile { text: "two\n".into(), append: true, ..write_args(&f) }).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "new\ntwo\n");
        // --from: byte for byte, no newline added; the mode set
        let bin = d.join("bin");
        std::fs::write(&bin, [0u8, 159, 146, 150]).unwrap();
        let g = d.join("g");
        write_file(&WriteFile { from: s(&bin), file_mode: "0600".into(), ..write_args(&g) }).unwrap();
        assert_eq!(std::fs::read(&g).unwrap(), [0u8, 159, 146, 150]);
        assert_eq!(std::fs::metadata(&g).unwrap().permissions().mode() & 0o7777, 0o600);
        // neither: an empty file; a write replaces
        write_file(&write_args(&f)).unwrap();
        assert_eq!(std::fs::read(&f).unwrap().len(), 0);
        // both, a bad mode, a missing --from: refused, each with its code
        assert_eq!(write_file(&WriteFile { text: "x".into(), from: s(&bin), ..write_args(&f) }).unwrap_err().code, 2);
        assert_eq!(write_file(&WriteFile { file_mode: "rw".into(), ..write_args(&f) }).unwrap_err().code, 2);
        let e = write_file(&WriteFile { from: s(&d.join("none")), ..write_args(&f) }).unwrap_err();
        assert_eq!(e.code, 1);
        assert!(e.message.contains("none"), "{}", e.message);
        let _ = std::fs::remove_dir_all(&d);
    }

    // tests: copy file
    #[test]
    fn copy_file_copies_to_a_name_or_into_a_directory_and_refuses_a_tree() {
        let d = scratch("copy");
        let src = d.join("prices.csv");
        std::fs::write(&src, "a;1\nb;2\n").unwrap();
        std::fs::set_permissions(&src, std::fs::Permissions::from_mode(0o640)).unwrap();
        std::fs::create_dir(d.join("work")).unwrap();
        // into a directory: the name kept, the mode kept
        let done = copy_file(&CopyFile { source: s(&src), target: format!("{}/", s(&d.join("work"))), output: Output::Text }).unwrap();
        let copy = d.join("work/prices.csv");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "a;1\nb;2\n");
        assert_eq!(std::fs::metadata(&copy).unwrap().permissions().mode() & 0o7777, 0o640);
        assert_eq!(done.json["bytes"], 8);
        assert!(done.line.starts_with("copied ") && done.line.ends_with("(8 byte(s))"), "{}", done.line);
        // to a name, its directories made
        copy_file(&CopyFile { source: s(&src), target: s(&d.join("x/y/z.csv")), output: Output::Text }).unwrap();
        assert!(d.join("x/y/z.csv").is_file());
        // a directory that is not there, a tree as source, a missing source
        assert_eq!(copy_file(&CopyFile { source: s(&src), target: format!("{}/", s(&d.join("nodir"))), output: Output::Text }).unwrap_err().code, 1);
        assert_eq!(copy_file(&CopyFile { source: s(&d.join("work")), target: s(&d.join("w2")), output: Output::Text }).unwrap_err().code, 2);
        assert_eq!(copy_file(&CopyFile { source: s(&d.join("none")), target: s(&d.join("w2")), output: Output::Text }).unwrap_err().code, 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    // tests: remove file
    #[test]
    fn remove_file_removes_once_keeps_under_dry_run_and_refuses_a_directory() {
        let d = scratch("remove");
        let f = d.join("order-2001.txt");
        std::fs::write(&f, "old\n").unwrap();
        let dry = remove_file(&RemoveFile { file: s(&f), dry_run: true, output: Output::Text }).unwrap();
        assert!(f.is_file(), "a dry run removes nothing");
        assert_eq!(dry.line, format!("would remove {} (4 byte(s))", f.display()));
        assert_eq!(dry.json["removed"], false);
        let done = remove_file(&RemoveFile { file: s(&f), dry_run: false, output: Output::Text }).unwrap();
        assert!(!f.exists());
        assert_eq!(done.line, format!("removed {} (4 byte(s))", f.display()));
        // again: not there, exit 0
        let again = remove_file(&RemoveFile { file: s(&f), dry_run: false, output: Output::Text }).unwrap();
        assert!(again.line.ends_with("not there, nothing removed"), "{}", again.line);
        assert_eq!(again.json["existed"], false);
        // a directory is refused and stays
        let e = remove_file(&RemoveFile { file: s(&d), dry_run: false, output: Output::Text }).unwrap_err();
        assert_eq!(e.code, 2);
        assert!(d.is_dir());
        let _ = std::fs::remove_dir_all(&d);
    }

    // tests: create directory
    #[test]
    fn create_directory_makes_the_path_once_and_refuses_a_file_in_its_place() {
        let d = scratch("mkdir");
        let dir = d.join("srv/shop/archive");
        let done = create_directory(&CreateDirectory { directory: s(&dir), file_mode: "750".into(), output: Output::Text }).unwrap();
        assert!(dir.is_dir());
        assert_eq!(done.line, format!("created {}", dir.display()));
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o7777, 0o750);
        let again = create_directory(&CreateDirectory { directory: s(&dir), file_mode: String::new(), output: Output::Text }).unwrap();
        assert_eq!(again.json["created"], false);
        assert!(again.line.ends_with("already there"));
        let f = d.join("file");
        std::fs::write(&f, "").unwrap();
        assert_eq!(create_directory(&CreateDirectory { directory: s(&f), file_mode: String::new(), output: Output::Text }).unwrap_err().code, 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    // tests: show file
    #[test]
    fn show_file_cuts_the_first_or_the_last_lines() {
        let t = b"1\n2\n3\n4";
        assert_eq!(cut_lines(t, None, None), t);
        assert_eq!(cut_lines(t, Some(2), None), b"1\n2\n");
        assert_eq!(cut_lines(t, Some(9), None), t);
        assert_eq!(cut_lines(t, Some(0), None), b"");
        assert_eq!(cut_lines(t, None, Some(2)), b"3\n4");
        assert_eq!(cut_lines(t, None, Some(9)), t);
        assert_eq!(cut_lines(t, None, Some(0)), b"");
        assert_eq!(cut_lines(b"1\n2\n3\n", None, Some(1)), b"3\n");
        assert_eq!(cut_lines(b"", Some(3), None), b"");
        // a file that is not there: exit 1; both cuts: exit 2
        assert_eq!(show_file(&ShowFile { file: "/nonexistent/util-verbs".into(), lines: None, tail: None }), 1);
        assert_eq!(show_file(&ShowFile { file: "/etc/hostname".into(), lines: Some(1), tail: Some(1) }), 2);
    }

    // tests: check text
    #[test]
    fn check_text_finds_counts_and_says_what_differed() {
        let t = "start\nrow;1\nrow;2\ndone rc=0\n";
        let re = |p: &str| regex::Regex::new(p).unwrap();
        assert_eq!(check_text_in("f", t, "row;", None, None).unwrap().line, "f: 2 line(s) containing `row;`");
        assert_eq!(check_text_in("f", t, "", Some(&re("rc=[0-9]+$")), Some(1)).unwrap().json["found"], 1);
        assert!(check_text_in("f", t, "row", Some(&re("2$")), Some(1)).is_ok(), "both must hold on one line");
        assert!(check_text_in("f", t, "error", None, Some(0)).is_ok(), "--count 0: no line has it");
        assert_eq!(check_text_in("f", t, "", None, Some(4)).unwrap().line, "f: 4 line(s), as expected");
        let e = check_text_in("f", t, "error", None, None).unwrap_err();
        assert_eq!((e.code, e.message.as_str()), (1, "f: expected a line containing `error`, found none (in 4 line(s))"));
        assert_eq!(e.json.unwrap()["ok"], false);
        let e = check_text_in("f", t, "row;", None, Some(3)).unwrap_err();
        assert_eq!(e.message, "f: expected 3 line(s) containing `row;`, found 2 (of 4 line(s))");
        let e = check_text_in("f", t, "", None, Some(5)).unwrap_err();
        assert_eq!(e.message, "f: expected 5 line(s), found 4");
        // the call: no check, a bad expression → 2; no file → 1
        let a = |contains: &str, matches: &str| CheckText { file: "/nonexistent/util-verbs".into(), contains: contains.into(), matches: matches.into(), count: None, output: Output::Text };
        assert_eq!(check_text(&a("", "")).unwrap_err().code, 2);
        assert_eq!(check_text(&a("", "(")).unwrap_err().code, 2);
        assert_eq!(check_text(&a("x", "")).unwrap_err().code, 1);
    }

    fn file_args(file: &Path) -> CheckFile {
        CheckFile { file: s(file), exists: None, bytes: None, min_bytes: None, file_mode: String::new(), same_as: String::new(), sha256: String::new(), output: Output::Text }
    }

    // tests: check file
    #[test]
    fn check_file_checks_presence_size_mode_content_and_digest() {
        let d = scratch("checkfile");
        let f = d.join("a.txt");
        std::fs::write(&f, "hello\n").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o640)).unwrap();
        let same = d.join("b.txt");
        std::fs::write(&same, "hello\n").unwrap();
        let other = d.join("c.txt");
        std::fs::write(&other, "hellO\n").unwrap();
        let longer = d.join("d.txt");
        std::fs::write(&longer, "hello\nmore\n").unwrap();
        let sum = "5891b5b522d5df086d0ff0b110fbd9d21bb4fc7163af34d08286a2e846f6be03";
        assert_eq!(sha256_hex(b"hello\n"), sum);

        let all = CheckFile { exists: Some(true), bytes: Some(6), min_bytes: Some(1), file_mode: "640".into(), same_as: s(&same), sha256: format!("sha256:{sum}"), ..file_args(&f) };
        let done = check_file(&all).unwrap();
        assert!(done.line.contains("is there") && done.line.contains("6 byte(s)") && done.line.contains("mode 0640") && done.line.contains("the same as"), "{}", done.line);
        assert_eq!(done.json["sha256"], sum);
        // a directory is there
        assert!(check_file(&CheckFile { exists: Some(true), ..file_args(&d) }).is_ok());
        // each difference, named
        let msg = |a: CheckFile| {
            let e = check_file(&a).unwrap_err();
            assert_eq!(e.code, 1, "{}", e.message);
            assert_eq!(e.json.as_ref().unwrap()["ok"], false);
            e.message
        };
        assert!(msg(CheckFile { bytes: Some(7), ..file_args(&f) }).ends_with("expected 7 byte(s), found 6"));
        assert!(msg(CheckFile { min_bytes: Some(7), ..file_args(&f) }).ends_with("expected at least 7 byte(s), found 6"));
        assert!(msg(CheckFile { file_mode: "0600".into(), ..file_args(&f) }).ends_with("expected mode 0600, found 0640"));
        assert!(msg(CheckFile { same_as: s(&other), ..file_args(&f) }).ends_with("the first difference is at byte 5"));
        assert!(msg(CheckFile { same_as: s(&longer), ..file_args(&f) }).contains("the same up to byte 6"));
        assert!(msg(CheckFile { sha256: "0".repeat(64), ..file_args(&f) }).contains(&format!("found {sum}")));
        assert!(msg(CheckFile { exists: Some(false), ..file_args(&f) }).ends_with("expected not to be there, but it is"));
        assert!(msg(CheckFile { exists: Some(true), ..file_args(&d.join("none")) }).ends_with("expected to be there, but it is not"));
        assert!(msg(CheckFile { bytes: Some(1), ..file_args(&d.join("none")) }).ends_with("expected to be there, but it is not"));
        // not there, as expected
        assert!(check_file(&CheckFile { exists: Some(false), ..file_args(&d.join("none")) }).is_ok());
        // the call: no check, a bad digest, --exists false with another check
        assert_eq!(check_file(&file_args(&f)).unwrap_err().code, 2);
        assert_eq!(check_file(&CheckFile { sha256: "abc".into(), ..file_args(&f) }).unwrap_err().code, 2);
        assert_eq!(check_file(&CheckFile { exists: Some(false), bytes: Some(1), ..file_args(&f) }).unwrap_err().code, 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A stand-in `aoex`: `aoex say <text> <code>` prints the text on
    /// stderr and ends with the code.
    fn stand_in(d: &Path) -> String {
        let src = d.join("aoex.src");
        std::fs::write(&src, "#!/bin/sh\necho \"out $1\"\necho \"$2\" >&2\nexit \"$3\"\n").unwrap();
        let bin = d.join("aoex");
        // (written by a child and renamed: never open for writing here — ETXTBSY)
        let st = std::process::Command::new("install").args(["-m", "755"]).arg(&src).arg(d.join("aoex.fresh")).status().unwrap();
        assert!(st.success());
        std::fs::rename(d.join("aoex.fresh"), &bin).unwrap();
        s(&bin)
    }

    fn command_args(exit: i32, contains: &str, line: &[&str]) -> CheckCommand {
        CheckCommand { exit, contains: contains.into(), output: Output::Text, command_line: String::new(), words: line.iter().map(|w| w.to_string()).collect() }
    }

    // tests: check command
    #[test]
    fn check_command_compares_the_exit_code_and_the_output_of_an_aoex_command() {
        let d = scratch("checkcommand");
        let aoex = stand_in(&d);
        let done = check_command(&command_args(3, "refused: no right", &["aoex", "say", "refused: no right", "3"]), &aoex).unwrap();
        assert_eq!(done.line, "`aoex say refused: no right 3`: exit 3, as expected, its output contains `refused: no right`");
        assert_eq!(done.json["exit"], 3);
        assert!(check_command(&command_args(0, "out say", &["aoex", "say", "", "0"]), &aoex).is_ok(), "stdout is read too");
        // another exit code: 1, and the message carries what it printed
        let e = check_command(&command_args(0, "", &["aoex", "say", "refused: no right", "3"]), &aoex).unwrap_err();
        assert_eq!(e.code, 1);
        assert!(e.message.contains("expected exit 0, found 3") && e.message.contains("refused: no right"), "{}", e.message);
        // the exit code as expected, the text missing
        let e = check_command(&command_args(3, "other", &["aoex", "say", "refused", "3"]), &aoex).unwrap_err();
        assert!(e.code == 1 && e.message.contains("does not contain `other`"), "{}", e.message);
        // --command-line: one value, quoted as a shell quotes it
        let one = CheckCommand { command_line: "aoex say 'refused: no right' 3".into(), ..command_args(3, "refused: no right", &[]) };
        assert_eq!(check_command(&one, &aoex).unwrap().json["command"][2], "refused: no right");
        let twice = CheckCommand { command_line: "aoex say x 0".into(), ..command_args(0, "", &["aoex", "say", "x", "0"]) };
        assert_eq!(check_command(&twice, &aoex).unwrap_err().code, 2);
        assert_eq!(check_command(&CheckCommand { command_line: "aoex say 'x".into(), ..command_args(0, "", &[]) }, &aoex).unwrap_err().code, 2);
        // no aoex command, no command: the call is wrong
        assert_eq!(check_command(&command_args(0, "", &["rm", "-rf", "x"]), &aoex).unwrap_err().code, 2);
        assert_eq!(check_command(&command_args(0, "", &[]), &aoex).unwrap_err().code, 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A one-request HTTP stand-in on a port of its own: answers every
    /// request with `answer`, `times` times.
    fn serve(answer: &'static str, times: usize) -> u16 {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for _ in 0..times {
                let Ok((mut c, _)) = l.accept() else { return };
                let mut buf = [0u8; 2048];
                let mut seen = Vec::new();
                while !seen.windows(4).any(|w| w == b"\r\n\r\n") {
                    match c.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => seen.extend_from_slice(&buf[..n]),
                    }
                }
                let _ = c.write_all(answer.as_bytes());
            }
        });
        port
    }

    fn wait_args() -> WaitArgs {
        WaitArgs { file: String::new(), port: None, host: "127.0.0.1".into(), url: String::new(), timeout: "5s".into(), output: Output::Text }
    }

    // tests: wait
    #[test]
    fn wait_ends_when_the_file_the_port_or_the_url_is_there_and_fails_at_the_timeout() {
        let d = scratch("wait");
        let f = d.join("ready");
        let f2 = f.clone();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            std::fs::write(&f2, "").unwrap();
        });
        let done = wait(&WaitArgs { file: s(&f), ..wait_args() }).unwrap();
        writer.join().unwrap();
        assert!(done.line.starts_with(&format!("file {}: there after ", f.display())), "{}", done.line);
        assert!(done.json["waited_seconds"].as_f64().unwrap() >= 0.25, "{}", done.json);
        // a port that listens, a URL that answers
        let port = serve("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok", 2);
        assert!(wait(&WaitArgs { port: Some(port), ..wait_args() }).is_ok());
        assert!(wait(&WaitArgs { url: format!("http://127.0.0.1:{port}/health"), ..wait_args() }).is_ok());
        // the timeout: exit 1, saying what is not there after how long
        let start = Instant::now();
        let e = wait(&WaitArgs { file: s(&d.join("never")), timeout: "0.3".into(), ..wait_args() }).unwrap_err();
        assert_eq!(e.code, 1);
        assert!(e.message.ends_with("not there after 0.3s"), "{}", e.message);
        assert!(start.elapsed() >= Duration::from_millis(300) && start.elapsed() < Duration::from_secs(3));
        // a closed port (bound, then let go)
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let e = wait(&WaitArgs { port: Some(closed), timeout: "300ms".into(), ..wait_args() }).unwrap_err();
        assert!(e.code == 1 && e.message.contains("takes no connection after 300ms"), "{}", e.message);
        // the call: none or two conditions, a bad timeout
        assert_eq!(wait(&wait_args()).unwrap_err().code, 2);
        assert_eq!(wait(&WaitArgs { file: "x".into(), port: Some(1), ..wait_args() }).unwrap_err().code, 2);
        assert_eq!(wait(&WaitArgs { file: "x".into(), timeout: "soon".into(), ..wait_args() }).unwrap_err().code, 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    // tests: fetch url
    #[test]
    fn fetch_url_reads_the_status_and_the_body_by_length_and_chunked() {
        let port = serve("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 5\r\n\r\nhello", 1);
        let a = get(&format!("http://127.0.0.1:{port}/x?y=1"), Duration::from_secs(5)).unwrap();
        assert_eq!((a.status, a.body.as_slice()), (200, &b"hello"[..]));
        let port = serve("HTTP/1.1 503 Service Unavailable\r\nTransfer-Encoding: chunked\r\n\r\n4\r\ndown\r\n3\r\n!!!\r\n0\r\n\r\n", 3);
        let a = get(&format!("http://127.0.0.1:{port}/"), Duration::from_secs(5)).unwrap();
        assert_eq!((a.status, a.body.as_slice()), (503, &b"down!!!"[..]));
        // the verb: 503 is a failure (1) unless it is the status expected (0)
        let d = scratch("fetch");
        let out = d.join("sub/body.txt");
        let args = |expect: Option<u16>| FetchUrl { url: format!("http://127.0.0.1:{port}/"), output_file: s(&out), expect_status: expect, timeout: "5s".into() };
        assert_eq!(fetch_url(&args(None)), 1);
        assert!(!out.exists(), "a failed fetch writes no file");
        assert_eq!(fetch_url(&args(Some(503))), 0);
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "down!!!");
        // no URL, a scheme it does not speak: the call is wrong; nothing listening: 1
        assert_eq!(fetch_url(&FetchUrl { url: "ftp://x/y".into(), output_file: String::new(), expect_status: None, timeout: "1s".into() }), 2);
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert_eq!(fetch_url(&FetchUrl { url: format!("http://127.0.0.1:{closed}/"), output_file: String::new(), expect_status: None, timeout: "1s".into() }), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_url_is_read_into_its_parts() {
        assert_eq!(parse_url("http://localhost:8080/a/b?c=d").unwrap(), (false, "localhost".into(), 8080, "/a/b?c=d".into()));
        assert_eq!(parse_url("http://example.net").unwrap(), (false, "example.net".into(), 80, "/".into()));
        assert_eq!(parse_url("https://example.net/x").unwrap(), (true, "example.net".into(), 443, "/x".into()));
        assert_eq!(parse_url("http://[::1]:9000/h").unwrap(), (false, "::1".into(), 9000, "/h".into()));
        assert_eq!(parse_url("http://h?x=1").unwrap(), (false, "h".into(), 80, "/?x=1".into()));
        assert!(parse_url("localhost:80").is_err() && parse_url("http://:80/").is_err() && parse_url("http://h:port/").is_err());
    }

    #[test]
    fn a_span_is_seconds_or_carries_its_unit() {
        assert_eq!(span("timeout", "90").unwrap(), Duration::from_secs(90));
        assert_eq!(span("timeout", "0.5").unwrap(), Duration::from_millis(500));
        assert_eq!(span("timeout", "250ms").unwrap(), Duration::from_millis(250));
        assert_eq!(span("timeout", "2m").unwrap(), Duration::from_secs(120));
        assert_eq!(span("timeout", "1h").unwrap(), Duration::from_secs(3600));
        assert!(span("timeout", "soon").is_err() && span("timeout", "5 parsecs").is_err() && span("timeout", "").is_err());
    }
}
