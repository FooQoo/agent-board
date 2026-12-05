//! Stopping the child of a run: an interrupt, a grace period, then a kill of its process group.

use std::time::Duration;

use super::live::LiveHub;
use crate::foundation::process::{is_alive_as, stop_group, wait_gone};

/// How long the process group gets, after an interrupt signal, before it is killed.
const FINAL_GRACE: Duration = Duration::from_secs(1);

/// Stop the child of `work_id`, whose process is `pid` with `fingerprint`. A live session is
/// first told to interrupt its turn and its input is closed, which ends the child by itself
/// unless a background task keeps it alive. A child still there after `grace` gets an
/// interrupt signal, and then a kill, for its whole process group. A process that is not the
/// recorded one is never touched. Returns whether the process is gone.
pub fn stop_run(hub: &LiveHub, work_id: i64, pid: u32, fingerprint: &str, grace: Duration) -> bool {
    if !is_alive_as(pid, fingerprint) {
        return true;
    }
    // A session that is not live, or already closed, has nothing to interrupt.
    let _ = hub.interrupt(work_id);
    let _ = hub.close(work_id);
    if wait_gone(pid, fingerprint, grace) {
        return true;
    }
    stop_group(pid, fingerprint, FINAL_GRACE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foundation::process::fingerprint_of;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    #[test]
    fn a_child_that_ignores_stdin_is_killed_with_its_group_after_the_grace() {
        let mut child = Command::new("sh")
            .arg("-c")
            .arg("trap '' INT; sleep 60 & wait")
            .stdin(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap();
        let pid = child.id();
        let print = fingerprint_of(pid);
        let started = std::time::Instant::now();
        assert!(stop_run(
            &LiveHub::default(),
            1,
            pid,
            &print,
            Duration::from_millis(200)
        ));
        assert!(started.elapsed() < Duration::from_secs(10));
        let status = child.wait().unwrap();
        assert!(!status.success());
    }

    #[test]
    fn a_process_that_is_not_the_recorded_one_is_left_alone() {
        let mut child = Command::new("sleep").arg("30").spawn().unwrap();
        let pid = child.id();
        // The fingerprint of another start: the pid is treated as gone and nothing is signalled.
        assert!(stop_run(
            &LiveHub::default(),
            1,
            pid,
            &format!("{pid}:an earlier start"),
            Duration::from_millis(50)
        ));
        assert!(child.try_wait().unwrap().is_none());
        child.kill().unwrap();
        child.wait().unwrap();
    }
}
