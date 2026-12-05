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

/// What the process table says about one process, besides its fingerprint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lineage {
    /// The process id of its parent; `None` for the first process of the system.
    pub parent: Option<u32>,
    /// The executable it runs.
    pub command: String,
    /// The whole command line, as the process table prints it.
    pub arguments: String,
}

/// The parent, executable, and command line of the process with this id. `None` when no such
/// process exists.
pub fn lineage(pid: u32) -> Option<Lineage> {
    let line = ps_line(&["ppid=", "comm="], pid)?;
    let (parent, command) = line.trim().split_once(char::is_whitespace)?;
    Some(Lineage {
        parent: parent.parse::<u32>().ok().filter(|parent| *parent > 0),
        command: command.trim().to_string(),
        arguments: ps_line(&["args="], pid)
            .unwrap_or_default()
            .trim()
            .to_string(),
    })
}

fn ps_line(columns: &[&str], pid: u32) -> Option<String> {
    let mut command = Command::new("ps");
    for column in columns {
        command.args(["-o", column]);
    }
    let output = command
        .args(["-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(str::to_string)
}

/// One process of a chain of ancestors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ancestor {
    pub pid: u32,
    /// The fingerprint of the process (see [`inspect`]).
    pub fingerprint: String,
    pub command: String,
    pub arguments: String,
}

/// The ancestors of the process with this id, nearest first: its parent, the parent's parent,
/// and so on up to the first process of the system. The walk stops at a process that cannot be
/// inspected and never follows more than 64 steps.
pub fn ancestors(pid: u32) -> Vec<Ancestor> {
    let mut chain: Vec<Ancestor> = Vec::new();
    let mut next = lineage(pid).and_then(|found| found.parent);
    while let Some(current) = next {
        if chain.len() >= 64 || chain.iter().any(|seen| seen.pid == current) {
            break;
        }
        let (Some(found), Some(seen)) = (lineage(current), inspect(current)) else {
            break;
        };
        chain.push(Ancestor {
            pid: current,
            fingerprint: seen.fingerprint,
            command: found.command,
            arguments: found.arguments,
        });
        next = found.parent;
    }
    chain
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
    fn the_ancestors_of_a_child_start_with_this_process() {
        let mut child = Command::new("sleep").arg("5").spawn().unwrap();
        let chain = ancestors(child.id());
        child.kill().unwrap();
        child.wait().unwrap();
        let first = chain.first().expect("the parent is found");
        assert_eq!(first.pid, std::process::id());
        assert_eq!(first.fingerprint, fingerprint_of(first.pid));
        assert!(chain.len() > 1, "the parent has a parent");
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
