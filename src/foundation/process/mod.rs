//! Telling a process apart from a later process that reuses its id, stopping a provider
//! process the server did not start itself (one left over from before a restart), and the
//! few ways the app starts processes that differ between platforms: detached from the
//! terminal, or as the leader of their own group.
//!
//! The platform parts are in `unix.rs` and `windows.rs`; this module is the one API the rest
//! of the app uses.

use std::process::Command;
use std::time::{Duration, Instant};

#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix as imp;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as imp;

pub mod control;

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
    imp::inspect(pid)
}

/// Whether the process table can be read at all. When it cannot, a process that is not found
/// proves nothing.
pub fn table_readable() -> bool {
    imp::table_readable()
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

/// Whether a process with this id exists, whatever it is. A process this user may not
/// inspect still exists.
pub fn exists(pid: u32) -> bool {
    imp::exists(pid)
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
    imp::lineage(pid)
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
    imp::interrupt_group(pid);
    if wait_gone(pid, fingerprint, grace) {
        return true;
    }
    imp::kill_group(pid);
    wait_gone(pid, fingerprint, Duration::from_secs(2))
}

/// Asks the group the process with this id leads to leave: SIGTERM on unix. Where the platform
/// has no such request, the group is ended at once.
pub fn terminate_group(pid: u32) {
    imp::terminate_group(pid);
}

/// Kills the group the process with this id leads, and the process itself, at once.
pub fn kill_group(pid: u32) {
    imp::kill_group(pid);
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

/// Makes the child lead a process group of its own, so that stopping it later reaches the
/// tools it starts too, and an interrupt sent to this process does not reach it.
pub fn own_group(command: &mut Command) -> &mut Command {
    imp::own_group(command)
}

/// Starts the child as the leader of a group of its own, as [`own_group`] sets up, and returns
/// it. On Windows the child also goes into a job object, so [`kill_group`] ends the whole
/// tree, grandchildren whose parent has exited included. Start every process that is later
/// stopped with [`stop_group`], [`terminate_group`], or [`kill_group`] with this.
pub fn spawn_group(command: &mut Command) -> std::io::Result<std::process::Child> {
    imp::spawn_group(command)
}

/// Detaches the child from this process's terminal, so that closing the terminal does not
/// stop it, and it opens no window of its own.
pub fn detach(command: &mut Command) -> &mut Command {
    imp::detach(command)
}

/// Opens `path` for writing, truncated, readable and writable only by its owner where the
/// platform has file modes.
pub fn create_owner_only(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

#[cfg(all(test, unix))]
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
        assert!(exists(pid));
        assert!(table_readable());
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
        assert!(!exists(pid));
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

    #[test]
    fn a_group_is_stopped_with_the_tools_it_started() {
        let mut child = spawn_group(Command::new("sh").args(["-c", "sleep 30 & wait"])).unwrap();
        let pid = child.id();
        let print = fingerprint_of(pid);
        assert!(stop_group(pid, &print, Duration::from_secs(2)));
        child.wait().unwrap();
    }
}
