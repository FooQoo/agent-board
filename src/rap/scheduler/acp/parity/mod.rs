//! The parity suite: every recorded session (`tests/fixtures/acp`) is run through the
//! hand-written driver of its provider and through our own ACP agent with the board's ACP
//! client, and the two must leave the same behind: the neutral log events, the tools that
//! were denied, how many turns ended, the session id, and whether a usage limit was hit.
//!
//! A difference is a failure unless `allow` lists it with its reason. Breaking the agent
//! (its mapping of an item, its turn end, its permission forwarding) changes what the second
//! run leaves behind, so it fails here although no fixture was touched.

mod allow;
mod run;

use std::path::{Path, PathBuf};

use self::run::{Action, Outcome};
use crate::rap::runlog::{LogEvent, LogKind};
use crate::rap::scheduler::Provider;

/// One scenario of a provider: the fixture, what the board does mid-turn, and the session
/// that is resumed.
struct Scenario {
    provider: Provider,
    name: &'static str,
    action: Action,
    resume: Option<&'static str>,
}

fn fixture(provider: Provider, name: &str) -> PathBuf {
    let dir = match provider {
        Provider::Codex => "codex",
        Provider::ClaudeCode | Provider::External(_) => "claude",
    };
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/acp")
        .join(dir)
        .join(format!("{name}.jsonl"))
}

/// One event, as a line that does not depend on numbering or time.
fn project(event: &LogEvent) -> String {
    let mut parts = vec![format!("{:?}", event.kind)];
    if let Some(status) = event.status {
        parts.push(format!("{status:?}"));
    }
    if let Some(text) = &event.text {
        parts.push(format!("text={}", text.trim()));
    }
    if let Some(tool) = &event.tool {
        parts.push(format!("tool={} input={}", tool.name, tool.input));
    }
    if let Some(result) = &event.result {
        parts.push(format!(
            "output={} error={}",
            result.output.trim(),
            result.is_error
        ));
    }
    parts.join(" | ")
}

fn is_noise(event: &LogEvent) -> bool {
    // A status line that only marks the turn is the same on both sides; kept.
    matches!(event.kind, LogKind::Status) && event.status.is_none()
}

fn lines(outcome: &Outcome) -> Vec<String> {
    outcome
        .events
        .iter()
        .filter(|e| !is_noise(e))
        .map(project)
        .collect()
}

/// What differs between the two runs, after the allowed differences are taken out.
fn differences(scenario: &Scenario, legacy: &Outcome, adapter: &Outcome) -> Vec<String> {
    let (provider, name) = (scenario.provider, scenario.name);
    let mut found = Vec::new();
    let (mut left, mut right) = (lines(legacy), lines(adapter));
    allow::events(provider, name, &mut left, &mut right);
    if left != right {
        found.push(format!(
            "events differ:\nlegacy:  {left:#?}\nadapter: {right:#?}"
        ));
    }
    if legacy.denied != adapter.denied {
        found.push(format!(
            "denied tools: legacy {:?}, adapter {:?}",
            legacy.denied, adapter.denied
        ));
    }
    if allow::turns_differ(provider, name, legacy, adapter) {
        found.push(format!(
            "turns ended: legacy {}, adapter {}",
            legacy.turns_ended, adapter.turns_ended
        ));
    }
    let resumed = scenario.resume.is_some();
    if allow::session_differs(provider, name, resumed, legacy, adapter) {
        found.push(format!(
            "session id: legacy {:?}, adapter {:?}",
            legacy.session, adapter.session
        ));
    }
    if allow::limit_differs(provider, name, legacy, adapter) {
        found.push(format!(
            "usage limit: legacy {}, adapter {}",
            legacy.rate_limited, adapter.rate_limited
        ));
    }
    found
}

fn check(scenario: &Scenario) {
    let path = fixture(scenario.provider, scenario.name);
    let legacy = run::legacy(scenario.provider, &path);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let adapter = runtime.block_on(run::adapter(
        scenario.provider,
        &path,
        scenario.resume,
        scenario.action,
    ));
    let found = differences(scenario, &legacy, &adapter);
    assert!(
        found.is_empty(),
        "{:?} {}: not allowed by `allow`:\n{}\nthe adapter run, raw:\n{}",
        scenario.provider,
        scenario.name,
        found.join("\n"),
        adapter
            .raw
            .iter()
            .map(|l| l.chars().take(240).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    );
}

macro_rules! scenarios {
    ($($test:ident: $provider:ident, $name:literal, $action:expr, $resume:expr;)*) => {
        $(#[test] fn $test() {
            check(&Scenario {
                provider: Provider::$provider,
                name: $name,
                action: $action,
                resume: $resume,
            });
        })*
    };
}

scenarios! {
    claude_simple_edit: ClaudeCode, "simple-edit", Action::Nothing, None;
    claude_allowed_command: ClaudeCode, "allowed-command", Action::Nothing, None;
    claude_denied_command: ClaudeCode, "denied-command", Action::Nothing, None;
    claude_awaiting_answer: ClaudeCode, "awaiting-answer", Action::Nothing, None;
    claude_note_mid_turn: ClaudeCode, "note-mid-turn", Action::Note("Also create extra.txt holding the line: NOTE"), None;
    claude_cancel_mid_turn: ClaudeCode, "cancel-mid-turn", Action::Cancel, None;
    claude_resume: ClaudeCode, "resume", Action::Nothing, Some("<SESSION-1>");
    claude_usage_limit: ClaudeCode, "usage-limit", Action::Nothing, None;
    codex_simple_edit: Codex, "simple-edit", Action::Nothing, None;
    codex_allowed_command: Codex, "allowed-command", Action::Nothing, None;
    codex_denied_command: Codex, "denied-command", Action::Nothing, None;
    codex_awaiting_answer: Codex, "awaiting-answer", Action::Nothing, None;
    codex_note_mid_turn: Codex, "note-mid-turn", Action::Note("Also create extra.txt holding the line: NOTE"), None;
    codex_cancel_mid_turn: Codex, "cancel-mid-turn", Action::Cancel, None;
    codex_resume: Codex, "resume", Action::Nothing, Some("<SESSION-1>");
    codex_usage_limit: Codex, "usage-limit", Action::Nothing, None;
}
