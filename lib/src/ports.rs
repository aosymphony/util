//! `aoex util acquire port` — free ports for a test's own listeners, chosen
//! where the kernel never hands one out by itself, and claimed so that two
//! tests running at once never get the same one.
//!
//! The flake it closes: a port found by binding port 0 and letting it go
//! lies in the kernel's EPHEMERAL range — the next outgoing connection of
//! any process, or another test's `bind(0)`, may take it before the program
//! meant to listen there binds it. Below that range the kernel assigns
//! nothing on its own; what is left is two tests choosing the same port,
//! which the claim (a file created exclusively) rules out.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// How many ports below the ephemeral range are candidates.
const SPAN: u16 = 12000;
/// The lowest candidate whatever the ephemeral range says.
const FLOOR: u16 = 10000;

/// Where the claims are: `AO_PORT_CLAIMS_DIR`, else `/tmp/ao-acquired-ports`
/// — one directory for every account of the host (sticky, like /tmp: a
/// claim is removed only by its owner or after its hold by whoever owns it),
/// never a test's own TMPDIR, which would hide one test's claims from the
/// next.
pub fn claims_dir() -> PathBuf {
    std::env::var_os("AO_PORT_CLAIMS_DIR").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp/ao-acquired-ports"))
}

/// The first port of the kernel's ephemeral range (32768 when it cannot be read).
pub fn ephemeral_start() -> u16 {
    std::fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range")
        .ok()
        .and_then(|t| t.split_whitespace().next().and_then(|w| w.parse().ok()))
        .unwrap_or(32768)
}

/// The candidates: `[lo, hi)`, just below the ephemeral range.
pub fn range() -> (u16, u16) {
    let hi = ephemeral_start().max(FLOOR + 1000);
    (hi.saturating_sub(SPAN).max(FLOOR), hi)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Is `port` free for `proto` — on the loopback and on every address?
pub fn free(proto: &str, port: u16) -> bool {
    match proto {
        "udp" => std::net::UdpSocket::bind(("127.0.0.1", port)).is_ok() && std::net::UdpSocket::bind(("0.0.0.0", port)).is_ok(),
        _ => std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() && std::net::TcpListener::bind(("0.0.0.0", port)).is_ok(),
    }
}

/// The time a claim holds until (its file's `until <epoch>` line; a file
/// that says nothing holds for `hold` from its last change).
fn until(f: &Path, hold: u64) -> u64 {
    let said = std::fs::read_to_string(f).ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("until ").and_then(|v| v.trim().parse().ok())));
    said.unwrap_or_else(|| std::fs::metadata(f).and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() + hold))
}

/// CLAIM `port`: its file created exclusively, saying until when it holds;
/// a claim whose hold has passed is taken over (removed, then created
/// again — of two that take it over at once one creates it).
fn claim(dir: &Path, proto: &str, port: u16, hold: u64) -> bool {
    let f = dir.join(format!("{proto}-{port}"));
    for attempt in 0..2 {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&f) {
            Ok(mut h) => {
                let _ = writeln!(h, "until {}\npid {}", now() + hold, std::process::id());
                return true;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && attempt == 0 => {
                if until(&f, hold) > now() || std::fs::remove_file(&f).is_err() {
                    return false;
                }
            }
            Err(_) => return false,
        }
    }
    false
}

/// `count` distinct free ports of `[lo, hi)` for `proto`, each claimed in
/// `dir` for `hold` seconds; the search starts at a place of this process's
/// own, so tests started together do not walk the same ports.
pub fn acquire_in(count: u16, proto: &str, hold: u64, dir: &Path, lo: u16, hi: u16) -> Result<Vec<u16>, String> {
    if lo >= hi {
        return Err(format!("no candidate ports ({lo}..{hi})"));
    }
    if !dir.is_dir() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        use std::os::unix::fs::PermissionsExt as _;
        // every account claims here; only a claim's owner removes it before its hold ends
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o1777));
    }
    let span = u32::from(hi - lo);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let start = (std::process::id().wrapping_mul(2_654_435_761) ^ nanos) % span;
    let mut got = Vec::new();
    for i in 0..span {
        let p = lo + ((start + i) % span) as u16;
        if !free(proto, p) || !claim(dir, proto, p, hold) {
            continue;
        }
        // free a moment ago, claimed now: free still (else the claim goes again)
        if !free(proto, p) {
            let _ = std::fs::remove_file(dir.join(format!("{proto}-{p}")));
            continue;
        }
        got.push(p);
        if got.len() == usize::from(count) {
            return Ok(got);
        }
    }
    for p in &got {
        let _ = std::fs::remove_file(dir.join(format!("{proto}-{p}")));
    }
    Err(format!("only {} of {count} free {proto} port(s) in {lo}..{hi} (claims in {})", got.len(), dir.display()))
}

/// [`acquire_in`] the candidates below the ephemeral range ([`range`]).
pub fn acquire(count: u16, proto: &str, hold: u64, dir: &Path) -> Result<Vec<u16>, String> {
    let (lo, hi) = range();
    acquire_in(count, proto, hold, dir, lo, hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ao-util-ports-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// Does THIS process hold a TCP socket bound to `port` (any address, v4 or v6)?
    fn held_by_self(port: u16) -> bool {
        let mut inodes = std::collections::HashSet::new();
        for t in ["/proc/net/tcp", "/proc/net/tcp6"] {
            for l in std::fs::read_to_string(t).unwrap_or_default().lines().skip(1) {
                let f: Vec<&str> = l.split_whitespace().collect();
                let Some(local) = f.get(1) else { continue };
                let Some(hex) = local.rsplit(':').next() else { continue };
                if u16::from_str_radix(hex, 16).ok() == Some(port) {
                    if let Some(i) = f.get(9) {
                        inodes.insert(format!("socket:[{i}]"));
                    }
                }
            }
        }
        std::fs::read_dir("/proc/self/fd").into_iter().flatten().flatten().any(|e| std::fs::read_link(e.path()).map(|t| inodes.contains(&t.to_string_lossy().to_string())).unwrap_or(false))
    }

    #[test]
    fn held_by_self_sees_our_own_listener() {
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let p = l.local_addr().unwrap().port();
        assert!(held_by_self(p));
        drop(l);
        assert!(!held_by_self(p));
    }

    // tests: acquire port
    #[test]
    fn the_ports_lie_below_the_ephemeral_range_are_distinct_and_claimed() {
        let d = scratch("range");
        let (lo, hi) = range();
        assert!(hi <= ephemeral_start().max(FLOOR + 1000) && lo >= FLOOR && lo < hi, "{lo}..{hi}");
        let got = acquire(3, "tcp", 60, &d).unwrap();
        assert_eq!(got.len(), 3);
        let mut u = got.clone();
        u.sort();
        u.dedup();
        assert_eq!(u.len(), 3, "distinct: {got:?}");
        for p in &got {
            assert!((lo..hi).contains(p), "{p} below the ephemeral range");
            let f = d.join(format!("tcp-{p}"));
            assert!(until(&f, 60) > now(), "claimed: {}", f.display());
            // a claim holds no socket of OURS: the program binds it. Another process on a busy
            // host (a parallel lane claiming in its own directory) may bind it meanwhile — that
            // is not this function's doing, so only a socket held by this process fails the test
            assert!(free("tcp", *p) || !held_by_self(*p), "a claim holds no socket: the program binds it");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    // tests: acquire port
    #[test]
    fn a_claimed_or_bound_port_is_skipped_and_an_expired_claim_is_taken_over() {
        let d = scratch("claims");
        // three candidates: one bound by someone, one claimed by another test, one with an expired claim
        // three free neighbours below the ephemeral range (where nothing takes them by accident)
        // on a busy host another process may bind one of the three between the probe and the claim:
        // then the scenario is set up again on other ports (that race is not this function's doing)
        let (rlo, rhi) = range();
        let mut top = rhi - 3;
        for attempt in 0..8 {
            let b = (rlo..top).rev().find(|p| (0..3).all(|i| free("tcp", p + i))).expect("three free ports");
            let bound = std::net::TcpListener::bind(("127.0.0.1", b)).unwrap();
            let (lo, hi) = (b, b + 3);
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(format!("tcp-{}", b + 1)), format!("until {}\n", now() + 600)).unwrap();
            std::fs::write(d.join(format!("tcp-{}", b + 2)), "until 1\n").unwrap();
            match acquire_in(1, "tcp", 60, &d, lo, hi) {
                Ok(got) => {
                    assert_eq!(got, vec![b + 2], "the bound one and the held claim are skipped; the expired claim is taken over");
                    assert!(acquire_in(1, "tcp", 60, &d, lo, hi).is_err(), "nothing left: said, not guessed");
                    drop(bound);
                    let _ = std::fs::remove_dir_all(&d);
                    return;
                }
                Err(e) if !free("tcp", b + 2) && attempt < 7 => {
                    eprintln!("port {} taken by another process meanwhile ({e}); again below it", b + 2);
                    top = b;
                }
                Err(e) => panic!("{e}"),
            }
        }
    }

    // tests: acquire port
    #[test]
    fn udp_ports_are_probed_as_udp() {
        let d = scratch("udp");
        let got = acquire(2, "udp", 60, &d).unwrap();
        assert!(got.iter().all(|p| free("udp", *p)));
        assert!(d.join(format!("udp-{}", got[0])).is_file());
        let _ = std::fs::remove_dir_all(&d);
    }
}
