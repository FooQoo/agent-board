//! The provider's CLI as a child process: its stdout becomes lines on a channel, its stdin
//! takes lines. The child leads its own process group, so ending the session ends whatever
//! the CLI started too.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;

use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

/// How to start the CLI.
#[derive(Clone, Debug)]
pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: PathBuf,
}

pub struct Bridge {
    child: Mutex<Child>,
    stdin: Mutex<Option<ChildStdin>>,
}

/// The lines the child prints; `None` once its output has ended.
pub type Lines = UnboundedReceiver<Option<String>>;

impl Bridge {
    /// Start the child. A program that is not there is a clear error naming it.
    pub fn spawn(launch: &Launch) -> Result<(Self, Lines), String> {
        let mut child = Command::new(&launch.program)
            .args(&launch.args)
            .envs(launch.env.iter().map(|(k, v)| (k, v)))
            .current_dir(&launch.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .process_group(0)
            .spawn()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => format!(
                    "`{}` was not found. Install it and make sure it is on PATH.",
                    launch.program
                ),
                _ => format!("`{}` cannot be started: {e}", launch.program),
            })?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err(format!("`{}` has no stdio", launch.program));
        };
        let (tx, rx) = unbounded_channel();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut raw = Vec::new();
            loop {
                raw.clear();
                match reader.read_until(b'\n', &mut raw) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                let line = String::from_utf8_lossy(&raw).trim_end().to_owned();
                if !line.is_empty() && tx.send(Some(line)).is_err() {
                    return;
                }
            }
            let _ = tx.send(None);
        });
        let bridge = Self {
            child: Mutex::new(child),
            stdin: Mutex::new(Some(stdin)),
        };
        Ok((bridge, rx))
    }

    /// Write lines to the child. Fails when its input is gone.
    pub fn write(&self, lines: &[String]) -> Result<(), ()> {
        let mut guard = self.stdin.lock().unwrap_or_else(|e| e.into_inner());
        let stdin = guard.as_mut().ok_or(())?;
        for line in lines {
            let wrote = stdin
                .write_all(line.as_bytes())
                .and_then(|()| stdin.write_all(b"\n"))
                .and_then(|()| stdin.flush());
            if wrote.is_err() {
                *guard = None;
                return Err(());
            }
        }
        Ok(())
    }

    /// End the child and what it started. The CLI first gets the chance to leave by itself, so
    /// that its transcript is flushed and the session resumes with its context: its input
    /// closes, then its process group gets SIGTERM, and only after `LEAVE_GRACE` is it killed.
    pub fn kill(&self) {
        *self.stdin.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let mut child = self.child.lock().unwrap_or_else(|e| e.into_inner());
        let group = i32::try_from(child.id()).ok();
        if let Some(pid) = group {
            // SAFETY: a signal to the process group the child leads.
            unsafe { libc::killpg(pid, libc::SIGTERM) };
        }
        let deadline = std::time::Instant::now() + LEAVE_GRACE;
        while std::time::Instant::now() < deadline {
            if matches!(child.try_wait(), Ok(Some(_))) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        if let Some(pid) = group {
            // What the child started may outlive it.
            // SAFETY: as above.
            unsafe { libc::killpg(pid, libc::SIGKILL) };
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// How long the CLI gets to leave after its input closed and it was asked to stop.
const LEAVE_GRACE: std::time::Duration = std::time::Duration::from_secs(3);

impl Drop for Bridge {
    fn drop(&mut self) {
        self.kill();
    }
}
