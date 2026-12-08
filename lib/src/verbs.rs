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
//! aoex util fetch url        --url U [--method M] [--header H…] [--header-file F…] [--data T | --data-file F | --form K=V…]
//!                            [--query K=V…] [--user U:P] [--tls-ca|--tls-cert|--tls-key F] [--http-version 1.1|2]
//!                            [--follow] [--headers-file F] [--print body|status|headers|none] [--output-file F] [--expect-status N]
//! aoex util check value      --value V (--eq X | --ne X | --gt N | --ge N | --lt N | --le N | --empty true|false)
//! aoex util copy directory   --source A --target B
//! aoex util remove directory --directory D [--dry-run]
//! aoex util create token     --bytes N [--format hex|base64|base64url] [--output-file F]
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

pub(crate) type Res = Result<Done, Fail>;

pub(crate) fn usage(message: impl Into<String>) -> Fail {
    Fail { code: 2, message: message.into(), json: None }
}

pub(crate) fn failed(message: impl Into<String>) -> Fail {
    Fail { code: 1, message: message.into(), json: None }
}

/// A check that does not hold: exit 1, the message, the JSON with `ok: false`.
pub(crate) fn differs(message: impl Into<String>, mut found: Value) -> Fail {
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
pub(crate) fn mode_bits(v: &str) -> Result<Option<u32>, Fail> {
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

pub(crate) fn set_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
}

pub(crate) fn make_parent(path: &Path) -> Result<(), Fail> {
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
    /// there is no error. With --temporary: the beginning of its name
    /// (empty: `ao-` in the system's temporary directory).
    #[arg(long, value_name = "DIRECTORY", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub directory: String,
    /// true = a new directory with a name of its own, beginning with
    /// --directory, mode 0700; its path is what is printed.
    #[arg(long, value_name = "TEMPORARY", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub temporary: bool,
    /// The directory's mode (750, 0700); empty = as the account's umask
    /// gives it, one that is there as it is.
    #[arg(long = "file-mode", value_name = "FILE_MODE", default_value = "")]
    pub file_mode: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

pub fn create_directory(a: &CreateDirectory) -> Res {
    let mode = mode_bits(&a.file_mode)?;
    if a.temporary {
        use std::os::unix::fs::DirBuilderExt;
        let path = crate::tools::temporary_name(&a.directory)?;
        let name = path.display().to_string();
        make_parent(&path)?;
        std::fs::DirBuilder::new().mode(mode.unwrap_or(0o700)).create(&path).map_err(|e| failed(format!("create {name}: {e}")))?;
        return Ok(Done { json: json!({"directory": name, "created": true}), line: name });
    }
    if a.directory.is_empty() {
        return Err(usage("--directory is needed: the directory to make"));
    }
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
    /// The file to print; `-` = what is piped in.
    #[arg(long, value_name = "FILE", value_hint = clap::ValueHint::AnyPath)]
    pub file: String,
    /// Only the first this many lines; empty = the whole file.
    #[arg(long, value_name = "LINES")]
    pub lines: Option<u64>,
    /// Only the last this many lines; empty = the whole file.
    #[arg(long, value_name = "TAIL_LINES")]
    pub tail: Option<u64>,
    /// Only the first this many bytes, as they are; empty = the whole
    /// file.
    #[arg(long, value_name = "BYTES")]
    pub bytes: Option<u64>,
    /// Only the lines that contain this text, as it is typed. Empty =
    /// every line.
    #[arg(long, value_name = "CONTAINS", default_value = "")]
    pub contains: String,
    /// Only the lines that match this regular expression. Empty = every
    /// line.
    #[arg(long, value_name = "MATCHES", default_value = "")]
    pub matches: String,
    /// Only the lines that are exactly this text. Empty = every line.
    #[arg(long, value_name = "EQUALS", default_value = "")]
    pub equals: String,
    /// true = the lines that do NOT contain, match or equal it.
    #[arg(long, value_name = "INVERT", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub invert: bool,
    /// The lines in order: true = by their text, numeric = by the number
    /// they begin with; empty, false = as they stand.
    #[arg(long, value_name = "SORT", default_value = "", num_args = 0..=1, default_missing_value = "true")]
    pub sort: String,
    /// true = a line that repeats the one before it is left out (with
    /// --sort: every line once).
    #[arg(long, value_name = "UNIQUE", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub unique: bool,
    /// true = print how many lines there are (after the filters), not the
    /// lines.
    #[arg(long, value_name = "COUNT", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub count: bool,
}

/// The lines `show file` prints of a text: filtered (--contains, --matches,
/// --equals, --invert), ordered (--sort, --unique), then cut (--lines,
/// --tail). Each line without its newline.
pub fn shaped_lines(a: &ShowFile, text: &str) -> Result<Vec<String>, Fail> {
    let re = if a.matches.is_empty() {
        None
    } else {
        Some(regex::Regex::new(&a.matches).map_err(|e| usage(format!("--matches {}: not a regular expression: {e}", a.matches)))?)
    };
    let filtered = !a.contains.is_empty() || re.is_some() || !a.equals.is_empty();
    if a.invert && !filtered {
        return Err(usage("--invert needs --contains, --matches or --equals: the lines to leave out"));
    }
    let hit = |l: &str| (a.contains.is_empty() || l.contains(a.contains.as_str())) && re.as_ref().is_none_or(|r| r.is_match(l)) && (a.equals.is_empty() || l == a.equals);
    let mut lines: Vec<&str> = text.lines().filter(|l| !filtered || hit(l) != a.invert).collect();
    match a.sort.trim() {
        "" | "false" => {}
        "true" => lines.sort(),
        "numeric" => {
            let key = |l: &str| -> f64 {
                let t = l.trim_start();
                let end = t.char_indices().find(|(i, c)| !(c.is_ascii_digit() || *c == '.' || (*i == 0 && *c == '-'))).map_or(t.len(), |(i, _)| i);
                t[..end].parse().unwrap_or(0.0)
            };
            lines.sort_by(|x, y| key(x).total_cmp(&key(y)).then_with(|| x.cmp(y)));
        }
        other => return Err(usage(format!("--sort {other}: true (by the text), numeric or false"))),
    }
    if a.unique {
        lines.dedup();
    }
    let n = lines.len();
    let lines = match (a.lines, a.tail) {
        (Some(k), _) => &lines[..n.min(k as usize)],
        (None, Some(k)) => &lines[n - n.min(k as usize)..],
        (None, None) => &lines[..],
    };
    Ok(lines.iter().map(|l| l.to_string()).collect())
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
        let content = if a.file == "-" {
            let mut b = Vec::new();
            std::io::stdin().read_to_end(&mut b).map_err(|e| failed(format!("read stdin: {e}")))?;
            b
        } else {
            std::fs::read(&a.file).map_err(|e| failed(format!("read {}: {e}", a.file)))?
        };
        let shaped = !a.contains.is_empty() || !a.matches.is_empty() || !a.equals.is_empty() || a.invert || !matches!(a.sort.trim(), "" | "false") || a.unique || a.count;
        if a.bytes.is_some() && (shaped || lines.is_some() || tail.is_some()) {
            return Err(usage("--bytes excludes every other choice: the first bytes as they are"));
        }
        let mut out = std::io::stdout().lock();
        if shaped {
            let kept = shaped_lines(a, &String::from_utf8_lossy(&content))?;
            let text = if a.count { format!("{}\n", kept.len()) } else { kept.iter().map(|l| format!("{l}\n")).collect() };
            let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
            return Ok(());
        }
        let part = match a.bytes {
            Some(n) => &content[..content.len().min(n as usize)],
            None => cut_lines(&content, lines, tail),
        };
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
    /// The text to check: a file, or `-` = what is piped in. Empty =
    /// --directory is named.
    #[arg(long, value_name = "FILE", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub file: String,
    /// Instead of --file: every regular file below this directory — a
    /// line of ANY of them (`--count 0`: of none). Empty = --file is
    /// named.
    #[arg(long, value_name = "DIRECTORY", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub directory: String,
    /// A line must contain this text, as it is typed (no pattern). Empty
    /// = not checked.
    #[arg(long, value_name = "CONTAINS", default_value = "")]
    pub contains: String,
    /// A line must BE this text, the whole line as it is typed. Empty =
    /// not checked.
    #[arg(long, value_name = "EQUALS", default_value = "")]
    pub equals: String,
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
    if a.file.is_empty() == a.directory.is_empty() {
        return Err(usage("name exactly one: --file (the text to check; `-` = what is piped in) or --directory (every file below it)"));
    }
    let count = a.count;
    if a.contains.is_empty() && a.matches.is_empty() && a.equals.is_empty() && count.is_none() {
        return Err(usage("no check given — name --contains, --matches, --equals or --count, or the check would pass without checking anything"));
    }
    let re = if a.matches.is_empty() {
        None
    } else {
        Some(regex::Regex::new(&a.matches).map_err(|e| usage(format!("--matches {}: not a regular expression: {e}", a.matches)))?)
    };
    if !a.directory.is_empty() {
        // every regular file below it, as one text: a line of any of them
        let dir = Path::new(&a.directory);
        if !dir.is_dir() {
            return Err(failed(format!("{}: no such directory", a.directory)));
        }
        if a.contains.is_empty() && a.matches.is_empty() && a.equals.is_empty() {
            return Err(usage("--directory needs --contains, --matches or --equals: what a line of its files must have"));
        }
        let mut text = String::new();
        let mut files = 0;
        for (rel, md) in crate::tools::entries(dir, true).map_err(|e| failed(format!("read {}: {e}", a.directory)))? {
            if md.is_file() {
                let raw = std::fs::read(dir.join(&rel)).map_err(|e| failed(format!("read {}/{rel}: {e}", a.directory)))?;
                text.push_str(&String::from_utf8_lossy(&raw));
                if !text.ends_with('\n') {
                    text.push('\n');
                }
                files += 1;
            }
        }
        let name = format!("{} ({files} file(s))", a.directory);
        return check_text_in(&name, &text, &a.contains, &a.equals, re.as_ref(), count);
    }
    let raw = if a.file == "-" {
        let mut b = Vec::new();
        std::io::stdin().read_to_end(&mut b).map_err(|e| failed(format!("read stdin: {e}")))?;
        b
    } else {
        std::fs::read(&a.file).map_err(|e| failed(format!("read {}: {e}", a.file)))?
    };
    let text = String::from_utf8_lossy(&raw);
    let name = if a.file == "-" { "<stdin>" } else { a.file.as_str() };
    check_text_in(name, &text, &a.contains, &a.equals, re.as_ref(), count)
}

/// The check itself, on the text read.
pub fn check_text_in(name: &str, text: &str, contains: &str, equals: &str, re: Option<&regex::Regex>, count: Option<u64>) -> Res {
    let total = text.lines().count() as u64;
    let hit = |l: &str| (contains.is_empty() || l.contains(contains)) && (equals.is_empty() || l == equals) && re.is_none_or(|r| r.is_match(l));
    let found = text.lines().filter(|l| hit(l)).count() as u64;
    let mut what = Vec::new();
    if !contains.is_empty() {
        what.push(format!("containing `{contains}`"));
    }
    if !equals.is_empty() {
        what.push(format!("that is `{equals}`"));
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
    /// What it must be: file (a regular file), directory, link (a
    /// symbolic link, wherever it points), mount (a directory a file
    /// system is mounted on). Empty = not checked.
    #[arg(long, value_enum, value_name = "FILE_KIND")]
    pub kind: Option<FileKind>,
    /// `true` = the account may execute it (a directory: enter it),
    /// `false` = it may not. Empty = not checked.
    #[arg(long, value_name = "EXECUTABLE", num_args = 0..=1, default_missing_value = "true", action = clap::ArgAction::Set)]
    pub executable: Option<bool>,
    /// It must be a symbolic link that points to exactly this, as the
    /// link holds it. Empty = not checked.
    #[arg(long = "link-target", value_name = "LINK_TARGET", default_value = "")]
    pub link_target: String,
    /// It must have been changed later than this file. Empty = not
    /// checked.
    #[arg(long = "newer-than", value_name = "NEWER_THAN", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub newer_than: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

/// What `check file --kind` asks for.
#[derive(clap::ValueEnum, Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileKind {
    /// a regular file (a link to one too)
    File,
    /// a directory (a link to one too)
    Directory,
    /// a symbolic link, wherever it points
    Link,
    /// a directory a file system is mounted on
    Mount,
}

/// Is a file system mounted ON this directory? The kernel's mount table
/// names it; without the table: its device is another than its parent's.
pub fn is_mount(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(real) = std::fs::canonicalize(path) else {
        return false;
    };
    if !real.is_dir() {
        return false;
    }
    if let Ok(table) = std::fs::read_to_string("/proc/self/mountinfo") {
        // 36 35 98:0 /root /mount/point opts … (a blank in a path is \040)
        let unescaped = |p: &str| p.replace("\\040", " ").replace("\\011", "\t").replace("\\012", "\n").replace("\\134", "\\");
        return table.lines().filter_map(|l| l.split(' ').nth(4)).any(|p| Path::new(&unescaped(p)) == real);
    }
    match (std::fs::metadata(&real), real.parent().map(std::fs::metadata)) {
        (Ok(me), Some(Ok(up))) => me.dev() != up.dev() || me.ino() == up.ino(),
        (Ok(_), None) => true,
        _ => false,
    }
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
    let of_the_link = a.kind == Some(FileKind::Link) || !a.link_target.is_empty();
    let of_the_file = bytes.is_some()
        || min_bytes.is_some()
        || mode.is_some()
        || !a.same_as.is_empty()
        || !sha.is_empty()
        || a.kind.is_some_and(|k| k != FileKind::Link)
        || a.executable.is_some()
        || !a.newer_than.is_empty();
    let others = of_the_link || of_the_file;
    if exists.is_none() && !others {
        return Err(usage("no check given — name --exists, --kind, --bytes, --min-bytes, --file-mode, --executable, --same-as, --sha256, --link-target or --newer-than, or the check would pass without checking anything"));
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
    let mut held = vec!["is there".to_string()];
    if of_the_link {
        // the link itself, wherever it points (a dangling one too)
        let target = std::fs::read_link(path).ok().map(|t| t.to_string_lossy().into_owned());
        j["link_target"] = json!(target);
        let Some(target) = target else {
            let found = if is { "it is none" } else { "nothing is there" };
            return Err(differs(format!("{f}: expected a symbolic link, but {found}"), j));
        };
        if !a.link_target.is_empty() && target != a.link_target {
            return Err(differs(format!("{f}: expected a link to {}, found a link to {target}", a.link_target), j));
        }
        held.push(format!("a link to {target}"));
        if md.is_none() && !of_the_file {
            return Ok(Done { line: format!("{f}: {}", held.join(", ")), json: j });
        }
    }
    let Some(md) = md else {
        return Err(differs(format!("{f}: expected to be there, but it is not"), j));
    };
    let is_kind = if md.is_dir() { "directory" } else if md.is_file() { "file" } else { "other" };
    j["kind"] = json!(is_kind);
    match a.kind {
        Some(FileKind::File) if !md.is_file() => return Err(differs(format!("{f}: expected a regular file, found a {is_kind}"), j)),
        Some(FileKind::Directory) if !md.is_dir() => return Err(differs(format!("{f}: expected a directory, found a {is_kind}"), j)),
        Some(FileKind::Mount) if !is_mount(path) => return Err(differs(format!("{f}: expected a mount point, but no file system is mounted on it"), j)),
        Some(FileKind::File) => held.push("a regular file".into()),
        Some(FileKind::Directory) => held.push("a directory".into()),
        Some(FileKind::Mount) => held.push("a mount point".into()),
        Some(FileKind::Link) | None => {}
    }
    if let Some(want) = a.executable {
        // (as the account may: the bits of its owner, its group or the others)
        let can = {
            use std::os::unix::fs::MetadataExt;
            let bits = md.permissions().mode();
            let (uid, gid) = std::fs::metadata("/proc/self").map(|m| (m.uid(), m.gid())).unwrap_or((u32::MAX, u32::MAX));
            if uid == 0 {
                bits & 0o111 != 0
            } else if md.uid() == uid {
                bits & 0o100 != 0
            } else if md.gid() == gid {
                bits & 0o010 != 0
            } else {
                bits & 0o001 != 0
            }
        };
        if can != want {
            let (e, g) = if want { ("executable", "it is not") } else { ("not executable", "it is") };
            return Err(differs(format!("{f}: expected {e}, but {g}"), j));
        }
        held.push(if want { "executable".into() } else { "not executable".into() });
    }
    if !a.newer_than.is_empty() {
        let other = std::fs::metadata(&a.newer_than).and_then(|m| m.modified()).map_err(|e| failed(format!("{}: {e}", a.newer_than)))?;
        let mine = md.modified().map_err(|e| failed(format!("{f}: {e}")))?;
        if mine <= other {
            return Err(differs(format!("{f}: expected changed later than {}, but it is not", a.newer_than), j));
        }
        held.push(format!("newer than {}", a.newer_than));
    }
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
    /// With --file: it must also be at least this many bytes long (1 =
    /// not empty — a server that wrote its address). Empty = being there
    /// is enough.
    #[arg(long = "min-bytes", value_name = "MIN_BYTES")]
    pub min_bytes: Option<u64>,
    /// With --file: a line of it must also contain this text (a log that
    /// says `listening on`). Empty = not looked for.
    #[arg(long, value_name = "CONTAINS", default_value = "")]
    pub contains: String,
    /// With --file: a line of it must also match this regular expression.
    /// Empty = not looked for.
    #[arg(long, value_name = "MATCHES", default_value = "")]
    pub matches: String,
    /// Wait until the clock shows the next second (at most one second):
    /// what is written after it has a later time, in whole seconds, than
    /// what was written before — the pause between a run and the change
    /// its next run must find.
    #[arg(long = "next-second", value_name = "NEXT_SECOND", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub next_second: bool,
    /// A fixed pause — 2, 0.5, 500ms, 1m — where there is nothing to
    /// look at. A condition (--file, --port, --url) is the better wait:
    /// it ends as soon as it holds, and fails when it never does.
    #[arg(long, value_name = "SECONDS", default_value = "")]
    pub seconds: String,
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
    let given = [!a.file.is_empty(), a.port.is_some(), !a.url.is_empty(), a.next_second, !a.seconds.trim().is_empty()].iter().filter(|x| **x).count();
    if given != 1 {
        return Err(usage("name exactly one condition: --file, --port, --url, --next-second or --seconds"));
    }
    let of_the_file = a.min_bytes.is_some() || !a.contains.is_empty() || !a.matches.is_empty();
    if of_the_file && a.file.is_empty() {
        return Err(usage("--min-bytes, --contains and --matches say more about --file: name the file"));
    }
    let re = if a.matches.is_empty() {
        None
    } else {
        Some(regex::Regex::new(&a.matches).map_err(|e| usage(format!("--matches {}: not a regular expression: {e}", a.matches)))?)
    };
    if !a.seconds.trim().is_empty() {
        let pause = span("seconds", a.seconds.trim())?;
        std::thread::sleep(pause);
        let s = pause.as_secs_f64();
        return Ok(Done { line: format!("paused {s}s"), json: json!({"ok": true, "kind": "seconds", "waited_seconds": s}) });
    }
    if a.next_second {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        // (a few milliseconds past the tick: a file system's clock may lag the system's)
        let pause = Duration::from_nanos(1_000_000_000 - u64::from(now.subsec_nanos())) + Duration::from_millis(10);
        std::thread::sleep(pause);
        let s = pause.as_secs_f64();
        return Ok(Done { line: format!("the next second began after {s:.2}s"), json: json!({"ok": true, "kind": "next-second", "waited_seconds": s}) });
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
            "file" if of_the_file => {
                std::fs::metadata(&a.file).is_ok_and(|m| a.min_bytes.is_none_or(|n| m.len() >= n))
                    && ((a.contains.is_empty() && re.is_none())
                        || std::fs::read(&a.file).is_ok_and(|raw| {
                            String::from_utf8_lossy(&raw).lines().any(|l| (a.contains.is_empty() || l.contains(a.contains.as_str())) && re.as_ref().is_none_or(|r| r.is_match(l)))
                        }))
            }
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
                "file" if of_the_file && std::fs::symlink_metadata(&a.file).is_ok() => "there, but not with what was waited for (its size, its line)",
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

/// What `fetch url` prints on stdout.
#[derive(clap::ValueEnum, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Print {
    /// the answer's body (with --output-file: one line saying where it went)
    Body,
    /// the status code alone (200, 404) — what `curl -s -o /dev/null -w '%{http_code}'` printed
    Status,
    /// the status line and the headers
    Headers,
    /// nothing
    None,
}

#[derive(clap::Args)]
pub struct FetchUrl {
    /// The URL: http://HOST[:PORT]/PATH (https:// through curl, where it
    /// is installed).
    #[arg(long, value_name = "URL")]
    pub url: String,
    /// The request's method: GET, POST, PUT, DELETE, HEAD or PATCH; empty
    /// = GET, or POST where --data or --data-file is given (as `curl -d`).
    #[arg(long, value_name = "HTTP_METHOD", default_value = "")]
    pub method: String,
    /// A request header, `Name: value`; the flag again for another.
    #[arg(long, value_name = "HTTP_HEADER")]
    pub header: Vec<String>,
    /// A file of request headers, one `Name: value` a line (`curl -H
    /// @F`): a secret header (a token) stays off the command line and is
    /// never printed; the flag again for another file.
    #[arg(long = "header-file", value_name = "HEADER_FILE", value_hint = clap::ValueHint::AnyPath)]
    pub header_file: Vec<String>,
    /// The HTTP version: 1.1 or 2 (`curl --http2`: over https:// it is
    /// negotiated by ALPN; http:// speaks 1.1 only, 2 is refused); empty =
    /// as the client chooses.
    #[arg(long = "http-version", value_name = "HTTP_VERSION", default_value = "")]
    pub http_version: String,
    /// A form field `NAME=VALUE`, or `NAME@FILE` (the value read from the
    /// file): the body becomes `application/x-www-form-urlencoded`, every
    /// value URL-encoded (`curl --data-urlencode`); the flag again for
    /// another field.
    #[arg(long, value_name = "HTTP_FORM")]
    pub form: Vec<String>,
    /// true = follow a redirect (301, 302, 303, 307, 308) to where its
    /// Location points, at most 10 (`curl -L`); false = the answer is the
    /// redirect itself.
    #[arg(long, value_name = "FOLLOW", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub follow: bool,
    /// The request's body, as it is typed (no `@file`: --data-file).
    #[arg(long, value_name = "HTTP_DATA", default_value = "")]
    pub data: String,
    /// The request's body from this file, byte for byte; `-` = what is
    /// piped in.
    #[arg(long = "data-file", value_name = "DATA_FILE", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub data_file: String,
    /// A query parameter `NAME=VALUE`, its value URL-encoded and added to
    /// the URL (`curl -G --data-urlencode`); the flag again for another.
    #[arg(long, value_name = "HTTP_QUERY")]
    pub query: Vec<String>,
    /// Basic authentication, `USER:PASSWORD`; empty = none.
    #[arg(long, value_name = "HTTP_USER", default_value = "")]
    pub user: String,
    /// The CA certificate (PEM) an https:// server is checked against;
    /// empty = the system's.
    #[arg(long = "tls-ca", value_name = "TLS_CA", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub tls_ca: String,
    /// The client certificate (PEM) shown to an https:// server; empty =
    /// none.
    #[arg(long = "tls-cert", value_name = "TLS_CERT", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub tls_cert: String,
    /// The client certificate's key (PEM); empty = none (or in --tls-cert).
    #[arg(long = "tls-key", value_name = "TLS_KEY", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub tls_key: String,
    /// Write the answer's status line and headers into this file (`curl
    /// -D`), whatever the status; empty = not written.
    #[arg(long = "headers-file", value_name = "HEADERS_FILE", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub headers_file: String,
    /// What is printed: body (the default), status (the code alone),
    /// headers, none.
    #[arg(long, value_enum, value_name = "HTTP_PRINT", default_value = "body")]
    pub print: Print,
    /// Write the answer's body into this file; empty = as --print says.
    #[arg(long = "output-file", value_name = "OUTPUT_FILE", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub output_file: String,
    /// The status the answer must have (200, 404, 503); empty = any
    /// status from 200 to 299 — with `--print status`, any status.
    #[arg(long = "expect-status", value_name = "EXPECT_STATUS")]
    pub expect_status: Option<u16>,
    /// The longest the request may take — 30s, 2m; a bare number =
    /// seconds.
    #[arg(long, value_name = "TIMEOUT", default_value = "30s")]
    pub timeout: String,
}

/// An HTTP answer: its status, its head (the status line and the headers,
/// CRLF between them) and its body.
#[derive(Debug)]
pub struct Answer {
    pub status: u16,
    pub head: String,
    pub body: Vec<u8>,
}

/// One HTTP request.
#[derive(Debug, Default)]
pub struct Request {
    pub method: String,
    /// the URL with its query
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    /// `USER:PASSWORD`, sent as basic authentication
    pub user: String,
    pub tls_ca: String,
    pub tls_cert: String,
    pub tls_key: String,
    /// "" (the client's choice), "1.1" or "2"
    pub http_version: String,
    pub timeout: Duration,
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

/// Percent-encoding of a query value: every byte but the unreserved ones
/// (RFC 3986 §2.3), as `curl --data-urlencode` does.
pub fn url_encode(v: &str) -> String {
    v.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// The URL with the query parameters added: `NAME=VALUE` (the value
/// encoded), `=VALUE` and `VALUE` (encoded, no name) — curl's forms.
pub fn with_query(url: &str, query: &[String]) -> String {
    if query.is_empty() {
        return url.to_string();
    }
    let (base, frag) = match url.find('#') {
        Some(i) => (&url[..i], &url[i..]),
        None => (url, ""),
    };
    let parts: Vec<String> = query
        .iter()
        .map(|q| match q.split_once('=') {
            Some(("", v)) => url_encode(v),
            Some((k, v)) => format!("{k}={}", url_encode(v)),
            None => url_encode(q),
        })
        .collect();
    let sep = if !base.contains('?') {
        "?"
    } else if base.ends_with('?') || base.ends_with('&') {
        ""
    } else {
        "&"
    };
    format!("{base}{sep}{}{frag}", parts.join("&"))
}

/// GET `url` (`wait --url`).
pub fn get(url: &str, timeout: Duration) -> Result<Answer, Fail> {
    request(&Request { method: "GET".into(), url: url.into(), timeout, ..Request::default() })
}

/// One request: http:// with this process's own client (HTTP/1.1, the
/// connection closed after it), https:// through `curl`. No redirect is
/// followed: the answer is what the URL itself gives.
pub fn request(r: &Request) -> Result<Answer, Fail> {
    let url = r.url.as_str();
    let (tls, host, port, path) = parse_url(url)?;
    if tls {
        return request_curl(r);
    }
    if r.http_version == "2" {
        return Err(usage(format!("--http-version 2: {url} is http://, spoken as HTTP/1.1 only (HTTP/2 over https://)")));
    }
    let timeout = r.timeout;
    let io = |what: &str, e: std::io::Error| failed(format!("{url}: {what}: {e}"));
    let addr = if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") };
    let mut s = connect(&addr, timeout).map_err(|e| io("connect", e))?;
    s.set_read_timeout(Some(timeout)).and_then(|()| s.set_write_timeout(Some(timeout))).map_err(|e| io("connect", e))?;
    let host_header = if port == 80 { host.clone() } else { addr.clone() };
    let named = |n: &str| r.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case(n));
    let mut req = format!("{} {path} HTTP/1.1\r\n", r.method);
    for (k, v) in [("Host", host_header.as_str()), ("User-Agent", "aoex-util"), ("Accept", "*/*")] {
        if !named(k) {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
    }
    if !r.user.is_empty() && !named("Authorization") {
        req.push_str(&format!("Authorization: Basic {}\r\n", base64(r.user.as_bytes())));
    }
    for (k, v) in &r.headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    if let Some(b) = &r.body {
        if !named("Content-Type") {
            // what curl -d sends
            req.push_str("Content-Type: application/x-www-form-urlencoded\r\n");
        }
        req.push_str(&format!("Content-Length: {}\r\n", b.len()));
    }
    req.push_str("Connection: close\r\n\r\n");
    let mut wire = req.into_bytes();
    if let Some(b) = &r.body {
        wire.extend_from_slice(b);
    }
    s.write_all(&wire).map_err(|e| io("send", e))?;
    let mut raw = Vec::new();
    // (a server that resets after its answer has still answered)
    if let Err(e) = s.read_to_end(&mut raw) {
        if raw.is_empty() {
            return Err(io("read", e));
        }
    }
    let mut a = parse_answer(&raw).ok_or_else(|| failed(format!("{url}: the answer is no HTTP ({} byte(s))", raw.len())))?;
    if r.method == "HEAD" {
        a.body.clear();
    }
    Ok(a)
}

/// An HTTP/1.x answer read to its end: the status, the head and the body
/// (chunked or by its length). A `100 Continue` before it is skipped.
pub fn parse_answer(raw: &[u8]) -> Option<Answer> {
    let mut raw = raw;
    loop {
        let head_end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
        let head = String::from_utf8_lossy(&raw[..head_end]).into_owned();
        let status: u16 = head.split("\r\n").next()?.strip_prefix("HTTP/")?.split_whitespace().nth(1)?.parse().ok()?;
        if (100..200).contains(&status) && status != 101 {
            raw = &raw[head_end + 4..];
            continue;
        }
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
        return Some(Answer { status, head, body });
    }
}

/// A scratch file of this process, mode 0600, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(what: &str, content: &[u8]) -> std::io::Result<Scratch> {
        use std::os::unix::fs::OpenOptionsExt;
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!("aoex-util-{what}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&p)?;
        f.write_all(content)?;
        Ok(Scratch(p))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A value in a curl config file: quoted, `\` and `"` escaped.
fn curl_quoted(v: &str) -> String {
    format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r"))
}

/// The curl arguments of a request (https://). The headers and the user
/// go through a config file of mode 0600 (`-K`), never the command line
/// another account can read in the process list.
fn curl_args(r: &Request, config: &Path, head: &Path, body: Option<&Path>) -> Vec<String> {
    let secs = format!("{:.3}", r.timeout.as_secs_f64().max(0.001));
    let mut a: Vec<String> = ["--silent", "--show-error", "--max-time", &secs, "--write-out", "\n%{http_code}", "--dump-header"].iter().map(|s| s.to_string()).collect();
    a.push(head.display().to_string());
    a.extend(["--config".to_string(), config.display().to_string()]);
    if r.method == "HEAD" {
        a.push("--head".into());
    } else if r.method != "GET" || r.body.is_some() {
        a.extend(["--request".to_string(), r.method.clone()]);
    }
    match r.http_version.as_str() {
        "1.1" => a.push("--http1.1".into()),
        "2" => a.push("--http2".into()),
        _ => {}
    }
    if let Some(b) = body {
        a.extend(["--data-binary".to_string(), format!("@{}", b.display())]);
    }
    for (flag, v) in [("--cacert", &r.tls_ca), ("--cert", &r.tls_cert), ("--key", &r.tls_key)] {
        if !v.is_empty() {
            a.extend([flag.to_string(), v.clone()]);
        }
    }
    a.extend(["--".to_string(), r.url.clone()]);
    a
}

fn request_curl(r: &Request) -> Result<Answer, Fail> {
    let url = r.url.as_str();
    let scratch = |what: &str, c: &[u8]| Scratch::new(what, c).map_err(|e| failed(format!("{url}: a scratch file: {e}")));
    let mut cfg = String::new();
    for (k, v) in &r.headers {
        cfg.push_str(&format!("header = {}\n", curl_quoted(&format!("{k}: {v}"))));
    }
    if !r.user.is_empty() {
        cfg.push_str(&format!("user = {}\n", curl_quoted(&r.user)));
    }
    let config = scratch("curlrc", cfg.as_bytes())?;
    let head = scratch("head", b"")?;
    let body = match &r.body {
        Some(b) => Some(scratch("body", b)?),
        None => None,
    };
    let out = std::process::Command::new("curl")
        .args(curl_args(r, &config.0, &head.0, body.as_ref().map(|b| b.0.as_path())))
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| Fail { code: 2, message: format!("{url}: an https:// URL is fetched through curl: {e}"), json: None })?;
    if !out.status.success() {
        return Err(failed(format!("{url}: {}", String::from_utf8_lossy(&out.stderr).trim())));
    }
    let cut = out.stdout.iter().rposition(|b| *b == b'\n').ok_or_else(|| failed(format!("{url}: no answer")))?;
    let status = String::from_utf8_lossy(&out.stdout[cut + 1..]).trim().parse::<u16>().map_err(|_| failed(format!("{url}: no status")))?;
    // the last head curl wrote (a 100 Continue before it is skipped)
    let heads = std::fs::read(&head.0).unwrap_or_default();
    let heads = String::from_utf8_lossy(&heads);
    let last = heads.split("\r\n\r\n").map(str::trim).filter(|h| h.starts_with("HTTP/")).last().unwrap_or("").to_string();
    let body = if r.method == "HEAD" { Vec::new() } else { out.stdout[..cut].to_vec() };
    Ok(Answer { status, head: last, body })
}

/// Where a redirect's Location points, read against the URL it answered.
pub fn resolve(base: &str, location: &str) -> String {
    if location.starts_with("http://") || location.starts_with("https://") {
        return location.to_string();
    }
    let scheme_end = base.find("://").map_or(0, |i| i + 3);
    if let Some(rest) = location.strip_prefix("//") {
        return format!("{}{rest}", &base[..scheme_end]);
    }
    let path_start = base[scheme_end..].find(['/', '?', '#']).map_or(base.len(), |i| i + scheme_end);
    let origin = &base[..path_start];
    if location.starts_with('/') {
        return format!("{origin}{location}");
    }
    let path = base[path_start..].split(['?', '#']).next().unwrap_or("");
    let dir = path.rfind('/').map_or("/", |i| &path[..=i]);
    format!("{origin}{dir}{location}")
}

/// The longest chain of redirects followed (`curl -L`'s own cap is 50).
const REDIRECTS_MAX: usize = 10;

/// The request, its redirects followed: 303 (and 301 / 302 of a POST) go
/// on as GET without the body, 307 / 308 as they were; the user is not
/// sent to another host. `r` ends as the last request made.
pub fn follow(r: &mut Request) -> Result<Answer, Fail> {
    for _ in 0..=REDIRECTS_MAX {
        let ans = request(r)?;
        if ![301, 302, 303, 307, 308].contains(&ans.status) {
            return Ok(ans);
        }
        let Some(loc) = ans.head.split("\r\n").skip(1).find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("location")).map(|(_, v)| v.trim().to_string())) else {
            return Ok(ans);
        };
        let next = resolve(&r.url, &loc);
        let host = |u: &str| parse_url(u).map(|(t, h, p, _)| (t, h, p)).ok();
        if host(&next) != host(&r.url) {
            r.user.clear();
        }
        if ans.status == 303 || (matches!(ans.status, 301 | 302) && r.method == "POST") {
            if r.method != "HEAD" {
                r.method = "GET".into();
            }
            r.body = None;
        }
        r.url = next;
    }
    Err(failed(format!("{}: more than {REDIRECTS_MAX} redirects", r.url)))
}

/// The METHOD a call names (its default: GET, POST with a body).
fn method_of(a: &FetchUrl, has_body: bool) -> Result<String, Fail> {
    let m = a.method.trim().to_ascii_uppercase();
    match m.as_str() {
        "" if has_body => Ok("POST".into()),
        "" => Ok("GET".into()),
        "GET" | "POST" | "PUT" | "DELETE" | "HEAD" | "PATCH" => Ok(m),
        _ => Err(usage(format!("--method {}: GET, POST, PUT, DELETE, HEAD or PATCH", a.method))),
    }
}

/// The request a `fetch url` call makes.
pub fn fetch_request(a: &FetchUrl) -> Result<Request, Fail> {
    if a.url.is_empty() {
        return Err(usage("--url is needed: the URL to fetch"));
    }
    let form: Vec<&String> = a.form.iter().filter(|f| !f.is_empty()).collect();
    if [!a.data.is_empty(), !a.data_file.is_empty(), !form.is_empty()].iter().filter(|x| **x).count() > 1 {
        return Err(usage("--data, --data-file and --form exclude each other: the body is typed, taken from a file or made of form fields"));
    }
    let body = if a.data_file == "-" {
        let mut b = Vec::new();
        std::io::stdin().read_to_end(&mut b).map_err(|e| failed(format!("read stdin: {e}")))?;
        Some(b)
    } else if !a.data_file.is_empty() {
        Some(std::fs::read(&a.data_file).map_err(|e| failed(format!("read {}: {e}", a.data_file)))?)
    } else if !form.is_empty() {
        let mut fields = Vec::new();
        for f in form {
            let at = f.find('@');
            let eq = f.find('=');
            let field = match (eq, at) {
                (Some(e), a) if a.is_none_or(|a| e < a) => format!("{}={}", &f[..e], url_encode(&f[e + 1..])),
                (_, Some(a)) => {
                    let v = std::fs::read(&f[a + 1..]).map_err(|e| failed(format!("--form {}: read {}: {e}", &f[..a], &f[a + 1..])))?;
                    format!("{}={}", &f[..a], url_encode(&String::from_utf8_lossy(&v)))
                }
                _ => return Err(usage(format!("--form {f}: NAME=VALUE or NAME@FILE"))),
            };
            if field.starts_with('=') {
                return Err(usage(format!("--form {f}: a field has a name")));
            }
            fields.push(field);
        }
        Some(fields.join("&").into_bytes())
    } else if !a.data.is_empty() {
        Some(a.data.clone().into_bytes())
    } else {
        None
    };
    let method = method_of(a, body.is_some())?;
    let mut headers = Vec::new();
    let mut lines: Vec<String> = a.header.clone();
    for f in a.header_file.iter().filter(|f| !f.is_empty()) {
        let text = std::fs::read_to_string(f).map_err(|e| failed(format!("read {f}: {e}")))?;
        // (the file's lines are never shown: a refused one is named by its number)
        for (i, l) in text.lines().enumerate() {
            let l = l.trim_end_matches('\r');
            if l.trim().is_empty() {
                continue;
            }
            if !l.split_once(':').is_some_and(|(k, _)| !k.trim().is_empty() && !k.contains(char::is_whitespace)) {
                return Err(usage(format!("--header-file {f}: line {} is no header (Name: value)", i + 1)));
            }
            lines.push(l.to_string());
        }
    }
    let http_version = match a.http_version.trim() {
        v @ ("" | "1.1" | "2") => v.to_string(),
        "2.0" => "2".to_string(),
        "1" | "1.1.0" => "1.1".to_string(),
        v => return Err(usage(format!("--http-version {v}: 1.1 or 2"))),
    };
    for h in lines.iter().filter(|h| !h.is_empty()) {
        match h.split_once(':') {
            Some((k, v)) if !k.trim().is_empty() && !k.contains(char::is_whitespace) => headers.push((k.trim().to_string(), v.trim().to_string())),
            _ => return Err(usage(format!("--header {h}: not a header (Name: value)"))),
        }
    }
    if !a.user.is_empty() && !a.user.contains(':') {
        return Err(usage("--user: USER:PASSWORD (nothing asks for a password)"));
    }
    let url = with_query(&a.url, &a.query.iter().filter(|q| !q.is_empty()).cloned().collect::<Vec<_>>());
    parse_url(&url)?;
    let timeout = span("timeout", if a.timeout.trim().is_empty() { "30s" } else { &a.timeout })?;
    Ok(Request { method, url, headers, body, user: a.user.clone(), tls_ca: a.tls_ca.clone(), tls_cert: a.tls_cert.clone(), tls_key: a.tls_key.clone(), http_version, timeout })
}

/// `fetch url`: what --print names on stdout (the body unless named; with
/// --output-file the body goes there) — its exit code.
pub fn fetch_url(a: &FetchUrl) -> i32 {
    let run = || -> Result<(), Fail> {
        let mut r = fetch_request(a)?;
        let ans = if a.follow { follow(&mut r)? } else { request(&r)? };
        if !a.headers_file.is_empty() {
            let path = Path::new(&a.headers_file);
            make_parent(path)?;
            std::fs::write(path, format!("{}\r\n\r\n", ans.head)).map_err(|e| failed(format!("write {}: {e}", a.headers_file)))?;
        }
        let mut out = std::io::stdout().lock();
        let mut say = |b: &[u8]| {
            let _ = out.write_all(b).and_then(|()| out.flush());
        };
        // the code alone is a probe's answer, printed whatever it is
        if a.print == Print::Status {
            say(format!("{}\n", ans.status).as_bytes());
        }
        let ok = match a.expect_status {
            Some(w) => ans.status == w,
            None => a.print == Print::Status || (200..300).contains(&ans.status),
        };
        if !ok {
            let expected = a.expect_status.map_or_else(|| "a status from 200 to 299".to_string(), |w| format!("status {w}"));
            let body = String::from_utf8_lossy(&ans.body);
            let body = body.trim();
            let shown = if body.is_empty() { String::new() } else { format!(" — {}", body.chars().take(300).collect::<String>()) };
            return Err(failed(format!("{}: expected {expected}, found status {}{shown}", r.url, ans.status)));
        }
        if a.print == Print::Headers {
            say(format!("{}\n", ans.head.replace("\r\n", "\n")).as_bytes());
        }
        if a.output_file.is_empty() {
            if a.print == Print::Body {
                say(&ans.body);
            }
            return Ok(());
        }
        let path = Path::new(&a.output_file);
        make_parent(path)?;
        std::fs::write(path, &ans.body).map_err(|e| failed(format!("write {}: {e}", a.output_file)))?;
        if a.print == Print::Body {
            say(format!("fetched {}: status {}, {} byte(s) written to {}\n", r.url, ans.status, ans.body.len(), a.output_file).as_bytes());
        }
        Ok(())
    };
    match run() {
        Ok(()) => 0,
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

// ───────────────────────────── check value ────────────────────────────

#[derive(clap::Args)]
pub struct CheckValue {
    /// The value to check, as the shell expanded it (`"$rc"`, `"$id"`);
    /// empty is a value (an unset variable) — `--empty` checks it.
    #[arg(long, value_name = "VALUE", allow_hyphen_values = true)]
    pub value: String,
    /// It must equal this — as numbers where both are integers (`007` =
    /// `7`), else as text. Empty = not checked (an empty value:
    /// `--empty true`).
    #[arg(long, value_name = "EQ", default_value = "", allow_hyphen_values = true)]
    pub eq: String,
    /// It must not equal this — as numbers where both are integers, else
    /// as text. Empty = not checked (`--empty false`).
    #[arg(long, value_name = "NE", default_value = "", allow_hyphen_values = true)]
    pub ne: String,
    /// It must be a number greater than this. Empty = not checked.
    #[arg(long, value_name = "GT", default_value = "", allow_hyphen_values = true)]
    pub gt: String,
    /// It must be a number greater than or equal to this. Empty = not
    /// checked.
    #[arg(long, value_name = "GE", default_value = "", allow_hyphen_values = true)]
    pub ge: String,
    /// It must be a number less than this. Empty = not checked.
    #[arg(long, value_name = "LT", default_value = "", allow_hyphen_values = true)]
    pub lt: String,
    /// It must be a number less than or equal to this. Empty = not
    /// checked.
    #[arg(long, value_name = "LE", default_value = "", allow_hyphen_values = true)]
    pub le: String,
    /// `true` = the value must be empty (`test -z`), `false` = it must
    /// not be (`test -n`). Empty = not checked.
    #[arg(long, value_name = "EMPTY", default_value = "", num_args = 0..=1, default_missing_value = "true")]
    pub empty: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

/// A number as `test` and a person read it: an integer (exactly), else a
/// decimal.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Num {
    Int(i128),
    Float(f64),
}

fn num(v: &str) -> Option<Num> {
    let t = v.trim();
    if let Ok(i) = t.strip_prefix('+').unwrap_or(t).parse::<i128>() {
        return Some(Num::Int(i));
    }
    match t.parse::<f64>() {
        Ok(f) if f.is_finite() && t.bytes().any(|b| b.is_ascii_digit()) => Some(Num::Float(f)),
        _ => None,
    }
}

fn num_cmp(a: Num, b: Num) -> std::cmp::Ordering {
    match (a, b) {
        (Num::Int(x), Num::Int(y)) => x.cmp(&y),
        _ => {
            let f = |n: Num| match n {
                Num::Int(i) => i as f64,
                Num::Float(f) => f,
            };
            f(a).partial_cmp(&f(b)).unwrap_or(std::cmp::Ordering::Equal)
        }
    }
}

/// An order check: its flag, its bound, its words, the orderings that hold.
type OrderCheck<'a> = (&'a str, &'a str, &'a str, fn(std::cmp::Ordering) -> bool);

pub fn check_value(a: &CheckValue) -> Res {
    use std::cmp::Ordering::*;
    let empty = match a.empty.trim() {
        "" => None,
        "true" => Some(true),
        "false" => Some(false),
        v => return Err(usage(format!("--empty {v}: true or false"))),
    };
    let ordered: [OrderCheck; 4] = [
        ("gt", &a.gt, "greater than", |o| o == Greater),
        ("ge", &a.ge, "at least", |o| o != Less),
        ("lt", &a.lt, "less than", |o| o == Less),
        ("le", &a.le, "at most", |o| o != Greater),
    ];
    let named = !a.eq.is_empty() || !a.ne.is_empty() || empty.is_some() || ordered.iter().any(|o| !o.1.is_empty());
    if !named {
        return Err(usage("no check given — name --eq, --ne, --gt, --ge, --lt, --le or --empty, or the check would pass without checking anything"));
    }
    // the call first: every bound named must be a number
    for (flag, bound, _, _) in &ordered {
        if !bound.is_empty() && num(bound).is_none() {
            return Err(usage(format!("--{flag} {bound}: not a number")));
        }
    }
    let value = a.value.as_str();
    let shown = format!("\"{value}\"");
    let mut held: Vec<String> = Vec::new();
    let mut j = json!({"ok": true, "value": value, "eq": a.eq, "ne": a.ne, "gt": a.gt, "ge": a.ge, "lt": a.lt, "le": a.le, "empty": empty});
    let fail = |what: String, j: &Value| Err(differs(format!("value {shown}: expected {what}, found {shown}"), j.clone()));
    if let Some(e) = empty {
        if e != value.is_empty() {
            return fail(if e { "an empty value".into() } else { "a value that is not empty".into() }, &j);
        }
        held.push(if e { "empty".into() } else { "not empty".into() });
    }
    // eq / ne: as numbers where both are integers, else as text
    let same = |other: &str| match (num(value), num(other)) {
        (Some(x @ Num::Int(_)), Some(y @ Num::Int(_))) => num_cmp(x, y) == Equal,
        _ => value == other,
    };
    if !a.eq.is_empty() {
        if !same(&a.eq) {
            return fail(format!("= \"{}\"", a.eq), &j);
        }
        held.push(format!("= \"{}\"", a.eq));
    }
    if !a.ne.is_empty() {
        if same(&a.ne) {
            return fail(format!("!= \"{}\"", a.ne), &j);
        }
        held.push(format!("!= \"{}\"", a.ne));
    }
    for (flag, bound, words, test) in &ordered {
        if bound.is_empty() {
            continue;
        }
        let Some(v) = num(value) else {
            return Err(usage(format!("--{flag} {bound}: the value {shown} is not a number")));
        };
        if !test(num_cmp(v, num(bound).expect("checked above"))) {
            return fail(format!("a number {words} {bound}"), &j);
        }
        held.push(format!("{words} {bound}"));
    }
    if let Value::Object(m) = &mut j {
        m.insert("held".into(), json!(held));
    }
    Ok(Done { line: format!("value {shown}: {}, as expected", held.join(", ")), json: j })
}

// ─────────────────────────── remove directory ─────────────────────────

#[derive(clap::Args)]
pub struct RemoveDirectory {
    /// The directory to remove with everything in it. Not there = no
    /// error; a file or a link given is removed (a link, not what it
    /// points to). `/`, an empty value and the account's home directory
    /// are refused.
    #[arg(long, value_name = "DIRECTORY", value_hint = clap::ValueHint::AnyPath)]
    pub directory: String,
    /// true = remove nothing: say what would be removed.
    #[arg(long = "dry-run", value_name = "DRY_RUN", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub dry_run: bool,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

/// The files, directories, links and bytes of a tree (not following links).
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    pub files: u64,
    pub directories: u64,
    pub links: u64,
    pub bytes: u64,
}

impl Tally {
    fn words(&self) -> String {
        format!("{} file(s), {} directory(ies), {} link(s), {} byte(s)", self.files, self.directories, self.links, self.bytes)
    }
    fn json(&self) -> Value {
        json!({"files": self.files, "directories": self.directories, "links": self.links, "bytes": self.bytes})
    }
}

fn tally(path: &Path, t: &mut Tally) -> std::io::Result<()> {
    let md = std::fs::symlink_metadata(path)?;
    if md.file_type().is_symlink() {
        t.links += 1;
    } else if md.is_dir() {
        t.directories += 1;
        for e in std::fs::read_dir(path)? {
            tally(&e?.path(), t)?;
        }
    } else {
        t.files += 1;
        t.bytes += md.len();
    }
    Ok(())
}

/// A path without its trailing slashes (`/` stays `/`): `link/` names the
/// link, never what it points to.
fn trimmed(p: &str) -> &str {
    let t = p.trim_end_matches('/');
    if t.is_empty() && p.starts_with('/') {
        "/"
    } else {
        t
    }
}

/// The account's home directory, resolved (none where HOME is not set).
fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").filter(|h| !h.is_empty()).map(|h| std::fs::canonicalize(&h).unwrap_or_else(|_| PathBuf::from(h)))
}

pub fn remove_directory(a: &RemoveDirectory) -> Res {
    if a.directory.trim().is_empty() {
        return Err(usage("--directory is needed: the directory to remove (an empty value is refused)"));
    }
    let name = trimmed(&a.directory);
    let path = Path::new(name);
    let md = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Done {
                line: format!("{}: not there, nothing removed", a.directory),
                json: json!({"directory": a.directory, "removed": false, "existed": false, "dry_run": a.dry_run}),
            });
        }
        Err(e) => return Err(failed(format!("{}: {e}", a.directory))),
    };
    // the refusals: the root and the account's home, by any spelling
    if md.is_dir() {
        let real = std::fs::canonicalize(path).map_err(|e| failed(format!("{}: {e}", a.directory)))?;
        if real == Path::new("/") {
            return Err(usage(format!("{}: is the root directory — refused", a.directory)));
        }
        if home_dir().is_some_and(|h| h == real) {
            return Err(usage(format!("{}: is the account's home directory — refused", a.directory)));
        }
    }
    let mut t = Tally::default();
    tally(path, &mut t).map_err(|e| failed(format!("read {}: {e}", a.directory)))?;
    let kind = if md.file_type().is_symlink() {
        "link"
    } else if md.is_dir() {
        "directory"
    } else {
        "file"
    };
    let mut j = t.json();
    if let Value::Object(m) = &mut j {
        m.insert("directory".into(), json!(a.directory));
        m.insert("kind".into(), json!(kind));
        m.insert("existed".into(), json!(true));
        m.insert("removed".into(), json!(!a.dry_run));
        m.insert("dry_run".into(), json!(a.dry_run));
    }
    let what = if kind == "directory" { format!("{} ({})", a.directory, t.words()) } else { format!("{} (a {kind})", a.directory) };
    if a.dry_run {
        command_spec::dry_run::say(
            "util",
            "remove directory",
            command_spec::dry_run::NOTHING_CHANGED,
            &[("command", "aoex util remove directory"), ("summary", &format!("would remove {what}"))],
        );
        return Ok(Done { line: format!("would remove {what}"), json: j });
    }
    let r = if kind == "directory" { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
    r.map_err(|e| failed(format!("remove {}: {e}", a.directory)))?;
    Ok(Done { line: format!("removed {what}"), json: j })
}

// ──────────────────────────── copy directory ──────────────────────────

#[derive(clap::Args)]
pub struct CopyDirectory {
    /// The directory to copy, with everything in it (a link to a
    /// directory given here is followed).
    #[arg(long, value_name = "SOURCE", value_hint = clap::ValueHint::AnyPath)]
    pub source: String,
    /// Where the copy goes: a name that is not there becomes the copy; a
    /// directory that is there gets the copy in it, under the source's
    /// name (as `cp -r` does). The directories above it are made.
    #[arg(long, value_name = "TARGET", value_hint = clap::ValueHint::AnyPath)]
    pub target: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

/// Set a file's or directory's access and modification times (the link
/// itself is not touched: its times are not kept).
fn set_times(path: &Path, md: &std::fs::Metadata) -> std::io::Result<()> {
    let mut times = std::fs::FileTimes::new();
    if let Ok(t) = md.modified() {
        times = times.set_modified(t);
    }
    if let Ok(t) = md.accessed() {
        times = times.set_accessed(t);
    }
    std::fs::File::open(path)?.set_times(times)
}

/// Copy `src` (a directory) to `dst`: files with their content, mode and
/// times, links as links, directories with their mode and times (set after
/// their content, so a read-only directory still takes it). Other kinds (a
/// FIFO, a socket, a device) are counted in `skipped`.
fn copy_tree(src: &Path, dst: &Path, t: &mut Tally, skipped: &mut Vec<String>) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let md = std::fs::metadata(src)?;
    match std::fs::create_dir(dst) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && dst.is_dir() => {}
        Err(e) => return Err(e),
    }
    // writable while it is filled
    set_mode(dst, 0o700 | md.permissions().mode())?;
    t.directories += 1;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let (from, to) = (e.path(), dst.join(e.file_name()));
        let fmd = std::fs::symlink_metadata(&from)?;
        let ft = fmd.file_type();
        if ft.is_symlink() {
            if std::fs::symlink_metadata(&to).is_ok() {
                std::fs::remove_file(&to)?;
            }
            std::os::unix::fs::symlink(std::fs::read_link(&from)?, &to)?;
            t.links += 1;
        } else if ft.is_dir() {
            copy_tree(&from, &to, t, skipped)?;
        } else if ft.is_file() {
            if std::fs::symlink_metadata(&to).is_ok_and(|m| m.file_type().is_symlink()) {
                std::fs::remove_file(&to)?;
            }
            t.bytes += std::fs::copy(&from, &to)?;
            set_times(&to, &fmd)?;
            t.files += 1;
        } else {
            skipped.push(from.display().to_string());
        }
    }
    set_mode(dst, md.permissions().mode() & 0o7777)?;
    set_times(dst, &md)
}

pub fn copy_directory(a: &CopyDirectory) -> Res {
    if a.source.is_empty() || a.target.is_empty() {
        return Err(usage("--source and --target are needed: the directory and where its copy goes"));
    }
    let src = Path::new(trimmed(&a.source));
    let md = std::fs::metadata(src).map_err(|e| failed(format!("{}: {e}", a.source)))?;
    if !md.is_dir() {
        return Err(usage(format!("{} is no directory: copy directory copies a tree (one file: aoex util copy file)", a.source)));
    }
    let target = Path::new(trimmed(&a.target));
    let dst = if target.is_dir() {
        let base = std::fs::canonicalize(src).map_err(|e| failed(format!("{}: {e}", a.source)))?;
        target.join(base.file_name().ok_or_else(|| usage(format!("{}: no name to copy under", a.source)))?)
    } else if std::fs::symlink_metadata(target).is_ok() {
        return Err(failed(format!("{} is there and is no directory: a directory is not copied over a file", a.target)));
    } else {
        make_parent(target)?;
        target.to_path_buf()
    };
    // never into itself: the copy would copy the copy
    let real_src = std::fs::canonicalize(src).map_err(|e| failed(format!("{}: {e}", a.source)))?;
    let parent_real = dst.parent().filter(|p| !p.as_os_str().is_empty()).map_or_else(|| std::env::current_dir().ok(), |p| std::fs::canonicalize(p).ok());
    if let Some(p) = parent_real {
        let real_dst = p.join(dst.file_name().unwrap_or_default());
        if real_dst.starts_with(&real_src) {
            return Err(usage(format!("{} is inside {}: a directory is not copied into itself", dst.display(), a.source)));
        }
    }
    let mut t = Tally::default();
    let mut skipped = Vec::new();
    copy_tree(src, &dst, &mut t, &mut skipped).map_err(|e| failed(format!("copy {} to {}: {e}", a.source, dst.display())))?;
    let mut j = t.json();
    if let Value::Object(m) = &mut j {
        m.insert("source".into(), json!(a.source));
        m.insert("target".into(), json!(dst.display().to_string()));
        m.insert("skipped".into(), json!(skipped));
    }
    let skip = if skipped.is_empty() { String::new() } else { format!(", {} skipped (no file, directory or link)", skipped.len()) };
    Ok(Done { line: format!("copied {} to {} ({}{skip})", a.source, dst.display(), t.words()), json: j })
}

// ───────────────────────────── create token ───────────────────────────

/// How a token is written.
#[derive(clap::ValueEnum, Clone, Copy, PartialEq, Eq, Debug)]
pub enum TokenFormat {
    Hex,
    Base64,
    /// base64 with the URL-safe alphabet (`-`, `_`), unpadded (RFC 4648 §5)
    Base64url,
}

#[derive(clap::Args)]
pub struct CreateToken {
    /// How many random bytes (1 to 4096): 32 = a 256-bit secret.
    #[arg(long, value_name = "TOKEN_BYTES")]
    pub bytes: u32,
    /// hex (two digits a byte), base64 (the standard alphabet, padded) or
    /// base64url (the URL-safe alphabet, unpadded).
    #[arg(long, value_enum, value_name = "TOKEN_FORMAT", default_value = "hex")]
    pub format: TokenFormat,
    /// Write the token into this file (mode 0600, the directories above it
    /// made) instead of printing it; empty = print it.
    #[arg(long = "output-file", value_name = "OUTPUT_FILE", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub output_file: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

/// `n` bytes from the operating system's random source.
pub fn random_bytes(n: usize) -> std::io::Result<Vec<u8>> {
    let mut b = vec![0u8; n];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Base64, the standard alphabet with `=` padding (RFC 4648 §4).
/// Base64 with the URL-safe alphabet, no padding (RFC 4648 §5).
pub fn base64url(bytes: &[u8]) -> String {
    base64(bytes).trim_end_matches('=').replace('+', "-").replace('/', "_")
}

pub fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            out.push(if i <= c.len() { A[((n >> shift) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// The largest token: past it a token is a file of random bytes.
const TOKEN_MAX: u32 = 4096;

pub fn create_token(a: &CreateToken) -> Res {
    if a.bytes == 0 || a.bytes > TOKEN_MAX {
        return Err(usage(format!("--bytes {}: from 1 to {TOKEN_MAX}", a.bytes)));
    }
    let raw = random_bytes(a.bytes as usize).map_err(|e| failed(format!("read the random source: {e}")))?;
    let (token, format) = match a.format {
        TokenFormat::Hex => (hex(&raw), "hex"),
        TokenFormat::Base64 => (base64(&raw), "base64"),
        TokenFormat::Base64url => (base64url(&raw), "base64url"),
    };
    if a.output_file.is_empty() {
        // the token itself is the output (as `openssl rand -hex 32` printed it)
        return Ok(Done { line: token.clone(), json: json!({"bytes": a.bytes, "format": format, "token": token}) });
    }
    let path = Path::new(&a.output_file);
    make_parent(path)?;
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| failed(format!("write {}: {e}", a.output_file)))?;
        // a file there before keeps no wider mode
        set_mode(path, 0o600).map_err(|e| failed(format!("set the mode of {}: {e}", a.output_file)))?;
        f.write_all(format!("{token}\n").as_bytes()).map_err(|e| failed(format!("write {}: {e}", a.output_file)))?;
    }
    Ok(Done {
        line: format!("wrote a token of {} random byte(s) as {format} to {} (mode 0600)", a.bytes, a.output_file),
        json: json!({"bytes": a.bytes, "format": format, "file": a.output_file}),
    })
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
        let done = create_directory(&CreateDirectory { directory: s(&dir), file_mode: "750".into(), temporary: false, output: Output::Text }).unwrap();
        assert!(dir.is_dir());
        assert_eq!(done.line, format!("created {}", dir.display()));
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o7777, 0o750);
        let again = create_directory(&CreateDirectory { directory: s(&dir), file_mode: String::new(), temporary: false, output: Output::Text }).unwrap();
        assert_eq!(again.json["created"], false);
        assert!(again.line.ends_with("already there"));
        let f = d.join("file");
        std::fs::write(&f, "").unwrap();
        assert_eq!(create_directory(&CreateDirectory { directory: s(&f), file_mode: String::new(), temporary: false, output: Output::Text }).unwrap_err().code, 1);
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
        assert_eq!(show_file(&ShowFile { file: "/nonexistent/util-verbs".into(), ..show_args() }), 1);
        assert_eq!(show_file(&ShowFile { file: "/etc/hostname".into(), lines: Some(1), tail: Some(1), ..show_args() }), 2);
    }

    // tests: check text
    #[test]
    fn check_text_finds_counts_and_says_what_differed() {
        let t = "start\nrow;1\nrow;2\ndone rc=0\n";
        let re = |p: &str| regex::Regex::new(p).unwrap();
        assert_eq!(check_text_in("f", t, "row;", "", None, None).unwrap().line, "f: 2 line(s) containing `row;`");
        assert_eq!(check_text_in("f", t, "", "", Some(&re("rc=[0-9]+$")), Some(1)).unwrap().json["found"], 1);
        assert!(check_text_in("f", t, "row", "", Some(&re("2$")), Some(1)).is_ok(), "both must hold on one line");
        assert!(check_text_in("f", t, "error", "", None, Some(0)).is_ok(), "--count 0: no line has it");
        assert_eq!(check_text_in("f", t, "", "", None, Some(4)).unwrap().line, "f: 4 line(s), as expected");
        let e = check_text_in("f", t, "error", "", None, None).unwrap_err();
        assert_eq!((e.code, e.message.as_str()), (1, "f: expected a line containing `error`, found none (in 4 line(s))"));
        assert_eq!(e.json.unwrap()["ok"], false);
        let e = check_text_in("f", t, "row;", "", None, Some(3)).unwrap_err();
        assert_eq!(e.message, "f: expected 3 line(s) containing `row;`, found 2 (of 4 line(s))");
        let e = check_text_in("f", t, "", "", None, Some(5)).unwrap_err();
        assert_eq!(e.message, "f: expected 5 line(s), found 4");
        // the call: no check, a bad expression → 2; no file → 1
        let a = |contains: &str, matches: &str| CheckText { file: "/nonexistent/util-verbs".into(), directory: String::new(), contains: contains.into(), equals: String::new(), matches: matches.into(), count: None, output: Output::Text };
        assert_eq!(check_text(&a("", "")).unwrap_err().code, 2);
        assert_eq!(check_text(&a("", "(")).unwrap_err().code, 2);
        assert_eq!(check_text(&a("x", "")).unwrap_err().code, 1);
    }

    fn file_args(file: &Path) -> CheckFile {
        CheckFile { file: s(file), exists: None, bytes: None, min_bytes: None, file_mode: String::new(), same_as: String::new(), sha256: String::new(), kind: None, executable: None, link_target: String::new(), newer_than: String::new(), output: Output::Text }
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

    fn show_args() -> ShowFile {
        ShowFile { file: "f".into(), lines: None, tail: None, bytes: None, contains: String::new(), matches: String::new(), equals: String::new(), invert: false, sort: String::new(), unique: false, count: false }
    }

    // tests: show file (the lines it prints)
    #[test]
    fn show_file_filters_sorts_and_cuts_its_lines() {
        let t = "10 b\n9 a\n# note\n9 a\n100 c\n";
        let l = |a: ShowFile| shaped_lines(&a, t).unwrap();
        // grep, grep -E, grep -x, grep -v
        assert_eq!(l(ShowFile { contains: "a".into(), ..show_args() }), ["9 a", "9 a"]);
        assert_eq!(l(ShowFile { matches: "^[0-9]+ [bc]$".into(), ..show_args() }), ["10 b", "100 c"]);
        assert_eq!(l(ShowFile { equals: "# note".into(), ..show_args() }), ["# note"]);
        assert_eq!(l(ShowFile { matches: "^#".into(), invert: true, ..show_args() }).len(), 4);
        // sort, sort -n, sort -u, uniq (neighbours only)
        assert_eq!(l(ShowFile { sort: "true".into(), ..show_args() }), ["# note", "10 b", "100 c", "9 a", "9 a"]);
        assert_eq!(l(ShowFile { sort: "numeric".into(), matches: "^[0-9]".into(), ..show_args() }), ["9 a", "9 a", "10 b", "100 c"]);
        assert_eq!(l(ShowFile { sort: "true".into(), unique: true, ..show_args() }).len(), 4);
        assert_eq!(l(ShowFile { unique: true, ..show_args() }).len(), 5);
        // … | head -1, … | tail -1: the cut comes last
        assert_eq!(l(ShowFile { sort: "numeric".into(), matches: "^[0-9]".into(), tail: Some(1), ..show_args() }), ["100 c"]);
        assert_eq!(l(ShowFile { contains: "a".into(), lines: Some(1), ..show_args() }), ["9 a"]);
        assert_eq!(shaped_lines(&ShowFile { invert: true, ..show_args() }, t).unwrap_err().code, 2);
        assert_eq!(shaped_lines(&ShowFile { sort: "down".into(), ..show_args() }, t).unwrap_err().code, 2);
        assert_eq!(shaped_lines(&ShowFile { matches: "(".into(), ..show_args() }, t).unwrap_err().code, 2);
    }

    fn wait_args() -> WaitArgs {
        WaitArgs { file: String::new(), port: None, host: "127.0.0.1".into(), url: String::new(), min_bytes: None, contains: String::new(), matches: String::new(), next_second: false, seconds: String::new(), timeout: "5s".into(), output: Output::Text }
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

    fn fetch_args(url: &str) -> FetchUrl {
        FetchUrl {
            url: url.into(),
            method: String::new(),
            header: Vec::new(),
            header_file: Vec::new(),
            http_version: String::new(),
            form: Vec::new(),
            follow: false,
            data: String::new(),
            data_file: String::new(),
            query: Vec::new(),
            user: String::new(),
            tls_ca: String::new(),
            tls_cert: String::new(),
            tls_key: String::new(),
            headers_file: String::new(),
            print: Print::Body,
            output_file: String::new(),
            expect_status: None,
            timeout: "5s".into(),
        }
    }

    /// A stand-in that answers once with `answer` and hands back the
    /// request it read (its head and the body its Content-Length names).
    fn serve_recording(answer: &'static str) -> (u16, std::sync::mpsc::Receiver<String>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let Ok((mut c, _)) = l.accept() else { return };
            let mut seen = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                if let Some(end) = seen.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&seen[..end]).to_ascii_lowercase();
                    let len = head.lines().find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())).unwrap_or(0);
                    if seen.len() >= end + 4 + len {
                        break;
                    }
                }
                match c.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => seen.extend_from_slice(&buf[..n]),
                }
            }
            let _ = tx.send(String::from_utf8_lossy(&seen).into_owned());
            let _ = c.write_all(answer.as_bytes());
        });
        (port, rx)
    }

    #[test]
    fn fetch_url_sends_the_method_headers_body_query_and_user_and_prints_what_is_named() {
        let d = scratch("fetch2");
        // a POST with a body, two headers, a header file, a query, basic auth
        std::fs::write(d.join("secret.hdr"), "X-Vault-Token: s.abc\n\nX-Two: 2\n").unwrap();
        let (port, rx) = serve_recording("HTTP/1.1 201 Created\r\nLocation: /o/1\r\nContent-Length: 2\r\n\r\nok");
        let a = FetchUrl {
            method: "post".into(),
            header: vec!["Content-Type: application/json".into(), "X-One: 1".into()],
            header_file: vec![s(&d.join("secret.hdr"))],
            data: "{\"a\":1}".into(),
            query: vec!["q=a b&c".into(), "flag".into()],
            user: "alice:pw".into(),
            headers_file: s(&d.join("h/head.txt")),
            print: Print::Status,
            output_file: s(&d.join("body")),
            ..fetch_args(&format!("http://127.0.0.1:{port}/orders?x=1"))
        };
        assert_eq!(fetch_url(&a), 0);
        let req = rx.recv().unwrap();
        assert!(req.starts_with("POST /orders?x=1&q=a%20b%26c&flag HTTP/1.1\r\n"), "{req}");
        for h in ["Content-Type: application/json\r\n", "X-One: 1\r\n", "X-Vault-Token: s.abc\r\n", "X-Two: 2\r\n", "Authorization: Basic YWxpY2U6cHc=\r\n", "Content-Length: 7\r\n"] {
            assert!(req.contains(h), "{h} in {req}");
        }
        assert!(req.ends_with("\r\n\r\n{\"a\":1}"), "{req}");
        assert!(!req.contains("x-www-form-urlencoded"), "a Content-Type named is not added again");
        assert_eq!(std::fs::read_to_string(d.join("h/head.txt")).unwrap(), "HTTP/1.1 201 Created\r\nLocation: /o/1\r\nContent-Length: 2\r\n\r\n");
        assert_eq!(std::fs::read_to_string(d.join("body")).unwrap(), "ok");
        // --print status: any status is an answer (exit 0), unless --expect-status names one
        let (port, _rx) = serve_recording("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        assert_eq!(fetch_url(&FetchUrl { print: Print::Status, ..fetch_args(&format!("http://127.0.0.1:{port}/")) }), 0);
        let (port, _rx) = serve_recording("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        assert_eq!(fetch_url(&FetchUrl { print: Print::Status, expect_status: Some(200), ..fetch_args(&format!("http://127.0.0.1:{port}/")) }), 1);
        // HEAD: no body is read; DELETE with no body; --data-file
        let (port, rx) = serve_recording("HTTP/1.1 200 OK\r\nContent-Length: 50\r\n\r\n");
        assert_eq!(fetch_url(&FetchUrl { method: "HEAD".into(), print: Print::None, ..fetch_args(&format!("http://127.0.0.1:{port}/")) }), 0);
        assert!(rx.recv().unwrap().starts_with("HEAD / HTTP/1.1"));
        std::fs::write(d.join("payload"), "from a file").unwrap();
        let (port, rx) = serve_recording("HTTP/1.1 204 No Content\r\n\r\n");
        assert_eq!(fetch_url(&FetchUrl { method: "PUT".into(), data_file: s(&d.join("payload")), print: Print::None, ..fetch_args(&format!("http://127.0.0.1:{port}/k")) }), 0);
        let req = rx.recv().unwrap();
        assert!(req.starts_with("PUT /k HTTP/1.1") && req.ends_with("from a file"), "{req}");
        // the call: a method that is none, a header that is none, --data with --data-file,
        // a user with no password, HTTP/2 over http://, a version that is none
        let u = "http://127.0.0.1:9/";
        for bad in [
            FetchUrl { method: "FETCH".into(), ..fetch_args(u) },
            FetchUrl { header: vec!["no colon".into()], ..fetch_args(u) },
            FetchUrl { data: "a".into(), data_file: "b".into(), ..fetch_args(u) },
            FetchUrl { user: "alice".into(), ..fetch_args(u) },
            FetchUrl { http_version: "2".into(), ..fetch_args(u) },
            FetchUrl { http_version: "3".into(), ..fetch_args(u) },
        ] {
            assert_eq!(fetch_url(&bad), 2);
        }
        std::fs::write(d.join("bad.hdr"), "X-Vault-Token s.abc\n").unwrap();
        let e = fetch_request(&FetchUrl { header_file: vec![s(&d.join("bad.hdr"))], ..fetch_args(u) }).unwrap_err();
        assert!(e.code == 2 && e.message.contains("line 1") && !e.message.contains("s.abc"), "{}", e.message);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn fetch_url_sends_a_form_and_follows_redirects_when_asked() {
        let d = scratch("fetch3");
        std::fs::write(d.join("v"), "a&b c").unwrap();
        let (port, rx) = serve_recording("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
        let a = FetchUrl { form: vec!["x=1+1".into(), format!("y@{}", s(&d.join("v")))], print: Print::None, ..fetch_args(&format!("http://127.0.0.1:{port}/f")) };
        assert_eq!(fetch_url(&a), 0);
        let req = rx.recv().unwrap();
        assert!(req.starts_with("POST /f ") && req.contains("application/x-www-form-urlencoded") && req.ends_with("\r\n\r\nx=1%2B1&y=a%26b%20c"), "{req}");
        assert_eq!(fetch_url(&FetchUrl { form: vec!["novalue".into()], ..fetch_args(&format!("http://127.0.0.1:{port}/")) }), 2);
        assert_eq!(fetch_url(&FetchUrl { form: vec!["a=1".into()], data: "x".into(), ..fetch_args(&format!("http://127.0.0.1:{port}/")) }), 2);
        // a 303 after a POST: followed as GET, without the body
        let (to, rx2) = serve_recording("HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nhere");
        let redirect: &'static str = Box::leak(format!("HTTP/1.1 303 See Other\r\nLocation: http://127.0.0.1:{to}/done\r\nContent-Length: 0\r\n\r\n").into_boxed_str());
        let (from, _rx) = serve_recording(redirect);
        let mut r = fetch_request(&FetchUrl { data: "b".into(), ..fetch_args(&format!("http://127.0.0.1:{from}/start")) }).unwrap();
        let ans = follow(&mut r).unwrap();
        assert_eq!((ans.status, ans.body.as_slice()), (200, &b"here"[..]));
        assert!(rx2.recv().unwrap().starts_with("GET /done "));
        // not followed unless asked: the 3xx is the answer (no 2xx: exit 1)
        let (from, _rx) = serve_recording(redirect);
        assert_eq!(fetch_url(&fetch_args(&format!("http://127.0.0.1:{from}/start"))), 1);
        // the Location read against the URL
        assert_eq!(resolve("http://h:1/a/b?q", "c"), "http://h:1/a/c");
        assert_eq!(resolve("http://h:1/a/b", "/x"), "http://h:1/x");
        assert_eq!(resolve("https://h/a", "//g/y"), "https://g/y");
        assert_eq!(resolve("http://h", "z"), "http://h/z");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_query_is_encoded_and_curl_gets_every_flag() {
        assert_eq!(with_query("http://h/p", &["a=1 2".into()]), "http://h/p?a=1%202");
        assert_eq!(with_query("http://h/p?x=1#f", &["=ü".into()]), "http://h/p?x=1&%C3%BC#f");
        assert_eq!(with_query("http://h/p?", &["k=a/b".into()]), "http://h/p?k=a%2Fb");
        let r = Request {
            method: "POST".into(),
            url: "https://h/x".into(),
            body: Some(b"b".to_vec()),
            tls_ca: "ca.pem".into(),
            tls_cert: "c.pem".into(),
            tls_key: "k.pem".into(),
            http_version: "2".into(),
            timeout: Duration::from_secs(3),
            ..Request::default()
        };
        let a = curl_args(&r, Path::new("/t/cfg"), Path::new("/t/head"), Some(Path::new("/t/body"))).join(" ");
        for want in ["--dump-header /t/head", "--config /t/cfg", "--request POST", "--http2", "--data-binary @/t/body", "--cacert ca.pem", "--cert c.pem", "--key k.pem", "-- https://h/x"] {
            assert!(a.contains(want), "{want} in {a}");
        }
        let head = curl_args(&Request { method: "HEAD".into(), url: "https://h/".into(), ..Request::default() }, Path::new("c"), Path::new("h"), None).join(" ");
        assert!(head.contains("--head") && !head.contains("--request"), "{head}");
        assert_eq!(curl_quoted("a\"b\\c"), "\"a\\\"b\\\\c\"");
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
        let args = |expect: Option<u16>| FetchUrl { output_file: s(&out), expect_status: expect, ..fetch_args(&format!("http://127.0.0.1:{port}/")) };
        assert_eq!(fetch_url(&args(None)), 1);
        assert!(!out.exists(), "a failed fetch writes no file");
        assert_eq!(fetch_url(&args(Some(503))), 0);
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "down!!!");
        // no URL, a scheme it does not speak: the call is wrong; nothing listening: 1
        assert_eq!(fetch_url(&fetch_args("ftp://x/y")), 2);
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert_eq!(fetch_url(&FetchUrl { timeout: "1s".into(), ..fetch_args(&format!("http://127.0.0.1:{closed}/")) }), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    // tests: check value
    fn value_args(v: &str) -> CheckValue {
        CheckValue {
            value: v.into(),
            eq: String::new(),
            ne: String::new(),
            gt: String::new(),
            ge: String::new(),
            lt: String::new(),
            le: String::new(),
            empty: String::new(),
            output: Output::Text,
        }
    }

    #[test]
    fn check_value_compares_as_text_or_as_numbers_and_says_what_differed() {
        // eq / ne: text, or numbers where both are integers
        assert!(check_value(&CheckValue { eq: "done".into(), ..value_args("done") }).is_ok());
        assert!(check_value(&CheckValue { eq: "7".into(), ..value_args("007") }).is_ok());
        assert!(check_value(&CheckValue { eq: "1.0".into(), ..value_args("1") }).is_err(), "1 and 1.0 are no two integers: text");
        let e = check_value(&CheckValue { eq: "b".into(), ..value_args("a") }).unwrap_err();
        assert_eq!(e.code, 1);
        assert_eq!(e.message, "value \"a\": expected = \"b\", found \"a\"");
        assert_eq!(e.json.unwrap()["ok"], json!(false));
        assert!(check_value(&CheckValue { ne: "0".into(), ..value_args("2") }).is_ok());
        assert_eq!(check_value(&CheckValue { ne: "0".into(), ..value_args("00") }).unwrap_err().code, 1);
        // the order checks: numbers, every one named must hold
        let d = check_value(&CheckValue { gt: "0".into(), le: "10".into(), ..value_args("10") }).unwrap();
        assert_eq!(d.line, "value \"10\": greater than 0, at most 10, as expected");
        assert!(check_value(&CheckValue { ge: "-5".into(), lt: "2.5".into(), ..value_args("-1.5") }).is_ok());
        let e = check_value(&CheckValue { gt: "0".into(), lt: "5".into(), ..value_args("5") }).unwrap_err();
        assert_eq!((e.code, e.message.as_str()), (1, "value \"5\": expected a number less than 5, found \"5\""));
        // empty or not
        assert!(check_value(&CheckValue { empty: "true".into(), ..value_args("") }).is_ok());
        assert!(check_value(&CheckValue { empty: "false".into(), ..value_args("x") }).is_ok());
        let e = check_value(&CheckValue { empty: "false".into(), ..value_args("") }).unwrap_err();
        assert!(e.code == 1 && e.message.contains("expected a value that is not empty"), "{}", e.message);
        // the call: no check, a bound or a value that is no number, an --empty that is no bool
        assert_eq!(check_value(&value_args("x")).unwrap_err().code, 2);
        assert_eq!(check_value(&CheckValue { gt: "many".into(), ..value_args("3") }).unwrap_err().code, 2);
        assert_eq!(check_value(&CheckValue { gt: "1".into(), ..value_args("three") }).unwrap_err().code, 2);
        assert_eq!(check_value(&CheckValue { empty: "yes".into(), ..value_args("") }).unwrap_err().code, 2);
    }

    // tests: remove directory
    #[test]
    fn remove_directory_removes_the_tree_a_file_or_a_link_and_refuses_root_and_home() {
        let d = scratch("rmdir");
        let tree = d.join("tree");
        std::fs::create_dir_all(tree.join("a/b")).unwrap();
        std::fs::write(tree.join("a/b/f.txt"), "12345").unwrap();
        std::fs::write(tree.join("top.txt"), "x").unwrap();
        std::os::unix::fs::symlink(&d, tree.join("up")).unwrap();
        let args = |p: &Path, dry: bool| RemoveDirectory { directory: s(p), dry_run: dry, output: Output::Text };
        // the dry run removes nothing and counts what would go
        let done = remove_directory(&args(&tree, true)).unwrap();
        assert!(done.line.starts_with("would remove") && done.line.contains("2 file(s), 3 directory(ies), 1 link(s), 6 byte(s)"), "{}", done.line);
        assert!(tree.join("a/b/f.txt").exists());
        // the removal: the link inside is removed, never what it points to
        let done = remove_directory(&args(&tree, false)).unwrap();
        assert!(done.line.starts_with("removed "), "{}", done.line);
        assert!(!tree.exists() && d.exists());
        // not there: no error
        assert!(remove_directory(&args(&tree, false)).unwrap().line.ends_with("not there, nothing removed"));
        // a file and a link to a directory (with a slash) are removed as they are
        std::fs::write(d.join("f"), "x").unwrap();
        remove_directory(&args(&d.join("f"), false)).unwrap();
        assert!(!d.join("f").exists());
        std::fs::create_dir(d.join("kept")).unwrap();
        std::fs::write(d.join("kept/k"), "k").unwrap();
        std::os::unix::fs::symlink(d.join("kept"), d.join("ln")).unwrap();
        remove_directory(&RemoveDirectory { directory: format!("{}/", s(&d.join("ln"))), dry_run: false, output: Output::Text }).unwrap();
        assert!(std::fs::symlink_metadata(d.join("ln")).is_err() && d.join("kept/k").exists());
        // the refusals: /, empty, the home directory (any spelling)
        for bad in ["/", "//", "/..", "", " "] {
            let e = remove_directory(&RemoveDirectory { directory: bad.into(), dry_run: true, output: Output::Text }).unwrap_err();
            assert_eq!(e.code, 2, "{bad}");
        }
        if let Some(h) = std::env::var_os("HOME") {
            let e = remove_directory(&RemoveDirectory { directory: format!("{}/", h.to_string_lossy()), dry_run: true, output: Output::Text }).unwrap_err();
            assert_eq!(e.code, 2);
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    // tests: copy directory
    #[test]
    fn copy_directory_copies_the_tree_with_modes_times_and_links_as_cp_r_does() {
        let d = scratch("cpdir");
        let src = d.join("src");
        std::fs::create_dir_all(src.join("sub/deep")).unwrap();
        std::fs::write(src.join("a.txt"), "alpha").unwrap();
        std::fs::write(src.join("sub/deep/b.sh"), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(src.join("sub/deep/b.sh"), std::fs::Permissions::from_mode(0o750)).unwrap();
        std::os::unix::fs::symlink("../a.txt", src.join("sub/link")).unwrap();
        let old = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        std::fs::File::open(src.join("a.txt")).unwrap().set_modified(old).unwrap();
        std::fs::set_permissions(src.join("sub"), std::fs::Permissions::from_mode(0o555)).unwrap();
        let args = |t: &Path| CopyDirectory { source: s(&src), target: s(t), output: Output::Text };
        // a target that is not there becomes the copy (the directories above it made)
        let to = d.join("new/copy");
        let done = copy_directory(&args(&to)).unwrap();
        assert!(done.line.contains("2 file(s), 3 directory(ies), 1 link(s), 15 byte(s)"), "{}", done.line);
        assert_eq!(std::fs::read_to_string(to.join("a.txt")).unwrap(), "alpha");
        assert_eq!(std::fs::metadata(to.join("sub/deep/b.sh")).unwrap().permissions().mode() & 0o7777, 0o750);
        assert_eq!(std::fs::metadata(to.join("sub")).unwrap().permissions().mode() & 0o7777, 0o555);
        assert_eq!(std::fs::metadata(to.join("a.txt")).unwrap().modified().unwrap(), old);
        assert_eq!(std::fs::read_link(to.join("sub/link")).unwrap(), Path::new("../a.txt"));
        // a directory that is there gets the copy in it, under the source's name
        let into = d.join("into");
        std::fs::create_dir(&into).unwrap();
        let done = copy_directory(&args(&into)).unwrap();
        assert_eq!(done.json["target"], json!(s(&into.join("src"))));
        assert!(into.join("src/sub/deep/b.sh").exists());
        // again: copied over, file by file
        assert!(copy_directory(&args(&into)).is_ok());
        // a file as source: the call is wrong; a file as target: not done; into itself: wrong
        assert_eq!(copy_directory(&CopyDirectory { source: s(&src.join("a.txt")), target: s(&d.join("x")), output: Output::Text }).unwrap_err().code, 2);
        std::fs::write(d.join("file"), "f").unwrap();
        assert_eq!(copy_directory(&args(&d.join("file"))).unwrap_err().code, 1);
        assert_eq!(copy_directory(&args(&src.join("a-copy"))).unwrap_err().code, 2);
        assert_eq!(copy_directory(&CopyDirectory { source: s(&d.join("none")), target: s(&d.join("y")), output: Output::Text }).unwrap_err().code, 1);
        for p in [src.join("sub"), to.join("sub"), into.join("src/sub")] {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    // tests: create token
    #[test]
    fn create_token_prints_or_writes_n_random_bytes_as_hex_or_base64() {
        // the encodings (RFC 4648 §10)
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(hex(&[0, 15, 255]), "000fff");
        assert_eq!(base64url(&[0xfb, 0xff]), "-_8");
        assert_eq!(base64url(b"f"), "Zg");
        let args = |n: u32, f: TokenFormat, file: &str| CreateToken { bytes: n, format: f, output_file: file.into(), output: Output::Text };
        let a = create_token(&args(32, TokenFormat::Hex, "")).unwrap();
        assert!(a.line.len() == 64 && a.line.bytes().all(|b| b.is_ascii_hexdigit()), "{}", a.line);
        let b = create_token(&args(32, TokenFormat::Hex, "")).unwrap();
        assert_ne!(a.line, b.line, "two tokens differ");
        assert_eq!(create_token(&args(16, TokenFormat::Base64, "")).unwrap().line.len(), 24);
        // into a file: mode 0600, a newline at its end
        let d = scratch("token");
        let f = d.join("keys/secret");
        std::fs::create_dir_all(d.join("keys")).unwrap();
        std::fs::write(&f, "old").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
        let done = create_token(&args(24, TokenFormat::Hex, &s(&f))).unwrap();
        assert!(!done.line.contains(&std::fs::read_to_string(&f).unwrap().trim().to_string()), "the token is not printed");
        assert_eq!(std::fs::read_to_string(&f).unwrap().len(), 49);
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        // the call: 0 bytes, too many
        assert_eq!(create_token(&args(0, TokenFormat::Hex, "")).unwrap_err().code, 2);
        assert_eq!(create_token(&args(4097, TokenFormat::Hex, "")).unwrap_err().code, 2);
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
