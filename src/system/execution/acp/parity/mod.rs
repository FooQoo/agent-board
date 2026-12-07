//! The regression suite of our own ACP agents: every recorded session (`tests/fixtures/acp`)
//! is replayed as the CLI of our agent, the board's ACP client is connected to the agent over
//! a tapped in-memory transport, and what the run leaves behind is checked: the events of the
//! log, the tools that were denied, how many turns ended, the session id, and whether a usage
//! limit was hit.
//!
//! Breaking the agent (its mapping of an item, its turn end, its permission forwarding)
//! changes what the run leaves behind, so it fails here although no fixture was touched.

mod run;

use std::path::{Path, PathBuf};

use self::run::{Action, Outcome};
use crate::system::scheduler::Provider;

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

/// What a run of `scenario` must have left behind.
fn problems(scenario: &Scenario, outcome: &Outcome) -> Vec<String> {
    let mut found = Vec::new();
    if outcome.events.is_empty() {
        found.push("the log has no events".to_owned());
    }
    if outcome.session.is_none() {
        found.push("no session id was learned".to_owned());
    }
    match scenario.name {
        // A turn that failed on the usage limit ends the session as a failed run, which is
        // queued for later.
        "usage-limit" => {
            if !outcome.rate_limited {
                found.push("the usage limit was not reported".to_owned());
            }
        }
        // A cancelled turn ends as a stop reason; whether it counts is not the point here.
        "cancel-mid-turn" => {}
        _ => {
            if outcome.turns_ended == 0 {
                found.push("no turn ended".to_owned());
            }
            if outcome.rate_limited {
                found.push("a usage limit was reported".to_owned());
            }
        }
    }
    found.extend(usage_problems(scenario, outcome));
    if scenario.name == "denied-command"
        && scenario.provider == Provider::ClaudeCode
        && outcome.denied.is_empty()
    {
        found.push("the denied command was not recorded".to_owned());
    }
    found
}

/// What is wrong with the usage the board heard. Every recorded session that reached the model
/// reports one, the cancelled turn included: Claude with the cost in USD, Codex without a cost.
/// A session refused at the usage limit reports none, and the attempt simply has no usage. A resumed Codex thread counts only what this session used, not the earlier sessions'.
fn usage_problems(scenario: &Scenario, outcome: &Outcome) -> Vec<String> {
    if scenario.name == "usage-limit" {
        return Vec::new();
    }
    let Some(usage) = &outcome.usage else {
        return vec!["no usage was heard".to_owned()];
    };
    let mut found = Vec::new();
    if usage.tokens.total() == 0 {
        found.push(format!("the usage counts no tokens: {usage:?}"));
    }
    let priced = usage.cost.as_ref().is_some_and(|c| c.currency == "USD");
    if priced != (scenario.provider == Provider::ClaudeCode) {
        found.push(format!(
            "the cost is not as the provider reports it: {usage:?}"
        ));
    }
    if scenario.provider == Provider::Codex && scenario.name == "resume" && usage.tokens.output != 7
    {
        found.push(format!(
            "the resumed thread counts earlier sessions: {usage:?}"
        ));
    }
    found
}

fn check(scenario: &Scenario) {
    let path = fixture(scenario.provider, scenario.name);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let outcome = runtime.block_on(run::adapter(
        scenario.provider,
        &path,
        scenario.resume,
        scenario.action,
    ));
    let found = problems(scenario, &outcome);
    assert!(
        found.is_empty(),
        "{:?} {}: {}\nthe run, raw:\n{}",
        scenario.provider,
        scenario.name,
        found.join("; "),
        outcome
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
