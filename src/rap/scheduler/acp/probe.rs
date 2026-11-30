//! The startup probe of an ACP adapter: start it, send `initialize`, and see whether it
//! answers. The board runs it before it commits a launch to the adapter, so an adapter that is
//! broken (a wrong version, a missing runtime, a file that is not executable) costs a fallback
//! to the provider's own driver instead of a failed run. The outcome is cached for the life of
//! the process: a launch pays for the probe once.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// How long the adapter has to answer `initialize`.
const PROBE_WAIT: Duration = Duration::from_secs(5);

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{}}}"#;

type Outcome = Result<(), String>;

/// Whether the adapter at `program` starts and answers `initialize`; the reason when it does
/// not. Cached per process, by program.
pub(in crate::rap::scheduler) fn probe(program: &Path) -> Outcome {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Outcome>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Mutex::default);
    if let Some(known) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(program) {
        return known.clone();
    }
    let outcome = run(program, PROBE_WAIT);
    cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(program.to_path_buf(), outcome.clone());
    outcome
}

/// One uncached probe.
fn run(program: &Path, wait: Duration) -> Outcome {
    let name = program.display();
    let mut child = Command::new(program)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|e| format!("{name} cannot be started: {e}"))?;
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        let _ = child.kill();
        return Err(format!("{name} has no stdio"));
    };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(reply) = serde_json::from_str::<serde_json::Value>(&line)
                && reply["id"] == 0
            {
                let _ = tx.send(reply);
                return;
            }
        }
    });
    let sent = writeln!(stdin, "{INITIALIZE}").and_then(|()| stdin.flush());
    let reply = match sent {
        Ok(()) => rx.recv_timeout(wait).ok(),
        Err(_) => None,
    };
    let outcome = match reply {
        Some(reply) if reply.get("result").is_some() => Ok(()),
        Some(reply) => Err(format!("{name} refused initialize: {}", reply["error"])),
        None => Err(format!(
            "{name} did not answer initialize within {} seconds",
            wait.as_secs()
        )),
    };
    // Closing stdin ends a well-behaved adapter; the kill covers one that does not.
    drop(stdin);
    let _ = child.kill();
    let _ = child.wait();
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn an_adapter_that_answers_initialize_passes() {
        let dir = tempfile::tempdir().unwrap();
        let ok = script(
            dir.path(),
            "ok",
            r#"read line; echo '{"jsonrpc":"2.0","id":0,"result":{"protocolVersion":1}}'; sleep 5"#,
        );
        assert_eq!(run(&ok, Duration::from_secs(5)), Ok(()));
    }

    #[test]
    fn a_missing_silent_or_refusing_adapter_fails_with_a_reason() {
        let dir = tempfile::tempdir().unwrap();
        let missing = run(&dir.path().join("nope"), Duration::from_secs(1)).unwrap_err();
        assert!(missing.contains("cannot be started"), "{missing}");
        let silent = script(dir.path(), "silent", "sleep 5");
        let reason = run(&silent, Duration::from_millis(300)).unwrap_err();
        assert!(reason.contains("did not answer"), "{reason}");
        let refusing = script(
            dir.path(),
            "refuse",
            r#"read line; echo '{"jsonrpc":"2.0","id":0,"error":{"code":-32603,"message":"no"}}'"#,
        );
        let reason = run(&refusing, Duration::from_secs(5)).unwrap_err();
        assert!(reason.contains("refused initialize"), "{reason}");
    }

    #[test]
    fn the_outcome_is_cached_by_program() {
        let dir = tempfile::tempdir().unwrap();
        let program = script(dir.path(), "once", "exit 1");
        let first = probe(&program);
        assert!(first.is_err());
        // The file is gone, but the answer stays what it was.
        std::fs::remove_file(&program).unwrap();
        assert_eq!(probe(&program), first);
    }
}
