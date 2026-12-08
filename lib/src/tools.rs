//! THE VALUE, DIRECTORY, DATE, EDIT, LINK AND PROCESS VERBS — what an
//! example or a scenario did with `sed`, `cut`, `awk`, `head -1`, `jq -r`,
//! `python3 -c 'json…'`, `ls`, `find`, `sha256sum`, `date`, `chmod`, `touch`,
//! `truncate`, `dd`, `mktemp`, `ln`, `setsid … &`, `kill` and `ps` loops
//! (user-ruled 2026-12-06: a demo, an example and a test contain only aoex
//! commands).
//!
//! ```text
//! aoex util show field      --file F|- (--path P | --matches RE | --line N | --column N [--separator S] | --chars A-B) [--all] [--default V]
//! aoex util show directory  --directory D [--recursive] [--kind file|directory|link|any] [--name GLOB] [--count] [--absolute]
//! aoex util show checksum   (--file F|- | --directory D)
//! aoex util show date       [--offset SPAN] [--format FMT] [--utc]
//! aoex util edit file       --file F|- (--replace RE --with T [--first]… | --delete-line N | --delete-matches RE | --at-byte N --text T) [--output-file G|-] [--allow-unchanged]
//! aoex util change file     --file F… --file-mode M
//! aoex util create file     --file F [--bytes N[KiB|MiB|GiB|KB|MB|GB]] [--content zero|random|sparse] [--file-mode M] [--temporary]
//! aoex util create link     --source S --target L [--hard] [--replace]
//! aoex util start process   --pid-file F (--seconds N | -- aoex …) [--log-file L] [--directory D]
//! aoex util stop process    (--pid-file F | --pid N) [--signal TERM|INT|KILL|HUP] [--group] [--timeout T] [--force]
//! aoex util check process   (--pid-file F | --pid N) [--running true|false]
//! ```
//!
//! The exit codes are the file verbs' (crate::verbs): 0 done / the check
//! holds, 1 not done / it does not hold, 2 the call itself is wrong. A verb
//! that prints a VALUE (`show …`, a temporary name) prints the value alone.

use crate::verbs::{differs, failed, make_parent, mode_bits, set_mode, sha256_hex, span, usage, Done, Fail, Output, Res};
use serde_json::json;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The text of `--file`: a file, or `-` = what is piped in.
fn read_input(file: &str) -> Result<Vec<u8>, Fail> {
    if file == "-" {
        let mut b = Vec::new();
        std::io::stdin().read_to_end(&mut b).map_err(|e| failed(format!("read stdin: {e}")))?;
        Ok(b)
    } else {
        std::fs::read(file).map_err(|e| failed(format!("read {file}: {e}")))
    }
}

fn shown(file: &str) -> &str {
    if file == "-" {
        "<stdin>"
    } else {
        file
    }
}

/// Print values (a `show` verb's whole output) — the exit code. A failure
/// goes to stderr as `<command> failed: …` (exit 1) or `<command>: …` (2).
pub fn print_values(command: &str, r: Result<Vec<String>, Fail>) -> i32 {
    match r {
        Ok(values) => {
            let mut out = std::io::stdout().lock();
            for v in values {
                // (a reader that closed the pipe has what it wanted)
                if writeln!(out, "{v}").is_err() {
                    break;
                }
            }
            let _ = out.flush();
            0
        }
        Err(f) => {
            if f.code == 2 {
                eprintln!("{command}: {}", f.message);
            } else {
                eprintln!("{command} failed: {}", f.message);
            }
            f.code
        }
    }
}

/// The N-th of `len` items as it is typed: 1 = the first, -1 = the last.
fn nth(n: i64, len: usize) -> Option<usize> {
    match n {
        n if n > 0 && (n as usize) <= len => Some(n as usize - 1),
        n if n < 0 && (n.unsigned_abs() as usize) <= len => Some(len - n.unsigned_abs() as usize),
        _ => None,
    }
}

// ───────────────────────────── show field ─────────────────────────────

#[derive(clap::Args)]
pub struct ShowField {
    /// The text to read: a file, or `-` = what is piped in.
    #[arg(long, value_name = "FILE", value_hint = clap::ValueHint::AnyPath)]
    pub file: String,
    /// The value at this path of a JSON document (`a.b.0.c`, as `aoex
    /// util assert` walks it): a text unquoted, anything else as JSON.
    /// Empty = the text is read as lines.
    #[arg(long, value_name = "PATH", default_value = "")]
    pub path: String,
    /// Of a line that matches this regular expression: what its first
    /// group `(…)` caught, without a group the match itself. Empty = not
    /// used.
    #[arg(long, value_name = "MATCHES", default_value = "")]
    pub matches: String,
    /// Only this line of the text: 1 = the first, -1 = the last. Empty =
    /// every line is looked at, the first that has a value gives it.
    #[arg(long, value_name = "LINE", allow_negative_numbers = true)]
    pub line: Option<i64>,
    /// This field of the line: 1 = the first, -1 = the last. Empty = the
    /// line itself.
    #[arg(long, value_name = "COLUMN", allow_negative_numbers = true)]
    pub column: Option<i64>,
    /// What parts the fields of --column: this text, as it is typed (`,`,
    /// `:`, `"`); empty = blanks, any number of them.
    #[arg(long, value_name = "SEPARATOR", default_value = "")]
    pub separator: String,
    /// These characters of the value: `1-16`, `3` (one), `5-` (to the
    /// end). Empty = all of it.
    #[arg(long, value_name = "CHARS", default_value = "")]
    pub chars: String,
    /// true = the value of every line that has one, one a line (a JSON
    /// list: its elements); false = the first alone.
    #[arg(long, value_name = "ALL", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub all: bool,
    /// What is printed where no value is found (exit 0); empty = finding
    /// none is a failure (exit 1).
    #[arg(long, value_name = "DEFAULT", allow_hyphen_values = true)]
    pub default: Option<String>,
}

/// `A-B`, `A`, `A-`: the first and the last character (1-based, the last
/// open).
fn char_range(v: &str) -> Result<Option<(usize, Option<usize>)>, Fail> {
    let t = v.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let bad = || usage(format!("--chars {v}: not a range of characters (1-16, 3, 5-)"));
    let (a, b) = match t.split_once('-') {
        Some((a, "")) => (a, None),
        Some((a, b)) => (a, Some(b.parse::<usize>().map_err(|_| bad())?)),
        None => (t, Some(t.parse::<usize>().map_err(|_| bad())?)),
    };
    let a = a.parse::<usize>().map_err(|_| bad())?;
    if a == 0 || b.is_some_and(|b| b < a) {
        return Err(bad());
    }
    Ok(Some((a, b)))
}

/// The values `show field` finds in `text`.
pub fn fields(a: &ShowField, text: &str) -> Result<Vec<String>, Fail> {
    let name = shown(&a.file);
    let chars = char_range(&a.chars)?;
    let re = if a.matches.is_empty() {
        None
    } else {
        Some(regex::Regex::new(&a.matches).map_err(|e| usage(format!("--matches {}: not a regular expression: {e}", a.matches)))?)
    };
    let cut = |v: &str| -> Option<String> {
        match chars {
            None => Some(v.to_string()),
            Some((from, to)) => {
                let s: String = v.chars().skip(from - 1).take(to.map_or(usize::MAX, |t| t + 1 - from)).collect();
                (!s.is_empty() || v.chars().count() >= from).then_some(s)
            }
        }
    };
    if !a.path.is_empty() {
        if re.is_some() || a.line.is_some() || a.column.is_some() {
            return Err(usage("--path reads a JSON document: --matches, --line and --column read lines"));
        }
        let doc: serde_json::Value = serde_json::from_str(text).map_err(|e| failed(format!("{name}: not JSON: {e}")))?;
        let found = crate::lookup(&doc, &a.path).ok_or_else(|| failed(format!("{name}: no value at `{}`", a.path)))?;
        let values: Vec<String> = match found {
            serde_json::Value::Array(items) if a.all => items.iter().map(crate::as_text).collect(),
            v => vec![crate::as_text(v)],
        };
        return Ok(values.iter().filter_map(|v| cut(v)).collect());
    }
    if re.is_none() && a.line.is_none() && a.column.is_none() && chars.is_none() {
        return Err(usage("no value named — --path (JSON), or --matches, --line, --column, --chars (lines)"));
    }
    let lines: Vec<&str> = text.lines().collect();
    let looked: Vec<&str> = match a.line {
        None => lines,
        Some(n) => match nth(n, lines.len()) {
            Some(i) => vec![lines[i]],
            None => return Err(failed(format!("{name}: no line {n} (it has {} line(s))", lines.len()))),
        },
    };
    let value = |line: &str| -> Option<String> {
        let mut v = line.to_string();
        if let Some(r) = &re {
            let c = r.captures(&v)?;
            v = c.get(1).or_else(|| c.get(0))?.as_str().to_string();
        }
        if let Some(n) = a.column {
            let parts: Vec<&str> = if a.separator.is_empty() { v.split_whitespace().collect() } else { v.split(a.separator.as_str()).collect() };
            v = parts[nth(n, parts.len())?].to_string();
        }
        cut(&v)
    };
    let mut values: Vec<String> = looked.iter().filter_map(|l| value(l)).collect();
    if !a.all {
        values.truncate(1);
    }
    if values.is_empty() {
        let what = match (&re, a.column) {
            (Some(r), _) => format!("no line matches `{}`", r.as_str()),
            (None, Some(n)) => format!("no line has a field {n}"),
            _ => "no value".to_string(),
        };
        return Err(failed(format!("{name}: {what} (in {} line(s))", looked.len())));
    }
    Ok(values)
}

pub fn show_field(a: &ShowField) -> Result<Vec<String>, Fail> {
    if a.file.is_empty() {
        return Err(usage("--file is needed: the text to read (`-` = what is piped in)"));
    }
    // (a bad call is told before anything is read)
    char_range(&a.chars)?;
    let found = read_input(&a.file).and_then(|raw| fields(a, &String::from_utf8_lossy(&raw)));
    match (found, &a.default) {
        (Err(f), Some(d)) if f.code == 1 => Ok(vec![d.clone()]),
        (r, _) => r,
    }
}

// ─────────────────────────── show directory ───────────────────────────

/// What an entry is — a link is a link, never what it points to.
#[derive(clap::ValueEnum, Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntryKind {
    /// every entry
    Any,
    /// regular files
    File,
    /// directories
    Directory,
    /// symbolic links
    Link,
}

#[derive(clap::Args)]
pub struct ShowDirectory {
    /// The directory to list.
    #[arg(long, value_name = "DIRECTORY", value_hint = clap::ValueHint::AnyPath)]
    pub directory: String,
    /// true = with everything below it, each entry by its path from the
    /// directory; false = its own entries.
    #[arg(long, value_name = "RECURSIVE", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub recursive: bool,
    /// Only entries of this kind: file, directory, link; any = all.
    #[arg(long, value_enum, value_name = "ENTRY_KIND", default_value = "any")]
    pub kind: EntryKind,
    /// Only entries whose name fits this pattern (`*.json`, `run-?.log`:
    /// `*` any text, `?` one character). Empty = every name.
    #[arg(long, value_name = "NAME", default_value = "")]
    pub name: String,
    /// true = print how many entries there are, not their names.
    #[arg(long, value_name = "COUNT", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub count: bool,
    /// true = every entry with the directory in front (a path to use as
    /// it is); false = from the directory.
    #[arg(long, value_name = "ABSOLUTE", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub absolute: bool,
}

/// Does `name` fit `pattern` (`*` any text, `?` one character)?
pub fn glob(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) = (pattern.chars().collect(), name.chars().collect());
    let (mut i, mut j, mut star, mut mark) = (0, 0, None, 0);
    while j < n.len() {
        if i < p.len() && (p[i] == '?' || p[i] == n[j]) {
            i += 1;
            j += 1;
        } else if i < p.len() && p[i] == '*' {
            star = Some(i);
            mark = j;
            i += 1;
        } else if let Some(s) = star {
            i = s + 1;
            mark += 1;
            j = mark;
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == '*')
}

/// The entries below `dir` (not `dir` itself), each as its path from
/// `dir` with its metadata (a link's own), in name order.
pub fn entries(dir: &Path, recursive: bool) -> std::io::Result<Vec<(String, std::fs::Metadata)>> {
    fn walk(dir: &Path, prefix: &str, recursive: bool, out: &mut Vec<(String, std::fs::Metadata)>) -> std::io::Result<()> {
        let mut names: Vec<std::ffi::OsString> = std::fs::read_dir(dir)?.map(|e| e.map(|e| e.file_name())).collect::<Result<_, _>>()?;
        names.sort();
        for n in names {
            let path = dir.join(&n);
            let md = std::fs::symlink_metadata(&path)?;
            let rel = format!("{prefix}{}", n.to_string_lossy());
            let down = recursive && md.is_dir();
            out.push((rel.clone(), md));
            if down {
                walk(&path, &format!("{rel}/"), recursive, out)?;
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, "", recursive, &mut out)?;
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

pub fn show_directory(a: &ShowDirectory) -> Result<Vec<String>, Fail> {
    if a.directory.is_empty() {
        return Err(usage("--directory is needed: the directory to list"));
    }
    let dir = Path::new(&a.directory);
    if !dir.is_dir() {
        return Err(failed(format!("{}: no such directory", a.directory)));
    }
    let all = entries(dir, a.recursive).map_err(|e| failed(format!("read {}: {e}", a.directory)))?;
    let front = a.directory.trim_end_matches('/');
    let names: Vec<String> = all
        .into_iter()
        .filter(|(_, md)| match a.kind {
            EntryKind::Any => true,
            EntryKind::File => md.is_file(),
            EntryKind::Directory => md.is_dir(),
            EntryKind::Link => md.file_type().is_symlink(),
        })
        .filter(|(rel, _)| a.name.is_empty() || glob(&a.name, rel.rsplit('/').next().unwrap_or(rel)))
        .map(|(rel, _)| if a.absolute { format!("{front}/{rel}") } else { rel })
        .collect();
    Ok(if a.count { vec![names.len().to_string()] } else { names })
}

// ───────────────────────────── show checksum ──────────────────────────

#[derive(clap::Args)]
pub struct ShowChecksum {
    /// The file whose SHA-256 is printed; `-` = what is piped in. Empty =
    /// --directory is named.
    #[arg(long, value_name = "FILE", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub file: String,
    /// A directory tree: ONE SHA-256 over every regular file's path and
    /// content and every link's target below it, in name order — two
    /// trees with the same files have the same. Empty = --file is named.
    #[arg(long, value_name = "DIRECTORY", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub directory: String,
}

/// One digest over a tree: a line `<kind> <digest>  <path>` for every
/// regular file (its content's SHA-256) and every link (its target's), in
/// name order — the SHA-256 of those lines.
pub fn tree_checksum(dir: &Path) -> std::io::Result<String> {
    let mut list = String::new();
    for (rel, md) in entries(dir, true)? {
        let path = dir.join(&rel);
        if md.file_type().is_symlink() {
            let target = std::fs::read_link(&path)?;
            list.push_str(&format!("link {}  {rel}\n", sha256_hex(target.to_string_lossy().as_bytes())));
        } else if md.is_file() {
            list.push_str(&format!("file {}  {rel}\n", file_checksum(&path)?));
        }
    }
    Ok(sha256_hex(list.as_bytes()))
}

fn file_checksum(path: &Path) -> std::io::Result<String> {
    use sha2::Digest;
    let mut f = std::fs::File::open(path)?;
    let mut h = sha2::Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub fn show_checksum(a: &ShowChecksum) -> Result<Vec<String>, Fail> {
    match (a.file.is_empty(), a.directory.is_empty()) {
        (true, true) | (false, false) => Err(usage("name exactly one: --file (one file) or --directory (a tree)")),
        (false, true) if a.file == "-" => Ok(vec![sha256_hex(&read_input("-")?)]),
        (false, true) => {
            if Path::new(&a.file).is_dir() {
                return Err(usage(format!("{} is a directory: --directory gives a tree's checksum", a.file)));
            }
            Ok(vec![file_checksum(Path::new(&a.file)).map_err(|e| failed(format!("read {}: {e}", a.file)))?])
        }
        (true, false) => {
            let dir = Path::new(&a.directory);
            if !dir.is_dir() {
                return Err(failed(format!("{}: no such directory", a.directory)));
            }
            Ok(vec![tree_checksum(dir).map_err(|e| failed(format!("read {}: {e}", a.directory)))?])
        }
    }
}

// ────────────────────────────── show date ─────────────────────────────

#[derive(clap::Args)]
pub struct ShowDate {
    /// The time shown is now plus this span: `1d` (tomorrow), `-5m`,
    /// `2h`, `-90s`. Empty = now.
    #[arg(long, value_name = "OFFSET", default_value = "", allow_hyphen_values = true)]
    pub offset: String,
    /// How it is written, as `date +FORMAT`: `%F` (2026-12-08), `%T`,
    /// `%Y%m%d%H%M%S`, `%s` (seconds since 1970), `%3N` (milliseconds),
    /// `%N` (nanoseconds). Empty = `%Y-%m-%dT%H:%M:%S%z`, with --utc
    /// `%Y-%m-%dT%H:%M:%SZ`.
    #[arg(long, value_name = "DATE_FORMAT", default_value = "", allow_hyphen_values = true)]
    pub format: String,
    /// true = in UTC; false = in the system's time zone.
    #[arg(long, value_name = "UTC", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub utc: bool,
}

/// A span with a sign in front: `1d`, `+2h`, `-5m` — in seconds.
pub fn signed_span(v: &str) -> Result<f64, Fail> {
    let t = v.trim();
    if t.is_empty() {
        return Ok(0.0);
    }
    let (sign, rest) = match t.strip_prefix('-') {
        Some(r) => (-1.0, r),
        None => (1.0, t.strip_prefix('+').unwrap_or(t)),
    };
    Ok(sign * span("offset", rest)?.as_secs_f64())
}

/// `at` written as `format` says (`date`'s `%N`, `%3N` taken too).
pub fn format_date(at: chrono::DateTime<chrono::Utc>, format: &str, utc: bool) -> Result<String, Fail> {
    use chrono::format::{Item, StrftimeItems};
    let format = match (format.trim().is_empty(), utc) {
        (false, _) => format.to_string(),
        (true, true) => "%Y-%m-%dT%H:%M:%SZ".to_string(),
        (true, false) => "%Y-%m-%dT%H:%M:%S%z".to_string(),
    };
    // date's nanoseconds are %N, chrono's %f
    let format = format.replace("%3N", "%3f").replace("%6N", "%6f").replace("%9N", "%f").replace("%N", "%f");
    let items: Vec<Item> = StrftimeItems::new(&format).collect();
    if items.iter().any(|i| matches!(i, Item::Error)) {
        return Err(usage(format!("--format {format}: not a date format (%F, %T, %Y-%m-%d, %s, %3N)")));
    }
    Ok(if utc {
        at.format_with_items(items.iter()).to_string()
    } else {
        at.with_timezone(&chrono::Local).format_with_items(items.iter()).to_string()
    })
}

pub fn show_date(a: &ShowDate) -> Result<Vec<String>, Fail> {
    let offset = signed_span(&a.offset)?;
    let at = chrono::Utc::now() + chrono::Duration::milliseconds((offset * 1000.0) as i64);
    Ok(vec![format_date(at, &a.format, a.utc)?])
}

// ────────────────────────────── edit file ─────────────────────────────

#[derive(clap::Args)]
pub struct EditFile {
    /// The file to change; `-` = what is piped in (then --output-file
    /// says where the result goes).
    #[arg(long, value_name = "FILE", value_hint = clap::ValueHint::AnyPath)]
    pub file: String,
    /// Replace what matches this regular expression, in every line,
    /// every match (--first: a line's first) — by the --with that goes
    /// with it. The flag again, with its --with, for another replacement;
    /// they are applied in the order given. Empty = not used.
    #[arg(long, value_name = "REPLACE", allow_hyphen_values = true)]
    pub replace: Vec<String>,
    /// What a match of --replace becomes: a text; `$1`, `${name}` = what
    /// a group of the expression caught, `$$` = a dollar sign. Empty =
    /// the match is removed.
    #[arg(long = "with", value_name = "WITH", allow_hyphen_values = true)]
    pub with_text: Vec<String>,
    /// true = only the first match of a line is replaced; false, empty =
    /// every match.
    #[arg(long, value_name = "FIRST", default_value = "", num_args = 0..=1, default_missing_value = "true")]
    pub first: String,
    /// Delete this line: 1 = the first, -1 = the last. Empty = not used.
    #[arg(long = "delete-line", value_name = "DELETE_LINE", default_value = "", allow_hyphen_values = true)]
    pub delete_line: String,
    /// Delete every line that matches this regular expression. Empty =
    /// not used.
    #[arg(long = "delete-matches", value_name = "DELETE_MATCHES", default_value = "", allow_hyphen_values = true)]
    pub delete_matches: String,
    /// Overwrite the file's bytes from this offset (0 = its first byte)
    /// with --text, byte for byte, nothing added; the file grows where the
    /// text reaches past its end. Empty = not used.
    #[arg(long = "at-byte", value_name = "AT_BYTE", default_value = "")]
    pub at_byte: String,
    /// The text --at-byte writes.
    #[arg(long, value_name = "FILE_TEXT", default_value = "", allow_hyphen_values = true)]
    pub text: String,
    /// Write the result into this file and leave --file as it is (a
    /// template filled in); `-` = print it. Empty = --file itself is
    /// changed.
    #[arg(long = "output-file", value_name = "OUTPUT_FILE", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub output_file: String,
    /// true = an edit that changes nothing is no failure. false, empty =
    /// a file changed in place must change (exit 1 where no line matched);
    /// with --output-file the result is written either way.
    #[arg(long = "allow-unchanged", value_name = "ALLOW_UNCHANGED", default_value = "", num_args = 0..=1, default_missing_value = "true")]
    pub allow_unchanged: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

/// A switch as a card passes it: empty = false.
fn switch(flag: &str, v: &str) -> Result<bool, Fail> {
    match v.trim() {
        "" | "false" => Ok(false),
        "true" => Ok(true),
        other => Err(usage(format!("--{flag} {other}: true or false"))),
    }
}

/// What an edit made of a text: the new content, how many lines it
/// changed or deleted.
pub struct Edited {
    pub content: Vec<u8>,
    pub changed: usize,
    pub what: String,
}

/// The edit itself, on the bytes read.
pub fn edit(a: &EditFile, raw: &[u8]) -> Result<Edited, Fail> {
    let pairs: Vec<(&String, &String)> = {
        if a.replace.len() != a.with_text.len() {
            return Err(usage(format!("{} --replace but {} --with: every --replace has its --with (`--with \"\"` removes the match)", a.replace.len(), a.with_text.len())));
        }
        a.replace.iter().zip(a.with_text.iter()).filter(|(r, _)| !r.is_empty()).collect()
    };
    let first = switch("first", &a.first)?;
    let modes = [!pairs.is_empty(), !a.delete_line.trim().is_empty(), !a.delete_matches.is_empty(), !a.at_byte.trim().is_empty()];
    if modes.iter().filter(|m| **m).count() != 1 {
        return Err(usage("name exactly one edit: --replace with --with, --delete-line, --delete-matches, or --at-byte with --text"));
    }
    if modes[3] {
        let at: usize = a.at_byte.trim().parse().map_err(|_| usage(format!("--at-byte {}: not a number of bytes", a.at_byte)))?;
        if a.text.is_empty() {
            return Err(usage("--at-byte needs --text: the bytes to write there"));
        }
        let mut content = raw.to_vec();
        let end = at + a.text.len();
        if content.len() < end {
            content.resize(end, 0);
        }
        let changed = usize::from(&content[at..end] != a.text.as_bytes() || raw.len() < end);
        content[at..end].copy_from_slice(a.text.as_bytes());
        return Ok(Edited { content, changed, what: format!("{} byte(s) written at byte {at}", a.text.len()) });
    }
    let text = std::str::from_utf8(raw).map_err(|_| failed("it is no text (not UTF-8): lines cannot be edited — bytes: --at-byte"))?;
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let regex = |flag: &str, v: &str| regex::Regex::new(v).map_err(|e| usage(format!("--{flag} {v}: not a regular expression: {e}")));
    let mut out = String::with_capacity(text.len());
    let mut changed = 0;
    let what;
    if modes[0] {
        let res: Vec<(regex::Regex, &str)> = pairs.iter().map(|(r, w)| Ok((regex("replace", r)?, w.as_str()))).collect::<Result<_, Fail>>()?;
        for l in &lines {
            let (body, end) = match l.strip_suffix('\n') {
                Some(b) => (b, "\n"),
                None => (*l, ""),
            };
            let mut cur = body.to_string();
            for (re, with) in &res {
                cur = if first { re.replace(&cur, *with).into_owned() } else { re.replace_all(&cur, *with).into_owned() };
            }
            if cur != body {
                changed += 1;
            }
            out.push_str(&cur);
            out.push_str(end);
        }
        what = format!("{changed} line(s) changed");
    } else if modes[1] {
        let n: i64 = a.delete_line.trim().parse().map_err(|_| usage(format!("--delete-line {}: not a line number (1 = the first, -1 = the last)", a.delete_line)))?;
        let at = nth(n, lines.len());
        for (i, l) in lines.iter().enumerate() {
            if Some(i) == at {
                changed += 1;
            } else {
                out.push_str(l);
            }
        }
        what = format!("{changed} line(s) deleted");
    } else {
        let re = regex("delete-matches", &a.delete_matches)?;
        for l in &lines {
            if re.is_match(l.strip_suffix('\n').unwrap_or(l)) {
                changed += 1;
            } else {
                out.push_str(l);
            }
        }
        what = format!("{changed} line(s) deleted");
    }
    Ok(Edited { content: out.into_bytes(), changed, what })
}

/// `edit file` — its exit code (it prints the result itself with
/// `--output-file -`).
pub fn edit_file(a: &EditFile) -> i32 {
    let to_stdout = a.output_file == "-";
    let run = || -> Res {
        if a.file.is_empty() {
            return Err(usage("--file is needed: the file to change (`-` = what is piped in)"));
        }
        if a.file == "-" && a.output_file.is_empty() {
            return Err(usage("--file - needs --output-file: where the result goes (`-` = print it)"));
        }
        let allow = switch("allow-unchanged", &a.allow_unchanged)?;
        // (a wrong call is told before the file is read)
        let probe = edit(a, b"");
        if let Err(f) = &probe {
            if f.code == 2 {
                return Err(probe.err().unwrap());
            }
        }
        let raw = read_input(&a.file)?;
        let name = shown(&a.file);
        let e = edit(a, &raw).map_err(|f| Fail { message: format!("{name}: {}", f.message), ..f })?;
        let in_place = a.output_file.is_empty();
        if in_place && e.changed == 0 && !allow {
            return Err(differs(format!("{name}: nothing to change — {} (--allow-unchanged true accepts that)", e.what), json!({"file": a.file, "changed": 0})));
        }
        let j = json!({"ok": true, "file": a.file, "changed": e.changed, "bytes": e.content.len(), "output_file": a.output_file});
        if to_stdout {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(&e.content).and_then(|()| out.flush());
            return Ok(Done { line: String::new(), json: j });
        }
        let target = if in_place { a.file.as_str() } else { a.output_file.as_str() };
        if in_place && e.changed == 0 {
            return Ok(Done { line: format!("{name}: unchanged — {}", e.what), json: j });
        }
        let path = Path::new(target);
        make_parent(path)?;
        // (a file changed in place keeps its mode: it is written, not replaced)
        std::fs::write(path, &e.content).map_err(|err| failed(format!("write {target}: {err}")))?;
        let line = if in_place { format!("{name}: {}", e.what) } else { format!("{name}: {}, written to {target}", e.what) };
        Ok(Done { line, json: j })
    };
    match run() {
        // (the result is the output: no line with it)
        Ok(_) if to_stdout => 0,
        r => crate::verbs::finish("edit file", a.output, r),
    }
}

// ───────────────────────────── change file ────────────────────────────

#[derive(clap::Args)]
pub struct ChangeFile {
    /// The file (or directory) to change; the flag again for another.
    #[arg(long, value_name = "FILE", value_hint = clap::ValueHint::AnyPath)]
    pub file: Vec<String>,
    /// Its permission bits after the change (600, 0755).
    #[arg(long = "file-mode", value_name = "FILE_MODE", default_value = "")]
    pub file_mode: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

pub fn change_file(a: &ChangeFile) -> Res {
    let files: Vec<&String> = a.file.iter().filter(|f| !f.is_empty()).collect();
    if files.is_empty() {
        return Err(usage("--file is needed: the file to change"));
    }
    let Some(mode) = mode_bits(&a.file_mode)? else {
        return Err(usage("--file-mode is needed: the permission bits to set (600, 0755)"));
    };
    for f in &files {
        set_mode(Path::new(f.as_str()), mode).map_err(|e| failed(format!("set the mode of {f}: {e}")))?;
    }
    let names = files.iter().map(|f| f.as_str()).collect::<Vec<_>>().join(", ");
    Ok(Done { line: format!("{names}: mode {mode:04o}"), json: json!({"files": files, "file_mode": format!("{mode:04o}")}) })
}

// ───────────────────────────── create file ────────────────────────────

/// What a file made with `--bytes` holds.
#[derive(clap::ValueEnum, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Content {
    /// zero bytes, written
    Zero,
    /// random bytes
    Random,
    /// a hole: the size without the blocks
    Sparse,
}

#[derive(clap::Args)]
pub struct CreateFile {
    /// The file to make; the directories above it are made. With
    /// --temporary: the beginning of its name (empty: `ao-` in the
    /// system's temporary directory).
    #[arg(long, value_name = "FILE", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub file: String,
    /// Its size: a number of bytes, or a number with its unit — KiB, MiB,
    /// GiB (1024s), KB, MB, GB (1000s). The file is made new at that
    /// size. Empty = an empty file where none is; one that is there keeps
    /// its content and only gets the time of now.
    #[arg(long, value_name = "BYTES", default_value = "")]
    pub bytes: String,
    /// What --bytes fills it with: zero, random, sparse (a hole).
    #[arg(long, value_enum, value_name = "CONTENT", default_value = "zero")]
    pub content: Content,
    /// Its mode (644, 0600); empty = as the account's umask gives it (a
    /// temporary file: 0600).
    #[arg(long = "file-mode", value_name = "FILE_MODE", default_value = "")]
    pub file_mode: String,
    /// true = a new file with a name of its own, beginning with --file;
    /// its path is what is printed.
    #[arg(long, value_name = "TEMPORARY", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub temporary: bool,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

/// A size as it is typed: `4096`, `16MiB`, `1GiB`, `5MB`.
pub fn size_bytes(v: &str) -> Result<Option<u64>, Fail> {
    let t = v.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let bad = || usage(format!("--bytes {v}: not a size (4096, 16MiB, 1GiB, 5MB)"));
    let at = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
    let per: u64 = match t[at..].trim() {
        "" => 1,
        "KiB" => 1 << 10,
        "MiB" => 1 << 20,
        "GiB" => 1 << 30,
        "KB" => 1000,
        "MB" => 1_000_000,
        "GB" => 1_000_000_000,
        _ => return Err(bad()),
    };
    t[..at].parse::<u64>().ok().and_then(|n| n.checked_mul(per)).map(Some).ok_or_else(bad)
}

/// A name nobody has: `prefix` and 12 random hex digits.
pub fn temporary_name(prefix: &str) -> Result<PathBuf, Fail> {
    let prefix = if prefix.is_empty() { std::env::temp_dir().join("ao-").to_string_lossy().into_owned() } else { prefix.to_string() };
    let r = crate::verbs::random_bytes(6).map_err(|e| failed(format!("read the random source: {e}")))?;
    Ok(PathBuf::from(format!("{prefix}{}", crate::verbs::hex(&r))))
}

pub fn create_file(a: &CreateFile) -> Res {
    use std::os::unix::fs::OpenOptionsExt;
    let size = size_bytes(&a.bytes)?;
    let mode = mode_bits(&a.file_mode)?;
    if a.file.is_empty() && !a.temporary {
        return Err(usage("--file is needed: the file to make"));
    }
    let path = if a.temporary { temporary_name(&a.file)? } else { PathBuf::from(&a.file) };
    let name = path.display().to_string();
    make_parent(&path)?;
    if path.is_dir() {
        return Err(usage(format!("{name} is a directory")));
    }
    let was = path.exists();
    let mut open = std::fs::OpenOptions::new();
    open.write(true);
    if a.temporary {
        open.create_new(true).mode(0o600);
    } else {
        open.create(true).truncate(size.is_some());
    }
    let mut f = open.open(&path).map_err(|e| failed(format!("create {name}: {e}")))?;
    let io = |e: std::io::Error| failed(format!("write {name}: {e}"));
    match (size, a.content) {
        (None, _) => {
            if was {
                f.set_modified(std::time::SystemTime::now()).map_err(io)?;
            }
        }
        (Some(n), Content::Sparse) => f.set_len(n).map_err(io)?,
        (Some(n), content) => {
            let mut random = match content {
                Content::Random => Some(std::fs::File::open("/dev/urandom").map_err(|e| failed(format!("read the random source: {e}")))?),
                _ => None,
            };
            let mut buf = vec![0u8; (1usize << 20).min(n.max(1) as usize)];
            let mut left = n;
            while left > 0 {
                let part = (buf.len() as u64).min(left) as usize;
                if let Some(r) = &mut random {
                    r.read_exact(&mut buf[..part]).map_err(io)?;
                }
                f.write_all(&buf[..part]).map_err(io)?;
                left -= part as u64;
            }
        }
    }
    drop(f);
    if let Some(m) = mode {
        set_mode(&path, m).map_err(|e| failed(format!("set the mode of {name}: {e}")))?;
    }
    let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let j = json!({"file": name, "bytes": bytes, "created": !was || size.is_some()});
    let line = if a.temporary {
        name
    } else {
        match (size, was) {
            (Some(n), _) => format!("created {name} ({n} byte(s))"),
            (None, true) => format!("{name}: already there, its time set to now"),
            (None, false) => format!("created {name} (empty)"),
        }
    };
    Ok(Done { line, json: j })
}

// ───────────────────────────── create link ────────────────────────────

#[derive(clap::Args)]
pub struct CreateLink {
    /// What the link points to, as it is typed (a relative path stays
    /// relative to the link's directory).
    #[arg(long, value_name = "SOURCE", value_hint = clap::ValueHint::AnyPath)]
    pub source: String,
    /// The link to make; the directories above it are made.
    #[arg(long, value_name = "TARGET", value_hint = clap::ValueHint::AnyPath)]
    pub target: String,
    /// true = a hard link (a second name of the same file); false = a
    /// symbolic link.
    #[arg(long, value_name = "HARD", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub hard: bool,
    /// true = a file or link that stands at --target is replaced (never a
    /// directory); false = it is an error.
    #[arg(long, value_name = "REPLACE_TARGET", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub replace: bool,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

pub fn create_link(a: &CreateLink) -> Res {
    if a.source.is_empty() || a.target.is_empty() {
        return Err(usage("--source and --target are needed: what the link points to and the link"));
    }
    let link = Path::new(&a.target);
    make_parent(link)?;
    if let Ok(md) = std::fs::symlink_metadata(link) {
        if md.is_dir() {
            return Err(failed(format!("{} is a directory: no link is made in its place", a.target)));
        }
        if !a.replace {
            return Err(failed(format!("{} is there already (--replace true replaces it)", a.target)));
        }
        std::fs::remove_file(link).map_err(|e| failed(format!("remove {}: {e}", a.target)))?;
    }
    let made = if a.hard { std::fs::hard_link(&a.source, link) } else { std::os::unix::fs::symlink(&a.source, link) };
    made.map_err(|e| failed(format!("link {} to {}: {e}", a.target, a.source)))?;
    let kind = if a.hard { "hard link" } else { "link" };
    Ok(Done { line: format!("created {kind} {} -> {}", a.target, a.source), json: json!({"source": a.source, "target": a.target, "hard": a.hard}) })
}

// ─────────────────────── start | stop | check process ──────────────────

/// How a process is: its state letter in /proc (R, S, Z …); `None` = no
/// such process.
fn state(pid: i32) -> Option<char> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // pid (comm) S …: the command may hold blanks and brackets
    stat.rsplit_once(')')?.1.trim_start().chars().next()
}

/// Does it run? A zombie (ended, not yet collected by its parent) and a
/// dead one do not.
pub fn runs(pid: i32) -> bool {
    state(pid).is_some_and(|s| s != 'Z' && s != 'X')
}

/// The PID a call names: `--pid`, or the first word of `--pid-file`.
/// `Ok(None)` = the pid file is not there or empty.
fn named_pid(pid: Option<i32>, pid_file: &str) -> Result<Option<i32>, Fail> {
    match (pid, pid_file.is_empty()) {
        (Some(_), false) | (None, true) => Err(usage("name exactly one: --pid-file or --pid")),
        (Some(p), true) if p > 1 => Ok(Some(p)),
        (Some(p), true) => Err(usage(format!("--pid {p}: not a process of yours"))),
        (None, false) => {
            let text = match std::fs::read_to_string(pid_file) {
                Ok(t) => t,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(failed(format!("read {pid_file}: {e}"))),
            };
            match text.split_whitespace().next() {
                None => Ok(None),
                Some(w) => match w.parse::<i32>() {
                    Ok(p) if p > 1 => Ok(Some(p)),
                    _ => Err(failed(format!("{pid_file}: `{w}` is no process id"))),
                },
            }
        }
    }
}

#[derive(clap::Args)]
pub struct StartProcess {
    /// The file its process id is written into (the directories above it
    /// are made) — what `stop process` and `check process` read.
    #[arg(long = "pid-file", value_name = "PID_FILE", value_hint = clap::ValueHint::AnyPath)]
    pub pid_file: String,
    /// Start a process that does nothing and ends by itself after this
    /// long (120, 90s, 5m) — a stand-in for a consumer that lives. Empty =
    /// the command after `--` is started.
    #[arg(long, value_name = "SECONDS", default_value = "")]
    pub seconds: String,
    /// Where the command's stdout and stderr go (added to the file);
    /// empty = nowhere.
    #[arg(long = "log-file", value_name = "LOG_FILE", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub log_file: String,
    /// The directory the command runs in; empty = this one.
    #[arg(long, value_name = "DIRECTORY", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub directory: String,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
    /// The command to start, as one value: an aoex command (`aoex <family>
    /// <command> …`), its words quoted as a shell quotes them; empty = the
    /// command follows `--`, word for word (a typed call).
    #[arg(long = "command-line", value_name = "COMMAND_LINE", default_value = "")]
    pub command_line: String,
    /// The command's words after `--` (the typed form of --command-line).
    #[arg(value_name = "COMMAND_WORDS", last = true, num_args = 0.., allow_hyphen_values = true, hide = true)]
    pub words: Vec<String>,
}

/// `start process`: the process in a process group of its own, detached
/// from this call (stdin closed, output into the log or nowhere). `aoex`
/// is the program the caller names (`$AO_AOEX`, else `aoex` on PATH).
pub fn start_process(a: &StartProcess, aoex: &str) -> Res {
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    if a.pid_file.is_empty() {
        return Err(usage("--pid-file is needed: the file the process id is written into"));
    }
    if !a.command_line.trim().is_empty() && !a.words.is_empty() {
        return Err(usage("the command is given twice: --command-line and after `--`"));
    }
    let words: Vec<String> = if a.words.is_empty() {
        shlex::split(&a.command_line).ok_or_else(|| usage(format!("--command-line {}: a quote is left open", a.command_line)))?
    } else {
        a.words.clone()
    };
    let pause = a.seconds.trim();
    let (program, args, shown): (String, Vec<String>, String) = match (pause.is_empty(), words.first()) {
        (true, None) | (false, Some(_)) => return Err(usage("name exactly one: --seconds (a process that only lives) or, after `--`, the aoex command to start")),
        (false, None) => {
            let d = span("seconds", pause)?;
            let me = std::env::current_exe().map_err(|e| failed(format!("find this program: {e}")))?;
            let s = format!("{}", d.as_secs_f64());
            (me.to_string_lossy().into_owned(), vec!["wait".into(), "--seconds".into(), s.clone(), "--output".into(), "json".into()], format!("a process that lives {s}s"))
        }
        (true, Some(first)) => {
            if Path::new(first).file_name().and_then(|n| n.to_str()) != Some("aoex") {
                return Err(usage(format!("`{first}` is no aoex command: start process starts `aoex <family> <command> …` only")));
            }
            let program = if first == "aoex" { aoex.to_string() } else { first.clone() };
            (program, words[1..].to_vec(), format!("`{}`", words.join(" ")))
        }
    };
    if let Some(old) = named_pid(None, &a.pid_file).ok().flatten() {
        if runs(old) {
            return Err(failed(format!("{}: the process it names runs already (pid {old}) — aoex util stop process first", a.pid_file)));
        }
    }
    let log = |what: &str| -> Result<Stdio, Fail> {
        if a.log_file.is_empty() {
            return Ok(Stdio::null());
        }
        let p = Path::new(&a.log_file);
        make_parent(p)?;
        std::fs::OpenOptions::new().create(true).append(true).open(p).map(Stdio::from).map_err(|e| failed(format!("open {} for {what}: {e}", a.log_file)))
    };
    let mut c = std::process::Command::new(&program);
    c.args(&args).stdin(Stdio::null()).stdout(log("stdout")?).stderr(log("stderr")?).process_group(0);
    if !a.directory.is_empty() {
        c.current_dir(&a.directory);
    }
    let mut child = c.spawn().map_err(|e| Fail { code: 2, message: format!("start {program}: {e}"), json: None })?;
    let pid = child.id();
    let pid_path = Path::new(&a.pid_file);
    make_parent(pid_path)?;
    std::fs::write(pid_path, format!("{pid}\n")).map_err(|e| failed(format!("write {}: {e}", a.pid_file)))?;
    // one that ends at once with an error never ran: say so
    std::thread::sleep(Duration::from_millis(100));
    if let Ok(Some(status)) = child.try_wait() {
        if !status.success() {
            let seen = if a.log_file.is_empty() { String::new() } else { format!(" — see {}", a.log_file) };
            return Err(failed(format!("{shown} ended at once ({status}){seen}")));
        }
    }
    Ok(Done { line: format!("started {shown}: pid {pid} in {}", a.pid_file), json: json!({"ok": true, "pid": pid, "pid_file": a.pid_file, "log_file": a.log_file}) })
}

#[derive(clap::Args)]
pub struct StopProcess {
    /// The file that holds the process id (written by `start process`,
    /// or by the daemon itself). One that is not there = nothing runs.
    #[arg(long = "pid-file", value_name = "PID_FILE", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub pid_file: String,
    /// The process id itself, instead of --pid-file.
    #[arg(long, value_name = "PID")]
    pub pid: Option<i32>,
    /// The signal it is sent: TERM, INT, HUP, KILL, QUIT, USR1, USR2.
    #[arg(long, value_name = "SIGNAL", default_value = "TERM")]
    pub signal: String,
    /// true = the signal goes to the whole process group it leads (what
    /// it started ends with it); false = to the process alone.
    #[arg(long, value_name = "GROUP", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub group: bool,
    /// The longest it waits for the process to be gone — 10s, 1m; a bare
    /// number = seconds.
    #[arg(long, value_name = "TIMEOUT", default_value = "10s")]
    pub timeout: String,
    /// true = one that still runs after --timeout is sent KILL; false =
    /// that is a failure (exit 1).
    #[arg(long, value_name = "FORCE", num_args = 0..=1, default_missing_value = "true", default_value_t = false, action = clap::ArgAction::Set)]
    pub force: bool,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

const SIGNALS: &[&str] = &["TERM", "INT", "HUP", "KILL", "QUIT", "USR1", "USR2"];

/// Send a signal (the system's `kill`): to the process, or to its group.
fn signal(pid: i32, name: &str, group: bool) -> Result<(), Fail> {
    let target = if group { format!("-{pid}") } else { pid.to_string() };
    let out = std::process::Command::new("kill")
        .args(["-s", name, "--", &target])
        .output()
        .map_err(|e| failed(format!("run kill: {e}")))?;
    // (one that ended meanwhile is what was wanted)
    if out.status.success() || !runs(pid) {
        Ok(())
    } else {
        Err(failed(format!("signal {name} to {target}: {}", String::from_utf8_lossy(&out.stderr).trim())))
    }
}

fn gone_within(pid: i32, timeout: Duration) -> bool {
    let start = Instant::now();
    loop {
        if !runs(pid) {
            return true;
        }
        if start.elapsed() >= timeout {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn stop_process(a: &StopProcess) -> Res {
    let sig = a.signal.trim().trim_start_matches("SIG").to_ascii_uppercase();
    let sig = if sig.is_empty() { "TERM".to_string() } else { sig };
    if !SIGNALS.contains(&sig.as_str()) {
        return Err(usage(format!("--signal {}: one of {}", a.signal, SIGNALS.join(", "))));
    }
    let timeout_text = if a.timeout.trim().is_empty() { "10s" } else { a.timeout.trim() };
    let timeout = span("timeout", timeout_text)?;
    let from = if a.pid_file.is_empty() { String::new() } else { format!(" ({})", a.pid_file) };
    let Some(pid) = named_pid(a.pid, &a.pid_file)? else {
        return Ok(Done { line: format!("{}: no process id there, nothing to stop", a.pid_file), json: json!({"ok": true, "stopped": false, "ran": false}) });
    };
    if !runs(pid) {
        return Ok(Done { line: format!("pid {pid}{from}: not running, nothing to stop"), json: json!({"ok": true, "pid": pid, "stopped": false, "ran": false}) });
    }
    let start = Instant::now();
    signal(pid, &sig, a.group)?;
    let mut forced = false;
    if !gone_within(pid, timeout) {
        if !a.force {
            return Err(differs(format!("pid {pid}{from}: still running {timeout_text} after {sig} (--force true sends KILL)"), json!({"pid": pid, "stopped": false, "ran": true})));
        }
        signal(pid, "KILL", a.group)?;
        forced = true;
        if !gone_within(pid, Duration::from_secs(5)) {
            return Err(differs(format!("pid {pid}{from}: still running after KILL"), json!({"pid": pid, "stopped": false, "ran": true})));
        }
    }
    let waited = start.elapsed().as_secs_f64();
    let how = if forced { format!("{sig}, then KILL") } else { sig };
    Ok(Done { line: format!("pid {pid}{from}: stopped ({how}), gone after {waited:.1}s"), json: json!({"ok": true, "pid": pid, "stopped": true, "ran": true, "forced": forced, "waited_seconds": waited}) })
}

#[derive(clap::Args)]
pub struct CheckProcess {
    /// The file that holds the process id.
    #[arg(long = "pid-file", value_name = "PID_FILE", default_value = "", value_hint = clap::ValueHint::AnyPath)]
    pub pid_file: String,
    /// The process id itself, instead of --pid-file.
    #[arg(long, value_name = "PID")]
    pub pid: Option<i32>,
    /// `true` = it must run; `false` = it must be gone (ended — a zombie
    /// its parent has not collected is gone —, or no pid file).
    #[arg(long, value_name = "RUNNING", num_args = 0..=1, default_missing_value = "true", action = clap::ArgAction::Set)]
    pub running: Option<bool>,
    /// text for a person, json for a program.
    #[arg(long, value_enum, value_name = "OUTPUT", default_value = "text")]
    pub output: Output,
}

pub fn check_process(a: &CheckProcess) -> Res {
    let want = a.running.unwrap_or(true);
    let pid = named_pid(a.pid, &a.pid_file)?;
    let is = pid.is_some_and(runs);
    let who = match pid {
        Some(p) if a.pid_file.is_empty() => format!("pid {p}"),
        Some(p) => format!("pid {p} ({})", a.pid_file),
        None => format!("{}: no process id there", a.pid_file),
    };
    let j = json!({"ok": true, "pid": pid, "running": is});
    match (want, is) {
        (true, true) => Ok(Done { line: format!("{who}: running, as expected"), json: j }),
        (false, false) => Ok(Done { line: format!("{who}: not running, as expected"), json: j }),
        (true, false) => Err(differs(format!("{who}: expected to run, but it does not"), j)),
        (false, true) => Err(differs(format!("{who}: expected to be gone, but it runs"), j)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("util-tools-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn s(p: &Path) -> String {
        p.to_str().unwrap().to_string()
    }

    fn field() -> ShowField {
        ShowField { file: "f".into(), path: String::new(), matches: String::new(), line: None, column: None, separator: String::new(), chars: String::new(), all: false, default: None }
    }

    #[test]
    fn show_field_takes_a_capture_a_line_a_column_characters_and_a_json_path() {
        let t = "lease  0123456789abcdef  ttl 60\nrun r-17 completed in 2s\nrun r-18 completed in 3s\n";
        // sed -n 's/.*: run \([^ ]*\) completed.*/\1/p': the first capture of the first line that matches
        assert_eq!(fields(&ShowField { matches: "run ([^ ]*) completed".into(), ..field() }, t).unwrap(), ["r-17"]);
        // no group: the match itself (grep -o); --all: every line's
        assert_eq!(fields(&ShowField { matches: "r-[0-9]+".into(), all: true, ..field() }, t).unwrap(), ["r-17", "r-18"]);
        // head -1, tail -1, sed -n 2p
        assert_eq!(fields(&ShowField { line: Some(1), ..field() }, t).unwrap(), ["lease  0123456789abcdef  ttl 60"]);
        assert_eq!(fields(&ShowField { line: Some(-1), ..field() }, t).unwrap(), ["run r-18 completed in 3s"]);
        // awk '{print $2}', awk '{print $NF}', cut -d' ' -f3 (cut keeps empty fields), cut -c1-8
        assert_eq!(fields(&ShowField { column: Some(2), ..field() }, t).unwrap(), ["0123456789abcdef"]);
        assert_eq!(fields(&ShowField { column: Some(-1), all: true, ..field() }, t).unwrap(), ["60", "2s", "3s"]);
        assert_eq!(fields(&ShowField { column: Some(3), separator: " ".into(), ..field() }, t).unwrap(), ["0123456789abcdef"]);
        assert_eq!(fields(&ShowField { column: Some(2), chars: "1-8".into(), ..field() }, t).unwrap(), ["01234567"]);
        assert_eq!(fields(&ShowField { line: Some(2), chars: "5-".into(), ..field() }, t).unwrap(), ["r-17 completed in 2s"]);
        // cut -d'"' -f4 on a JSON line
        assert_eq!(fields(&ShowField { column: Some(4), separator: "\"".into(), ..field() }, "{\"package_id\":\"p-1\"}\n").unwrap(), ["p-1"]);
        // a JSON path: a text unquoted, a number as it is, a list's elements with --all
        let j = r#"{"snapshot_id": "s1", "n": 3, "vms": ["a", "b"], "net.rx": {"bytes": 9}}"#;
        assert_eq!(fields(&ShowField { path: "snapshot_id".into(), ..field() }, j).unwrap(), ["s1"]);
        assert_eq!(fields(&ShowField { path: "n".into(), ..field() }, j).unwrap(), ["3"]);
        assert_eq!(fields(&ShowField { path: "vms".into(), all: true, ..field() }, j).unwrap(), ["a", "b"]);
        assert_eq!(fields(&ShowField { path: "vms.1".into(), ..field() }, j).unwrap(), ["b"]);
        // nothing found = 1; a wrong call = 2
        assert_eq!(fields(&ShowField { matches: "nope".into(), ..field() }, t).unwrap_err().code, 1);
        assert_eq!(fields(&ShowField { line: Some(9), ..field() }, t).unwrap_err().code, 1);
        assert_eq!(fields(&ShowField { column: Some(9), ..field() }, t).unwrap_err().code, 1);
        assert_eq!(fields(&ShowField { path: "none".into(), ..field() }, j).unwrap_err().code, 1);
        assert_eq!(fields(&field(), t).unwrap_err().code, 2);
        assert_eq!(fields(&ShowField { matches: "(".into(), ..field() }, t).unwrap_err().code, 2);
        assert_eq!(fields(&ShowField { chars: "0-3".into(), line: Some(1), ..field() }, t).unwrap_err().code, 2);
        assert_eq!(fields(&ShowField { path: "n".into(), line: Some(1), ..field() }, j).unwrap_err().code, 2);
        // --default: printed where nothing is found, never for a wrong call
        let d = scratch("field");
        let f = d.join("t");
        std::fs::write(&f, t).unwrap();
        assert_eq!(show_field(&ShowField { file: s(&f), matches: "nope".into(), default: Some("-".into()), ..field() }).unwrap(), ["-"]);
        assert_eq!(show_field(&ShowField { file: s(&f), default: Some("-".into()), ..field() }).unwrap_err().code, 2);
        assert_eq!(show_field(&ShowField { file: s(&d.join("none")), line: Some(1), ..field() }).unwrap_err().code, 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn tree(d: &Path) {
        std::fs::create_dir_all(d.join("sub/deep")).unwrap();
        std::fs::write(d.join("b.json"), "{}").unwrap();
        std::fs::write(d.join("a.txt"), "one\n").unwrap();
        std::fs::write(d.join("sub/c.txt"), "two\n").unwrap();
        std::fs::write(d.join("sub/deep/d.json"), "[]").unwrap();
        std::os::unix::fs::symlink("a.txt", d.join("link")).unwrap();
    }

    fn dir_args(d: &Path) -> ShowDirectory {
        ShowDirectory { directory: s(d), recursive: false, kind: EntryKind::Any, name: String::new(), count: false, absolute: false }
    }

    #[test]
    fn show_directory_lists_sorted_by_kind_and_name_and_counts() {
        let d = scratch("dir");
        tree(&d);
        assert_eq!(show_directory(&dir_args(&d)).unwrap(), ["a.txt", "b.json", "link", "sub"]);
        let files = show_directory(&ShowDirectory { recursive: true, kind: EntryKind::File, ..dir_args(&d) }).unwrap();
        assert_eq!(files, ["a.txt", "b.json", "sub/c.txt", "sub/deep/d.json"]);
        assert_eq!(show_directory(&ShowDirectory { recursive: true, kind: EntryKind::Directory, ..dir_args(&d) }).unwrap(), ["sub", "sub/deep"]);
        assert_eq!(show_directory(&ShowDirectory { kind: EntryKind::Link, ..dir_args(&d) }).unwrap(), ["link"]);
        assert_eq!(show_directory(&ShowDirectory { recursive: true, name: "*.json".into(), ..dir_args(&d) }).unwrap(), ["b.json", "sub/deep/d.json"]);
        assert_eq!(show_directory(&ShowDirectory { recursive: true, count: true, ..dir_args(&d) }).unwrap(), ["7"]);
        assert_eq!(show_directory(&ShowDirectory { name: "a.*".into(), absolute: true, ..dir_args(&d) }).unwrap(), [format!("{}/a.txt", d.display())]);
        assert_eq!(show_directory(&dir_args(&d.join("none"))).unwrap_err().code, 1);
        assert!(glob("run-?.log", "run-1.log") && !glob("run-?.log", "run-10.log") && glob("*", "") && glob("a*b*c", "aXbYbZc") && !glob("*.json", "a.txt"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn show_checksum_of_a_file_and_one_digest_over_a_tree() {
        let d = scratch("sum");
        tree(&d.join("one"));
        tree(&d.join("two"));
        let file = |p: &Path| show_checksum(&ShowChecksum { file: s(p), directory: String::new() }).unwrap();
        let dir = |p: &Path| show_checksum(&ShowChecksum { file: String::new(), directory: s(p) }).unwrap();
        // sha256sum of "one\n"
        assert_eq!(file(&d.join("one/a.txt")), ["2c8b08da5ce60398e1f19af0e5dccc744df274b826abe585eaba68c525434806"]);
        // the same files = the same digest; a content, a name, a link's target changes it
        assert_eq!(dir(&d.join("one")), dir(&d.join("two")));
        std::fs::write(d.join("two/sub/c.txt"), "TWO\n").unwrap();
        assert_ne!(dir(&d.join("one")), dir(&d.join("two")));
        std::fs::write(d.join("two/sub/c.txt"), "two\n").unwrap();
        assert_eq!(dir(&d.join("one")), dir(&d.join("two")));
        std::fs::rename(d.join("two/a.txt"), d.join("two/z.txt")).unwrap();
        assert_ne!(dir(&d.join("one")), dir(&d.join("two")));
        // neither, both, a directory as --file: the call is wrong
        assert_eq!(show_checksum(&ShowChecksum { file: String::new(), directory: String::new() }).unwrap_err().code, 2);
        assert_eq!(show_checksum(&ShowChecksum { file: s(&d.join("one")), directory: String::new() }).unwrap_err().code, 2);
        assert_eq!(show_checksum(&ShowChecksum { file: s(&d.join("none")), directory: String::new() }).unwrap_err().code, 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn show_date_formats_like_date_and_adds_an_offset() {
        use chrono::TimeZone;
        let at = chrono::Utc.with_ymd_and_hms(2026, 12, 8, 21, 5, 9).unwrap() + chrono::Duration::milliseconds(42);
        assert_eq!(format_date(at, "%F", true).unwrap(), "2026-12-08");
        assert_eq!(format_date(at, "%Y%m%d%H%M%S", true).unwrap(), "20261208210509");
        assert_eq!(format_date(at, "", true).unwrap(), "2026-12-08T21:05:09Z");
        assert_eq!(format_date(at, "%s%3N", true).unwrap(), format!("{}042", at.timestamp()));
        assert_eq!(format_date(at, "%s", false).unwrap(), at.timestamp().to_string());
        assert_eq!(format_date(at, "%Q", true).unwrap_err().code, 2);
        assert_eq!(signed_span("1d").unwrap(), 86400.0);
        assert_eq!(signed_span("-5m").unwrap(), -300.0);
        assert_eq!(signed_span("+90s").unwrap(), 90.0);
        assert_eq!(signed_span("").unwrap(), 0.0);
        assert_eq!(signed_span("tomorrow").unwrap_err().code, 2);
        // tomorrow is one day after today
        let day = |offset: &str| show_date(&ShowDate { offset: offset.into(), format: "%s".into(), utc: true }).unwrap()[0].parse::<i64>().unwrap();
        let (now, then) = (day(""), day("1d"));
        assert!((86399..=86402).contains(&(then - now)), "{now} {then}");
    }

    fn edit_args() -> EditFile {
        EditFile {
            file: "f".into(),
            replace: vec![],
            with_text: vec![],
            first: String::new(),
            delete_line: String::new(),
            delete_matches: String::new(),
            at_byte: String::new(),
            text: String::new(),
            output_file: String::new(),
            allow_unchanged: String::new(),
            output: Output::Text,
        }
    }

    #[test]
    fn edit_replaces_deletes_lines_and_overwrites_bytes() {
        let t = b"listen = @HP@\nsmtp = @SP@ @SP@\n# note\nlast";
        let text = |e: Edited| String::from_utf8(e.content).unwrap();
        // sed -e 's/@SP@/2525/g' -e 's/@HP@/8080/g'
        let e = edit(&EditFile { replace: vec!["@SP@".into(), "@HP@".into()], with_text: vec!["2525".into(), "8080".into()], ..edit_args() }, t).unwrap();
        assert_eq!(e.changed, 2);
        assert_eq!(text(e), "listen = 8080\nsmtp = 2525 2525\n# note\nlast");
        // --first: a line's first match; a group; `$$` a dollar; an empty --with removes
        let e = edit(&EditFile { replace: vec!["@SP@".into()], with_text: vec!["x".into()], first: "true".into(), ..edit_args() }, t).unwrap();
        assert!(text(e).contains("smtp = x @SP@"));
        let e = edit(&EditFile { replace: vec![r"^(\w+) = .*".into()], with_text: vec!["$1=$$HOME".into()], ..edit_args() }, t).unwrap();
        assert!(text(e).starts_with("listen=$HOME\nsmtp=$HOME\n"));
        let e = edit(&EditFile { replace: vec![" @SP@".into()], with_text: vec![String::new()], ..edit_args() }, t).unwrap();
        assert!(text(e).contains("smtp =\n"));
        // sed '3d', sed '$d' (the last line has no newline), sed '/^#/d'
        assert_eq!(text(edit(&EditFile { delete_line: "3".into(), ..edit_args() }, t).unwrap()), "listen = @HP@\nsmtp = @SP@ @SP@\nlast");
        assert_eq!(text(edit(&EditFile { delete_line: "-1".into(), ..edit_args() }, t).unwrap()), "listen = @HP@\nsmtp = @SP@ @SP@\n# note\n");
        let e = edit(&EditFile { delete_matches: "^#".into(), ..edit_args() }, t).unwrap();
        assert_eq!((e.changed, e.what.as_str()), (1, "1 line(s) deleted"));
        // nothing matched: 0 changed (the caller decides); no such line: 0
        assert_eq!(edit(&EditFile { replace: vec!["nope".into()], with_text: vec!["x".into()], ..edit_args() }, t).unwrap().changed, 0);
        assert_eq!(edit(&EditFile { delete_line: "9".into(), ..edit_args() }, t).unwrap().changed, 0);
        // bytes: printf x | dd of=F bs=1 seek=2 conv=notrunc; past the end the file grows
        let e = edit(&EditFile { at_byte: "2".into(), text: "XY".into(), ..edit_args() }, b"abcdef").unwrap();
        assert_eq!(e.content, b"abXYef");
        assert_eq!(edit(&EditFile { at_byte: "5".into(), text: "XY".into(), ..edit_args() }, b"abcdef").unwrap().content, b"abcdeXY");
        assert_eq!(edit(&EditFile { at_byte: "0".into(), text: "ab".into(), ..edit_args() }, b"abcdef").unwrap().changed, 0);
        // wrong calls
        assert_eq!(edit(&edit_args(), t).err().unwrap().code, 2);
        assert_eq!(edit(&EditFile { replace: vec!["a".into()], ..edit_args() }, t).err().unwrap().code, 2);
        assert_eq!(edit(&EditFile { replace: vec!["(".into()], with_text: vec!["x".into()], ..edit_args() }, t).err().unwrap().code, 2);
        assert_eq!(edit(&EditFile { delete_line: "3".into(), delete_matches: "x".into(), ..edit_args() }, t).err().unwrap().code, 2);
        assert_eq!(edit(&EditFile { at_byte: "1".into(), ..edit_args() }, t).err().unwrap().code, 2);
        assert_eq!(edit(&EditFile { delete_line: "1".into(), ..edit_args() }, &[0xff, 0xfe]).err().unwrap().code, 1);
    }

    #[test]
    fn edit_file_changes_in_place_or_writes_the_result_elsewhere() {
        use std::os::unix::fs::PermissionsExt;
        let d = scratch("edit");
        let f = d.join("conf");
        std::fs::write(&f, "port = @P@\n").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).unwrap();
        // a template filled in: --file untouched
        let out = d.join("deep/conf.out");
        assert_eq!(edit_file(&EditFile { file: s(&f), replace: vec!["@P@".into()], with_text: vec!["8080".into()], output_file: s(&out), ..edit_args() }), 0);
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "port = 8080\n");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "port = @P@\n");
        // in place: the mode stays; a second run changes nothing = 1, allowed = 0
        let a = EditFile { file: s(&f), replace: vec!["@P@".into()], with_text: vec!["8080".into()], ..edit_args() };
        assert_eq!(edit_file(&a), 0);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "port = 8080\n");
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o7777, 0o600);
        assert_eq!(edit_file(&a), 1);
        assert_eq!(edit_file(&EditFile { allow_unchanged: "true".into(), ..a }), 0);
        // a file that is not there = 1; a wrong call = 2 before anything is read
        assert_eq!(edit_file(&EditFile { file: s(&d.join("none")), delete_line: "1".into(), ..edit_args() }), 1);
        assert_eq!(edit_file(&EditFile { file: s(&d.join("none")), ..edit_args() }), 2);
        assert_eq!(edit_file(&EditFile { file: "-".into(), delete_line: "1".into(), ..edit_args() }), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn change_file_sets_the_mode_of_every_file_named() {
        use std::os::unix::fs::PermissionsExt;
        let d = scratch("change");
        let (a, b) = (d.join("a"), d.join("b"));
        std::fs::write(&a, "").unwrap();
        std::fs::write(&b, "").unwrap();
        let done = change_file(&ChangeFile { file: vec![s(&a), s(&b)], file_mode: "0750".into(), output: Output::Text }).unwrap();
        assert!(done.line.ends_with("mode 0750"), "{}", done.line);
        for f in [&a, &b] {
            assert_eq!(std::fs::metadata(f).unwrap().permissions().mode() & 0o7777, 0o750);
        }
        assert_eq!(change_file(&ChangeFile { file: vec![s(&a)], file_mode: String::new(), output: Output::Text }).unwrap_err().code, 2);
        assert_eq!(change_file(&ChangeFile { file: vec![], file_mode: "600".into(), output: Output::Text }).unwrap_err().code, 2);
        assert_eq!(change_file(&ChangeFile { file: vec![s(&a)], file_mode: "+x".into(), output: Output::Text }).unwrap_err().code, 2);
        assert_eq!(change_file(&ChangeFile { file: vec![s(&d.join("none"))], file_mode: "600".into(), output: Output::Text }).unwrap_err().code, 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn file_args(f: &Path) -> CreateFile {
        CreateFile { file: s(f), bytes: String::new(), content: Content::Zero, file_mode: String::new(), temporary: false, output: Output::Text }
    }

    #[test]
    fn create_file_touches_sizes_fills_and_makes_temporary_names() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let d = scratch("create");
        // touch: made empty; one that is there keeps its content, its time moves
        let f = d.join("deep/flag");
        assert_eq!(create_file(&file_args(&f)).unwrap().line, format!("created {} (empty)", f.display()));
        std::fs::write(&f, "kept").unwrap();
        let old = std::time::SystemTime::now() - Duration::from_secs(3600);
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(old).unwrap();
        assert!(create_file(&file_args(&f)).unwrap().line.ends_with("already there, its time set to now"));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "kept");
        assert!(std::fs::metadata(&f).unwrap().modified().unwrap() > old + Duration::from_secs(3000));
        // --bytes: a new file of that size — zero, random, sparse
        let z = d.join("zero");
        create_file(&CreateFile { bytes: "3KiB".into(), file_mode: "0640".into(), ..file_args(&z) }).unwrap();
        assert_eq!(std::fs::read(&z).unwrap(), vec![0u8; 3072]);
        assert_eq!(std::fs::metadata(&z).unwrap().permissions().mode() & 0o7777, 0o640);
        let r = d.join("random");
        create_file(&CreateFile { bytes: "2MiB".into(), content: Content::Random, ..file_args(&r) }).unwrap();
        let bytes = std::fs::read(&r).unwrap();
        assert_eq!(bytes.len(), 2 << 20);
        assert!(bytes.iter().filter(|b| **b == 0).count() < 20_000, "random, not zero");
        let sp = d.join("sparse");
        create_file(&CreateFile { bytes: "1GiB".into(), content: Content::Sparse, ..file_args(&sp) }).unwrap();
        let md = std::fs::metadata(&sp).unwrap();
        assert_eq!(md.len(), 1 << 30);
        assert!(md.blocks() < 1000, "a hole: {} blocks", md.blocks());
        // a size replaces what is there
        create_file(&CreateFile { bytes: "5".into(), ..file_args(&f) }).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), [0u8; 5]);
        // --temporary: a name of its own, 0600, printed alone
        let prefix = d.join("tmp.");
        let one = create_file(&CreateFile { temporary: true, ..file_args(&prefix) }).unwrap().line;
        let two = create_file(&CreateFile { temporary: true, ..file_args(&prefix) }).unwrap().line;
        assert!(one != two && one.starts_with(&s(&prefix)) && Path::new(&one).is_file());
        assert_eq!(std::fs::metadata(&one).unwrap().permissions().mode() & 0o7777, 0o600);
        // sizes
        assert_eq!(size_bytes("16MiB").unwrap(), Some(16 << 20));
        assert_eq!(size_bytes("5MB").unwrap(), Some(5_000_000));
        assert_eq!(size_bytes("").unwrap(), None);
        for bad in ["1G", "1M", "x", "-1", "1.5GiB"] {
            assert_eq!(size_bytes(bad).unwrap_err().code, 2, "{bad}");
        }
        assert_eq!(create_file(&CreateFile { file: String::new(), ..file_args(&f) }).unwrap_err().code, 2);
        assert_eq!(create_file(&file_args(&d)).unwrap_err().code, 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn create_link_makes_symbolic_and_hard_links_and_replaces_on_request() {
        use std::os::unix::fs::MetadataExt;
        let d = scratch("link");
        std::fs::write(d.join("plan.txt"), "plan").unwrap();
        let link = d.join("team/plan.txt");
        let args = |source: &str, hard: bool, replace: bool| CreateLink { source: source.into(), target: s(&link), hard, replace, output: Output::Text };
        // ln -s ../plan.txt team/plan.txt: the target as typed
        create_link(&args("../plan.txt", false, false)).unwrap();
        assert_eq!(std::fs::read_link(&link).unwrap(), Path::new("../plan.txt"));
        assert_eq!(std::fs::read_to_string(&link).unwrap(), "plan");
        // there already: an error; --replace: ln -sfn
        assert_eq!(create_link(&args("other", false, false)).unwrap_err().code, 1);
        create_link(&args("other", false, true)).unwrap();
        assert_eq!(std::fs::read_link(&link).unwrap(), Path::new("other"));
        // ln: a second name of the same file
        create_link(&args(&s(&d.join("plan.txt")), true, true)).unwrap();
        assert_eq!(std::fs::metadata(&link).unwrap().ino(), std::fs::metadata(d.join("plan.txt")).unwrap().ino());
        // never in place of a directory
        let e = create_link(&CreateLink { source: "x".into(), target: s(&d.join("team")), hard: false, replace: true, output: Output::Text }).unwrap_err();
        assert_eq!(e.code, 1);
        assert_eq!(create_link(&args("", false, false)).unwrap_err().code, 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn stop_args(pid_file: &Path) -> StopProcess {
        StopProcess { pid_file: s(pid_file), pid: None, signal: "TERM".into(), group: false, timeout: "5s".into(), force: false, output: Output::Text }
    }

    fn check_args(pid_file: &Path, running: bool) -> CheckProcess {
        CheckProcess { pid_file: s(pid_file), pid: None, running: Some(running), output: Output::Text }
    }

    #[test]
    fn stop_process_signals_waits_until_it_is_gone_and_check_process_tells() {
        let d = scratch("process");
        let pid_file = d.join("consumer.pid");
        // no pid file: nothing runs
        assert!(stop_process(&stop_args(&pid_file)).unwrap().line.ends_with("nothing to stop"));
        assert!(check_process(&check_args(&pid_file, false)).is_ok());
        assert_eq!(check_process(&check_args(&pid_file, true)).unwrap_err().code, 1);
        // a process of this test, never collected by it: after the signal a zombie — gone
        let child = std::process::Command::new("sleep").arg("300").spawn().unwrap();
        std::fs::write(&pid_file, format!("{}\n", child.id())).unwrap();
        assert!(check_process(&check_args(&pid_file, true)).is_ok());
        assert_eq!(check_process(&check_args(&pid_file, false)).unwrap_err().code, 1);
        let done = stop_process(&stop_args(&pid_file)).unwrap();
        assert!(done.line.contains("stopped (TERM)"), "{}", done.line);
        assert_eq!(done.json["stopped"], true);
        assert!(check_process(&check_args(&pid_file, false)).is_ok());
        // again: not running, exit 0
        assert_eq!(stop_process(&stop_args(&pid_file)).unwrap().json["stopped"], false);
        // one that ignores TERM: 1 after the timeout, KILL with --force
        let mut stubborn = std::process::Command::new("sh").args(["-c", "trap '' TERM; while :; do sleep 0.1; done"]).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let by_pid = |force: bool| StopProcess { pid_file: String::new(), pid: Some(stubborn.id() as i32), timeout: "0.5".into(), force, ..stop_args(&pid_file) };
        assert_eq!(stop_process(&by_pid(false)).unwrap_err().code, 1);
        let done = stop_process(&by_pid(true)).unwrap();
        assert_eq!(done.json["forced"], true);
        let _ = stubborn.wait();
        // wrong calls
        assert_eq!(stop_process(&StopProcess { pid: Some(7), ..stop_args(&pid_file) }).unwrap_err().code, 2);
        assert_eq!(stop_process(&StopProcess { pid_file: String::new(), ..stop_args(&pid_file) }).unwrap_err().code, 2);
        assert_eq!(stop_process(&StopProcess { pid_file: String::new(), pid: Some(1), ..stop_args(&pid_file) }).unwrap_err().code, 2);
        assert_eq!(stop_process(&StopProcess { signal: "STOPIT".into(), ..stop_args(&pid_file) }).unwrap_err().code, 2);
        std::fs::write(&pid_file, "not-a-pid\n").unwrap();
        assert_eq!(stop_process(&stop_args(&pid_file)).unwrap_err().code, 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn start_process_refuses_what_is_no_aoex_command() {
        let d = scratch("start");
        let args = |seconds: &str, words: &[&str]| StartProcess {
            pid_file: s(&d.join("p.pid")),
            seconds: seconds.into(),
            log_file: String::new(),
            directory: String::new(),
            output: Output::Text,
            command_line: String::new(),
            words: words.iter().map(|w| w.to_string()).collect(),
        };
        assert_eq!(start_process(&args("", &["sleep", "5"]), "aoex").unwrap_err().code, 2);
        assert_eq!(start_process(&args("", &[]), "aoex").unwrap_err().code, 2);
        assert_eq!(start_process(&args("5", &["aoex", "x"]), "aoex").unwrap_err().code, 2);
        assert_eq!(start_process(&args("soon", &[]), "aoex").unwrap_err().code, 2);
        // an aoex that is not there: the command could not be started
        assert_eq!(start_process(&args("", &["aoex", "wlen", "start", "node"]), "/nonexistent/aoex").unwrap_err().code, 2);
        assert!(!d.join("p.pid").exists(), "nothing started, no pid file");
        let _ = std::fs::remove_dir_all(&d);
    }
}
