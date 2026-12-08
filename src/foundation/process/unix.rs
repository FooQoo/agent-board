//! The process table and process groups on unix: `/proc` or `ps`, and signals.

use std::os::unix::process::CommandExt;
use std::process::{Child, Command};

use super::{Inspected, Lineage};

pub(super) fn inspect(pid: u32) -> Option<Inspected> {
    #[cfg(target_os = "linux")]
    if let Some(found) = inspect_proc(pid) {
        return Some(found);
    }
    inspect_ps(pid)
}

pub(super) fn table_readable() -> bool {
    inspect(1).is_some()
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

/// Signal 0 sends nothing; it only checks. A process we may not signal still exists.
pub(super) fn exists(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return false;
    };
    // SAFETY: kill with signal 0 has no effect on the target process.
    let result = unsafe { libc::kill(pid, 0) };
    result == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

pub(super) fn lineage(pid: u32) -> Option<Lineage> {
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

pub(super) fn interrupt_group(pid: u32) {
    signal_group(pid, libc::SIGINT);
}

pub(super) fn terminate_group(pid: u32) {
    signal_group(pid, libc::SIGTERM);
}

pub(super) fn kill_group(pid: u32) {
    signal_group(pid, libc::SIGKILL);
}

fn signal_group(pid: u32, signal: libc::c_int) {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return;
    };
    // The child leads its own group, so the group holds the tools it started too. The group
    // call falls back to the process itself when the group is gone.
    // SAFETY: `kill` only sends a signal; the callers checked the id.
    unsafe {
        if libc::kill(-pid, signal) != 0 {
            libc::kill(pid, signal);
        }
    }
}

pub(super) fn own_group(command: &mut Command) -> &mut Command {
    command.process_group(0)
}

pub(super) fn detach(command: &mut Command) -> &mut Command {
    // SAFETY: setsid is async-signal-safe and only detaches the child from the terminal's
    // session and process group, so closing the terminal cannot stop it.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        })
    }
}

pub(super) fn spawn_group(command: &mut Command) -> std::io::Result<Child> {
    own_group(command).spawn()
}
