//! Hook templates infer the project from the hook's working directory and
//! carry no runtime or machine-specific values.

use serde_json::Value;

/// The main text and every topic: the whole Skill.
fn full_skill() -> String {
    let mut text = board_core::skills::MAIN_SKILL.to_string();
    for (_, topic) in board_core::skills::TOPICS {
        text.push_str(topic);
    }
    text
}

fn claude() -> Value {
    serde_json::from_str(include_str!("../plugins/agboard/hooks/claude.json")).unwrap()
}

fn codex() -> Value {
    serde_json::from_str(include_str!("../plugins/agboard/hooks/codex.json")).unwrap()
}

/// Every `(event, handler)` of a template.
fn handlers(template: &Value) -> Vec<(String, Value)> {
    let mut found = Vec::new();
    for (event, entries) in template["hooks"].as_object().unwrap() {
        for entry in entries.as_array().unwrap() {
            for hook in entry["hooks"].as_array().unwrap() {
                found.push((event.clone(), hook.clone()));
            }
        }
    }
    found
}

fn command(hook: &Value) -> &str {
    hook["command"].as_str().unwrap()
}

/// Whether a handler runs the Lamp hook rather than the board's own hook.
fn is_lamp(hook: &Value) -> bool {
    command(hook).starts_with("agboard lamp ")
}

/// The board's own handlers, the Lamp ones left out.
fn board_handlers(template: &Value) -> Vec<(String, Value)> {
    handlers(template)
        .into_iter()
        .filter(|(_, hook)| !is_lamp(hook))
        .collect()
}

#[test]
fn templates_cover_the_documented_events() {
    let mut claude_events: Vec<String> =
        board_handlers(&claude()).into_iter().map(|h| h.0).collect();
    claude_events.sort();
    assert_eq!(
        claude_events,
        ["PostToolUse", "PostToolUseFailure", "SessionStart", "Stop"]
    );
    let mut codex_events: Vec<String> = board_handlers(&codex()).into_iter().map(|h| h.0).collect();
    codex_events.sort();
    assert_eq!(codex_events, ["PostToolUse", "SessionStart", "Stop"]);
}

#[test]
fn every_template_command_uses_cwd_resolution_and_is_fixed() {
    for (agent, template) in [("claude", claude()), ("codex", codex())] {
        for (event, hook) in board_handlers(&template) {
            assert_eq!(
                command(&hook),
                format!("agboard hook --agent {agent}"),
                "{agent} {event}"
            );
            assert_eq!(hook["type"], "command");
            assert_eq!(hook["timeout"], 10, "{agent} {event}");
            if agent == "codex" && event != "Stop" {
                assert_eq!(hook["additionalContextLimit"], 0, "{event}");
            } else {
                assert!(
                    hook.get("additionalContextLimit").is_none(),
                    "{agent} {event}"
                );
            }
            for forbidden in [
                "PROJECT_NAME",
                "session_id",
                "sessionId",
                "$",
                "`",
                ";",
                "&",
                "|",
                "<",
                ">",
                "\n",
            ] {
                assert!(
                    !command(&hook).contains(forbidden),
                    "{agent} {event} contains {forbidden:?}"
                );
            }
        }
    }
}

/// The Lamp hook runs on every event that changes what a chat shows, in the background, so it
/// never holds the agent up. Codex ends a session or an interrupt right away, so those two run
/// in the foreground with a short limit, and the hook never starts a server on them.
#[test]
fn the_lamp_hook_runs_in_the_background_on_every_chat_event() {
    for (agent, template, expected) in [
        (
            "claude",
            claude(),
            &[
                "Elicitation",
                "Interrupt",
                "Notification",
                "PermissionDenied",
                "PermissionRequest",
                "PostToolUse",
                "PostToolUseFailure",
                "PreToolUse",
                "SessionEnd",
                "Stop",
                "StopFailure",
                "SubagentStart",
                "SubagentStop",
                "UserPromptSubmit",
            ][..],
        ),
        (
            "codex",
            codex(),
            &[
                "Interrupt",
                "PermissionRequest",
                "PostToolUse",
                "PreToolUse",
                "SessionEnd",
                "Stop",
                "SubagentStart",
                "SubagentStop",
                "UserPromptSubmit",
            ][..],
        ),
    ] {
        let lamp: Vec<_> = handlers(&template)
            .into_iter()
            .filter(|(_, hook)| is_lamp(hook))
            .collect();
        let mut events: Vec<&str> = lamp.iter().map(|(event, _)| event.as_str()).collect();
        events.sort();
        assert_eq!(events, expected, "{agent}");
        for (event, hook) in &lamp {
            assert_eq!(
                command(hook),
                format!("agboard lamp hook --agent {agent}"),
                "{agent} {event}"
            );
            let foreground =
                agent == "codex" && matches!(event.as_str(), "Interrupt" | "SessionEnd");
            if foreground {
                assert!(hook.get("async").is_none(), "{agent} {event}");
                assert_eq!(hook["timeout"], 3, "{agent} {event}");
            } else {
                assert_eq!(hook["async"], true, "{agent} {event}");
                assert_eq!(hook["timeout"], 10, "{agent} {event}");
            }
        }
    }
}

#[test]
fn templates_hold_no_personal_or_machine_specific_paths() {
    for text in [
        include_str!("../plugins/agboard/hooks/claude.json"),
        include_str!("../plugins/agboard/hooks/codex.json"),
        include_str!("../plugins/agboard/README.md"),
    ] {
        for personal in [
            "/Users/",
            "/home/",
            "C:\\Users",
            "target/debug",
            "target/release",
        ] {
            assert!(!text.contains(personal), "found {personal}");
        }
    }
}

#[test]
fn the_skill_sends_an_unbound_folder_to_the_users_own_setup_run() {
    let text = board_core::skills::MAIN_SKILL;
    assert!(
        text.contains("folder_unbound"),
        "the Skill omits folder_unbound"
    );
    assert!(text.contains("agboard setup"), "the Skill omits setup");
    assert!(!text.contains("agboard connect"), "the Skill names connect");
    let skill = board_core::skills::MAIN_SKILL;
    assert!(
        skill.contains("never run it"),
        "the Skill must not run setup itself"
    );
    assert!(
        skill.contains("confirm in a terminal"),
        "the Skill must say setup asks the user in a terminal"
    );
    // The Skill never offers the options that skip the user's confirmation.
    for forbidden in ["setup --yes", "setup --json", "update --yes"] {
        assert!(!skill.contains(forbidden), "found {forbidden}");
    }
}

#[test]
fn the_skill_plans_first_and_sends_only_when_the_user_says_so() {
    let skill = &full_skill();
    // A request is accepted first, then becomes a plan on the board before any question.
    assert!(
        skill.contains("## Accept a request") && skill.contains("message accept"),
        "the Skill must teach accepting a request"
    );
    assert!(
        skill.contains("put the plan in the Backlog") && skill.contains("--backlog"),
        "the Skill must register a plan-only request in the Backlog"
    );
    // Questions that change the plan come after the plan is placed; the send comes after.
    assert!(
        skill.contains("**Ask what you cannot settle.**")
            && skill.contains("**Send only when the user tells you to.**")
            && skill.find("**Ask what you cannot settle.**")
                < skill.find("**Send only when the user tells you to.**"),
        "the Skill must ask before it sends"
    );
    // Once the work runs, only four cases call the user.
    for case in [
        "**Intent**",
        "**Preference**",
        "**cannot be undone**",
        "**scope**",
    ] {
        assert!(skill.contains(case), "the Skill omits the case {case}");
    }
}

#[test]
fn the_skill_asks_before_planning_when_plan_or_execution_is_unclear() {
    let skill = &full_skill();
    assert!(
        skill.contains(
            "it is unclear which of the two the request asks for, ask with `message ask`"
        ),
        "the Skill must ask when it is unclear whether a request asks for a plan or for the work"
    );
    assert!(
        !skill.contains("Do not ask the person what they meant by a request"),
        "the Skill must not forbid asking about the scope of a request"
    );
    assert!(
        skill.contains("You never take work from `backlog`"),
        "the Skill must say an agent never takes work from the Backlog"
    );
    assert!(
        !skill.contains("AI draft") && !skill.contains("start it yourself"),
        "the Skill must not describe AI drafts any more"
    );
}

#[test]
fn the_skill_asks_on_the_board_and_in_the_chat() {
    let skill = &full_skill();
    assert!(
        skill.contains("Every question goes on the board with `message ask`, never only in chat"),
        "every question must go to the board"
    );
    assert!(
        skill.contains("Outside an orchestrator chat, do not use your agent's question tool"),
        "the Skill must keep the agent's question tool out of a conversation"
    );
    assert!(
        skill.contains("## An orchestrator chat asks in the chat")
            && skill.contains("Ask with AskUserQuestion, the chat's choice question"),
        "an orchestrator chat must ask its own questions with the chat's choice question"
    );
    assert!(
        skill.contains("It does not cover the questions of the agents of the cards"),
        "the questions of the cards' agents must stay on the board"
    );
    assert!(
        skill.contains("show the question in the chat as plain text"),
        "the question must be shown in the chat as plain text"
    );
    assert!(
        skill.contains("never ask the same question again in the other place"),
        "an answered question must not be asked again in the other channel"
    );
    assert!(
        skill.contains("in the language the user speaks with you"),
        "chat replies must follow the user's language"
    );
    assert!(
        skill.contains("message answer <Q-id> --actor human --via chat"),
        "a chat answer must be written back to the board"
    );
    assert!(
        skill.contains("may I...?") && skill.contains("re-read your reply"),
        "permission questions and the end-of-turn check must be named"
    );
    assert!(
        skill.contains("turn-end checklist"),
        "the work loop must point at the turn-end checklist"
    );
    assert!(skill.contains("question_answered"));
    assert!(
        skill.contains("message wait <Q-id>"),
        "the Skill must wait again after a timeout"
    );
    assert!(
        skill.contains("Never ask the same questions a second time"),
        "a re-wait must not ask again"
    );
}
