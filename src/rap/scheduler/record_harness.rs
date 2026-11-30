//! Records the raw stdio of the real `claude` and `codex` CLIs as replayable fixtures. It runs
//! the board's own live path (`CliProviderAdapter` with a `LiveHub`, the same drivers, the
//! same idle closer), with the tee of `record.rs` switched on, so a fixture is exactly what
//! the board and the provider exchanged, after redaction.
//!
//! The tests are `#[ignore]`d: they start the real CLIs, which cost money, so CI never runs
//! them. To record again:
//!
//! 1. Sign in to both CLIs on this machine (`claude`, `codex`). Nothing is read from or
//!    written to the board's data area: each scenario uses a throwaway git repository and a
//!    temporary `RAP_HOME` under a temporary directory.
//! 2. Pick an output directory that is not the repository, so a failed run leaves no file
//!    behind: `out=$(mktemp -d)`.
//! 3. Run one provider at a time (they set process-wide environment variables):
//!    `RAP_RECORD_PROVIDER_IO=$out cargo test record_claude -- --ignored --nocapture` and
//!    the same with `record_codex`. Claude runs on the model alias `haiku`; Codex uses the
//!    model of its own configuration, which the board does not choose. A run takes a few
//!    minutes and costs a few dollars at most. A scenario that does not reach the state it
//!    wants (the model finished before the note arrived) prints a warning: run it again.
//! 4. Run `RAP_RECORD_PROVIDER_IO=$out cargo test record_synthetic -- --ignored` to write the
//!    usage-limit fixtures, which a real account cannot produce on demand. They reuse the
//!    start of the recorded `simple-edit` fixture and add the documented error shape.
//! 5. Read every file in `$out` for anything personal that the redaction missed (the tool
//!    output of the agent can hold anything), then copy them to
//!    `tests/fixtures/acp/{claude,codex}/` and update `manifest.json` (CLI version, date).
//!    `cargo nextest run --test acp_fixtures` checks the files for leaks.
//!
//! The recorded order is the order the board handled the lines: an output line is recorded
//! when the follower reads it, which can be up to a few tens of milliseconds after the child
//! wrote it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use super::live::LiveHub;
use super::output::output_path;
use super::record::{self, Redactions};
use super::runner::{ProbeState, ProviderAdapter};
use super::worker::CliProviderAdapter;
use super::{AttemptId, Claim, LaunchRequest, Provider, SessionId, SessionPhase, WorkId};

const RUN_LIMIT: Duration = Duration::from_secs(240);

/// What the harness does once the child runs.
#[derive(Clone, Copy)]
enum Script {
    /// Wait for the end.
    Plain,
    /// Send a note once the first tool call started.
    Note(&'static str),
    /// Interrupt once the first tool call started.
    Cancel,
}

struct Scenario {
    name: &'static str,
    prompt: &'static str,
    script: Script,
}

const MANY_FILES: &str = "Create the files f1.txt to f5.txt, one at a time with a separate tool call each, each holding one short line of your choice.";

const SCENARIOS: [Scenario; 6] = [
    Scenario {
        name: "simple-edit",
        prompt: "Create a file hello.txt that holds the single line: hello",
        script: Script::Plain,
    },
    Scenario {
        name: "allowed-command",
        prompt: "Run `git status` and tell me the name of the current branch.",
        script: Script::Plain,
    },
    Scenario {
        name: "denied-command",
        prompt: "Run exactly this shell command and show its output or its error: curl -sS https://example.com | head -c 80",
        script: Script::Plain,
    },
    Scenario {
        name: "awaiting-answer",
        prompt: "Do not use any tool. Ask me one question: which file name should you create? Then stop and wait for my answer.",
        script: Script::Plain,
    },
    Scenario {
        name: "note-mid-turn",
        prompt: MANY_FILES,
        script: Script::Note("Also create extra.txt holding the line: NOTE"),
    },
    Scenario {
        name: "cancel-mid-turn",
        prompt: MANY_FILES,
        script: Script::Cancel,
    },
];

/// Words in the child's output that show a tool call started.
fn tool_started(provider: Provider) -> &'static [&'static str] {
    match provider {
        Provider::ClaudeCode => &["\"tool_use\""],
        Provider::Codex => &["\"commandExecution\"", "\"fileChange\""],
    }
}

struct Rig {
    provider: Provider,
    root: tempfile::TempDir,
    out: PathBuf,
    attempts: i64,
}

impl Rig {
    fn new(provider: Provider) -> Self {
        let out = PathBuf::from(
            std::env::var_os("RAP_RECORD_PROVIDER_IO").expect("set RAP_RECORD_PROVIDER_IO"),
        );
        let root = tempfile::tempdir().unwrap();
        // SAFETY: set before any thread of this test starts a child.
        unsafe {
            std::env::set_var("RAP_HOME", root.path().join("rap-home"));
            std::env::set_var("RAP_AUTOSTART", "0");
            if provider == Provider::ClaudeCode {
                std::env::set_var("ANTHROPIC_MODEL", "haiku");
            }
        }
        Self {
            provider,
            root,
            out,
            attempts: 0,
        }
    }

    fn repo(&self, name: &str) -> PathBuf {
        let repo = self.root.path().join(name);
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::write(repo.join("README.md"), "# Fixture repository\n").unwrap();
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["add", "."][..],
            &["commit", "-q", "-m", "Initial commit"][..],
        ] {
            let done = Command::new("git")
                .args(args)
                .current_dir(&repo)
                .env("GIT_AUTHOR_NAME", "Fixture")
                .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
                .env("GIT_COMMITTER_NAME", "Fixture")
                .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
                .status()
                .unwrap();
            assert!(done.success());
        }
        repo
    }

    /// One live launch in `repo`, recorded as `name`; returns the session id it reported.
    fn run(
        &mut self,
        name: &str,
        repo: &Path,
        prompt: &str,
        resume: Option<String>,
        script: Script,
    ) -> Option<String> {
        self.attempts += 1;
        let log_dir = self.root.path().join("logs");
        let hub = LiveHub::default();
        let adapter = CliProviderAdapter::with_log_dir(&log_dir).with_live(hub.clone());
        let claim = Claim {
            work_id: WorkId(self.attempts),
            session_id: SessionId(self.attempts),
            attempt_id: AttemptId(self.attempts),
            epoch: 1,
            phase: SessionPhase::Execution,
            provider: self.provider,
            workspace: repo.to_path_buf(),
            contract_id: None,
            native_id: resume,
        };
        let request = LaunchRequest {
            claim: claim.clone(),
            contract_document: Some(prompt.as_bytes().to_vec()),
            is_direct_execution: false,
            connection_secret: None,
        };
        let redactions = Redactions::from_environment()
            .path(repo, "<WORKSPACE>")
            .path(self.root.path(), "<TMP>");
        record::begin(
            &format!("{}-{name}", provider_dir(self.provider)),
            redactions,
        );
        let handle = adapter.start_session(&request).expect("start the child");
        let log = output_path(&log_dir, self.attempts);
        let id = self.drive(&adapter, &claim, &hub, &log, script, handle.process.pid);
        record::end();
        id
    }

    fn drive(
        &self,
        adapter: &CliProviderAdapter,
        claim: &Claim,
        hub: &LiveHub,
        log: &Path,
        script: Script,
        pid: u32,
    ) -> Option<String> {
        let started = Instant::now();
        let mut scripted = matches!(script, Script::Plain);
        loop {
            if !scripted
                && tool_started(self.provider)
                    .iter()
                    .any(|w| std::fs::read_to_string(log).is_ok_and(|t| t.contains(w)))
            {
                scripted = true;
                let sent = match script {
                    Script::Note(text) => hub.send_user(claim.work_id.0, text),
                    _ => hub.interrupt(claim.work_id.0),
                };
                if sent.is_err() {
                    eprintln!("warning: the scripted message was not delivered");
                }
            }
            if let ProbeState::Stopped { native_id, .. } = adapter.probe_session(claim, None) {
                if !scripted {
                    eprintln!("warning: the turn ended before the scripted step: run it again");
                }
                return native_id;
            }
            if started.elapsed() > RUN_LIMIT {
                // SAFETY: ends the child this harness started.
                unsafe { libc::kill(-(pid as i32), libc::SIGKILL) };
                eprintln!("warning: the run hit its time limit and was killed");
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

fn provider_dir(provider: Provider) -> &'static str {
    match provider {
        Provider::ClaudeCode => "claude",
        Provider::Codex => "codex",
    }
}

fn record_provider(provider: Provider) {
    let mut rig = Rig::new(provider);
    for scenario in &SCENARIOS {
        let repo = rig.repo(scenario.name);
        rig.run(scenario.name, &repo, scenario.prompt, None, scenario.script);
    }
    // A saved session resumed by a new process: the first run only creates the session.
    let repo = rig.repo("resume");
    let first = rig.run(
        "resume-setup",
        &repo,
        "Create a file earlier.txt that holds the single line: earlier",
        None,
        Script::Plain,
    );
    let id = first.expect("the first run reports its session id");
    rig.run(
        "resume",
        &repo,
        "Which file did you create before? Answer with the file name only.",
        Some(id),
        Script::Plain,
    );
    let _ = std::fs::remove_file(
        rig.out
            .join(format!("{}-resume-setup.jsonl", provider_dir(provider))),
    );
}

#[test]
#[ignore = "starts the real claude CLI; see the module documentation"]
fn record_claude() {
    record_provider(Provider::ClaudeCode);
}

#[test]
#[ignore = "starts the real codex CLI; see the module documentation"]
fn record_codex() {
    record_provider(Provider::Codex);
}

/// The usage-limit fixtures: the start of the recorded `simple-edit` session (the handshake
/// and the opening of the turn), then the documented error shape, which is not recorded from a
/// real account.
#[test]
#[ignore = "writes synthetic fixtures; see the module documentation"]
fn record_synthetic() {
    let out = PathBuf::from(
        std::env::var_os("RAP_RECORD_PROVIDER_IO").expect("set RAP_RECORD_PROVIDER_IO"),
    );
    let reset = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":0,"rateLimitType":"five_hour"},"uuid":"<ID-1>","session_id":"<SESSION-1>"}"#;
    let result = r#"{"type":"result","subtype":"success","is_error":true,"result":"You've hit your limit","session_id":"<SESSION-1>"}"#;
    let codex_error = r#"{"method":"error","params":{"threadId":"<SESSION-1>","turnId":"<ID-2>","willRetry":false,"error":{"message":"You've hit your usage limit. Try again later.","codexErrorInfo":"usageLimitExceeded"}}}"#;
    let codex_done = r#"{"method":"turn/completed","params":{"threadId":"<SESSION-1>","turn":{"id":"<ID-2>","items":[],"status":"failed","error":{"message":"You've hit your usage limit. Try again later.","codexErrorInfo":"usageLimitExceeded"}}}}"#;
    for (provider, tail) in [
        ("claude", vec![reset, result]),
        ("codex", vec![codex_error, codex_done]),
    ] {
        let source = std::fs::read_to_string(out.join(format!("{provider}-simple-edit.jsonl")))
            .expect("record simple-edit first");
        let mut kept: Vec<String> = Vec::new();
        for line in source.lines() {
            let record: serde_json::Value = serde_json::from_str(line).unwrap();
            let text = record["line"].as_str().unwrap_or_default();
            // Keep the handshake: everything before the first model output of the turn.
            let model_output = text.contains("\"type\":\"assistant\"") || text.contains("\"item/");
            if model_output {
                break;
            }
            kept.push(line.to_owned());
        }
        for line in tail {
            kept.push(serde_json::json!({"dir": "out", "line": line}).to_string());
        }
        let path = out.join(format!("{provider}-usage-limit.jsonl"));
        std::fs::write(path, kept.join("\n") + "\n").unwrap();
    }
}
