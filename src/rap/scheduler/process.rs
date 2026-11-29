//! Telling a process apart from a later process that reuses its id, and stopping a provider
//! process the server did not start itself (one left over from before a restart).

use std::process::Command;
use std::time::{Duration, Instant};

/// How long a process gets to leave after an interrupt before it is killed.
pub const STOP_GRACE: Duration = Duration::from_secs(5);

/// What a running process looks like right now: the fingerprint that tells it apart from a
/// later process with the same id, and whether it has already exited and only waits to be
/// reaped by its parent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspected {
    pub fingerprint: String,
    pub zombie: bool,
}

/// The fingerprint of the process with this id: its id plus its start time. A process that
/// reuses the id later starts at another time, so the fingerprints differ. `None` when no
/// such process exists.
pub fn inspect(pid: u32) -> Option<Inspected> {
    #[cfg(target_os = "linux")]
    if let Some(found) = inspect_proc(pid) {
        return Some(found);
    }
    inspect_ps(pid)
}

/// The fingerprint to record for a child that was just started. When the process cannot be
/// inspected, the fingerprint is one that never matches, so the process is never touched.
pub fn fingerprint_of(pid: u32) -> String {
    inspect(pid).map_or_else(|| format!("{pid}:unknown"), |found| found.fingerprint)
}

/// Whether the process with this id is still alive and is the same process that was
/// recorded with `fingerprint`.
pub fn is_alive_as(pid: u32, fingerprint: &str) -> bool {
    inspect(pid).is_some_and(|found| found.fingerprint == fingerprint && !found.zombie)
}

#[cfg(target_os = "linux")]
fn inspect_proc(pid: u32) -> Option<Inspected> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The name is in parentheses and may contain spaces; the fields start after the last one.
    let rest = stat.get(stat.rfind(')')? + 1..)?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    let state = *fields.first()?;
    // Field 22 of the whole line is the start time in clock ticks since boot.
    let started = *fields.get(19)?;
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default();
    Some(Inspected {
        fingerprint: format!("{pid}:{}:{started}", boot.trim()),
        zombie: state == "Z",
    })
}

fn inspect_ps(pid: u32) -> Option<Inspected> {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-o", "lstart=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().find(|line| !line.trim().is_empty())?.trim();
    let (state, started) = line.split_once(char::is_whitespace)?;
    let started = started.split_whitespace().collect::<Vec<_>>().join(" ");
    if started.is_empty() {
        return None;
    }
    Some(Inspected {
        fingerprint: format!("{pid}:{started}"),
        zombie: state.starts_with('Z'),
    })
}

/// Stops the process group of a provider process: an interrupt first, then a kill when it has
/// not left after `grace`. The caller has already checked the fingerprint. Returns whether
/// the process is gone.
pub fn stop_group(pid: u32, fingerprint: &str, grace: Duration) -> bool {
    let Ok(raw) = libc::pid_t::try_from(pid) else {
        return false;
    };
    signal_group(raw, libc::SIGINT);
    if wait_gone(pid, fingerprint, grace) {
        return true;
    }
    signal_group(raw, libc::SIGKILL);
    wait_gone(pid, fingerprint, Duration::from_secs(2))
}

fn signal_group(pid: libc::pid_t, signal: libc::c_int) {
    // The child leads its own group, so the group holds the tools it started too. The group
    // call falls back to the process itself when the group is gone.
    // SAFETY: `kill` only sends a signal; both ids were checked against the fingerprint.
    unsafe {
        if libc::kill(-pid, signal) != 0 {
            libc::kill(pid, signal);
        }
    }
}

pub fn wait_gone(pid: u32, fingerprint: &str, within: Duration) -> bool {
    let deadline = Instant::now() + within;
    loop {
        if !is_alive_as(pid, fingerprint) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_live_process_matches_its_own_fingerprint_and_no_other() {
        let pid = std::process::id();
        let print = fingerprint_of(pid);
        assert!(print.starts_with(&format!("{pid}:")), "{print}");
        assert!(is_alive_as(pid, &print));
        assert!(!is_alive_as(pid, &format!("{pid}:an earlier start")));
        assert!(!is_alive_as(pid, &format!("{pid}:unknown")));
    }

    #[test]
    fn an_exited_process_is_not_alive() {
        let mut child = Command::new("true").spawn().unwrap();
        let pid = child.id();
        let print = fingerprint_of(pid);
        child.wait().unwrap();
        assert!(!is_alive_as(pid, &print));
    }

    #[test]
    fn a_zombie_is_not_alive() {
        let child = Command::new("true").spawn().unwrap();
        let pid = child.id();
        let print = fingerprint_of(pid);
        // Never waited for: the process exits and stays a zombie.
        std::thread::sleep(Duration::from_millis(300));
        assert!(!is_alive_as(pid, &print));
        drop(child);
    }
}
