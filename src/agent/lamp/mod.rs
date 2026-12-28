//! The Lamp hook, `agboard lamp hook --agent <name>`: reads what an agent reports on stdin and
//! sends it to the board's Lamp. It never prints, never fails, and never holds the agent up for
//! long: the plugin runs it in the background, and it gives up as soon as the server does not
//! answer.
//!
//! Only a chat's name, its folder, a tool name, a subagent type, and the state are sent; prompts,
//! commands, and answers never leave the agent (see [`contract::Reading`]).

mod claude;
mod codex;
mod contract;
mod project;
mod records;
mod shared;

use std::io::Read;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::domain::lamp::Event;
use crate::foundation::local_server::LAMP_EVENTS_PATH;
use crate::interact::notify::post_json;
use crate::paths;
use contract::Agent;

/// The supported agents.
const ALL: &[&dyn Agent] = &[&claude::Claude, &codex::Codex];

/// How long one post may take: connect, send, and the reply.
const POST_TIMEOUT: Duration = Duration::from_millis(500);
/// How long the hook waits for a server it has just started.
const START_WAIT: Duration = Duration::from_secs(5);
const START_POLL: Duration = Duration::from_millis(200);

/// What one hook call asks the board to do.
#[derive(Debug, Default)]
struct Report {
    event: Option<Event>,
    /// Whether this call may start the server. Not for events the agent waits for, such as the
    /// end of a session or an interrupt.
    may_start: bool,
}

/// Runs the hook of the agent named `name` (`claude` or `codex`) on the payload in `input`,
/// for the server of `data_dir`. Every failure is silent.
pub fn run(name: &str, input: &mut dyn Read, data_dir: &Path) {
    // Taken first: reading the title takes time, and `at` orders the events.
    let at = now_ms();
    let Some(agent) = ALL.iter().find(|agent| agent.name() == name) else {
        return;
    };
    let mut text = String::new();
    if input.read_to_string(&mut text).is_err() {
        return;
    }
    // Windows PowerShell puts a byte order mark in front of what it hands over.
    let text = text.trim_start_matches('\u{feff}');
    let Ok(payload) = serde_json::from_str::<Value>(text) else {
        return;
    };
    if let Some(mut report) = report(*agent, &payload, at) {
        if let Some(event) = report.event.as_mut() {
            let folder = payload
                .get("cwd")
                .and_then(Value::as_str)
                .unwrap_or_default();
            event.board_project = project::board_project(&data_dir.join("shared"), folder);
        }
        send(data_dir, &report);
    }
}

fn report(agent: &dyn Agent, payload: &Value, at: u64) -> Option<Report> {
    let reading = agent.read(payload)?;
    Some(Report {
        event: contract::event(agent, &reading, payload, at),
        may_start: !reading.signal.must_be_quick(),
    })
}

fn send(data_dir: &Path, report: &Report) {
    let Some(event) = &report.event else {
        return;
    };
    let Ok(body) = serde_json::to_string(event) else {
        return;
    };
    if post(data_dir, &body).is_some() {
        return;
    }
    if !report.may_start || !crate::autostart::enabled() {
        return;
    }
    // No server answers: start one, as the board's own hook does, and give it a moment.
    crate::autostart::start_in_background(data_dir, None);
    let deadline = Instant::now() + START_WAIT;
    while Instant::now() < deadline {
        std::thread::sleep(START_POLL);
        if post(data_dir, &body).is_some() {
            return;
        }
    }
}

/// Posts `body` to the server `serve.json` names. The status code, or `None` when there is no
/// server or it does not answer in time.
fn post(data_dir: &Path, body: &str) -> Option<u16> {
    let info = paths::read_serve_info_in(data_dir)?;
    post_json(info.port, LAMP_EVENTS_PATH, body, POST_TIMEOUT)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The contract: every agent gives every signal, and nothing it must keep to itself.
#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::domain::lamp::{Reason, State, SubagentStatus};

    /// Everything private an agent might send, on top of each sample.
    fn with_secrets(mut sample: Value) -> Value {
        for key in [
            "prompt",
            "message",
            "last_assistant_message",
            "tool_response",
            "error_details",
            "description",
            "agent_transcript_path",
        ] {
            sample[key] = json!("SECRET");
        }
        sample["tool_input"] = json!({ "command": "SECRET", "description": "SECRET" });
        sample["cwd"] = json!("/x/shop");
        sample
    }

    /// Each agent's own words for: open, think, tool, permission, reply, finish,
    /// interrupt, close, subagent start, and subagent stop.
    fn samples(agent: &str) -> [Value; 10] {
        let ask = match agent {
            "claude" => "AskUserQuestion",
            "codex" => "request_user_input",
            other => panic!("give {other} its samples"),
        };
        let e = |name: &str| json!({ "hook_event_name": name, "session_id": "s" });
        let tool = |name: &str, tool: &str| json!({ "hook_event_name": name, "session_id": "s", "tool_name": tool });
        let sub = |name: &str| json!({ "hook_event_name": name, "session_id": "s", "agent_id": "a", "agent_type": "Explore" });
        [
            e("SessionStart"),
            e("UserPromptSubmit"),
            tool("PreToolUse", "Bash"),
            tool("PermissionRequest", "Bash"),
            tool("PreToolUse", ask),
            e("Stop"),
            e("Interrupt"),
            e("SessionEnd"),
            sub("SubagentStart"),
            sub("SubagentStop"),
        ]
        .map(with_secrets)
    }

    #[test]
    fn a_card_means_the_same_for_every_agent() {
        for agent in ALL {
            let name = agent.name();
            let reports = samples(name).map(|s| report(*agent, &s, 7).expect(name));
            assert!(reports[0].event.is_none(), "{name}");
            let shown: Vec<_> = reports[1..8]
                .iter()
                .map(|r| r.event.as_ref().expect(name))
                .map(|e| (e.state.unwrap(), e.reason, e.detail.as_deref()))
                .collect();
            assert_eq!(
                shown,
                [
                    (State::Working, Some(Reason::Thinking), None),
                    (State::Working, Some(Reason::Tool), Some("Bash")),
                    (State::Waiting, Some(Reason::Permission), Some("Bash")),
                    (State::Waiting, Some(Reason::Reply), None),
                    (State::Done, None, None),
                    (State::Done, Some(Reason::Interrupted), None),
                    (State::Ended, None, None),
                ],
                "{name}"
            );
            let statuses: Vec<_> = reports[8..]
                .iter()
                .map(|r| r.event.as_ref().unwrap().subagent.clone().expect(name))
                .map(|s| (s.id, s.kind, s.status))
                .collect();
            let explore = |status| ("a".to_owned(), "Explore".to_owned(), status);
            assert_eq!(
                statuses,
                [
                    explore(SubagentStatus::Running),
                    explore(SubagentStatus::Stopped)
                ]
            );
        }
    }

    #[test]
    fn no_agent_sends_conversation_or_tool_input() {
        for agent in ALL {
            for sample in samples(agent.name()) {
                let Some(event) = report(*agent, &sample, 7).unwrap().event else {
                    continue;
                };
                let sent = serde_json::to_string(&event).unwrap();
                assert!(!sent.contains("SECRET"), "{}: {sent}", agent.name());
                assert_eq!(
                    (event.source.as_str(), event.session.as_str()),
                    (agent.source(), "s")
                );
                assert_eq!(
                    (event.project.as_deref(), event.at),
                    (Some("shop"), Some(7))
                );
            }
        }
    }

    #[test]
    fn hooks_the_agent_waits_for_never_start_the_server() {
        for agent in ALL {
            let quick = samples(agent.name()).map(|s| !report(*agent, &s, 7).unwrap().may_start);
            let expected = [
                false, false, false, false, false, false, true, true, false, false,
            ];
            assert_eq!(quick, expected, "{}", agent.name());
        }
    }

    #[test]
    fn work_inside_a_subagent_says_so() {
        for agent in ALL {
            let mut sample = samples(agent.name())[2].clone();
            sample["agent_id"] = json!("a");
            let event = report(*agent, &sample, 7).unwrap().event.unwrap();
            assert_eq!(event.agent.as_deref(), Some("a"));
        }
    }

    #[test]
    fn what_no_one_can_read_is_dropped() {
        for agent in ALL {
            for broken in [
                json!([]),
                json!({ "hook_event_name": "Stop" }),
                json!({ "hook_event_name": "Nonsense", "session_id": "s" }),
                json!({ "hook_event_name": "SubagentStart", "session_id": "s", "agent_id": "a", "agent_type": "" }),
            ] {
                assert!(report(*agent, &broken, 7).is_none(), "{broken}");
            }
        }
    }

    #[test]
    fn agents_have_names_and_sources_of_their_own() {
        for (i, agent) in ALL.iter().enumerate() {
            for other in &ALL[i + 1..] {
                assert_ne!(agent.name(), other.name());
                assert_ne!(agent.source(), other.source());
            }
        }
    }

    #[test]
    fn frequent_signals_do_not_look_for_the_name() {
        struct Slow;
        impl Agent for Slow {
            fn name(&self) -> &'static str {
                "slow"
            }
            fn source(&self) -> &'static str {
                "slow"
            }
            fn read(&self, payload: &Value) -> Option<contract::Reading> {
                claude::Claude.read(payload)
            }
            fn title(&self, _: &Value) -> Option<String> {
                Some("Name".into())
            }
        }
        let named = |name: &str| {
            let payload =
                json!({ "hook_event_name": name, "session_id": "s", "tool_name": "Bash" });
            report(&Slow, &payload, 7)
                .unwrap()
                .event
                .unwrap()
                .title
                .is_some()
        };
        assert!(named("UserPromptSubmit") && named("PermissionRequest") && named("Stop"));
        assert!(!named("PreToolUse") && !named("PostToolUse"));
    }

    #[test]
    fn without_a_server_the_hook_returns_quietly() {
        let dir = tempfile::tempdir().unwrap();
        let mut input =
            r#"{"hook_event_name":"UserPromptSubmit","session_id":"s","cwd":"/x/app"}"#.as_bytes();
        let start = Instant::now();
        run("claude", &mut input, dir.path());
        // The library never starts a server, so nothing is waited for.
        assert!(start.elapsed() < START_WAIT);
        let mut nonsense = "not json".as_bytes();
        run("claude", &mut nonsense, dir.path());
        run("someone", &mut "{}".as_bytes(), dir.path());
    }
}
