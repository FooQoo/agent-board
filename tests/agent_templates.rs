//! Hook templates run the plugin's launcher, infer the project from the hook's
//! working directory, and carry no runtime or machine-specific values.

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

/// What a handler hands the launcher: `agboard <these>`, or `None` for the
/// session-start script.
fn command(hook: &Value) -> Option<String> {
    let line = hook["command"].as_str().unwrap();
    let (_, args) = line.rsplit_once("/scripts/agboard\" ")?;
    Some(format!("agboard {args}"))
}

/// Whether a handler runs the Lamp hook rather than the board's own hook.
fn is_lamp(hook: &Value) -> bool {
    command(hook).is_some_and(|line| line.starts_with("agboard lamp "))
}

/// The board's own handlers, the Lamp and session-start ones left out.
fn board_handlers(template: &Value) -> Vec<(String, Value)> {
    handlers(template)
        .into_iter()
        .filter(|(_, hook)| command(hook).is_some() && !is_lamp(hook))
        .collect()
}

#[test]
fn templates_cover_the_documented_events() {
    let mut claude_events: Vec<String> =
        board_handlers(&claude()).into_iter().map(|h| h.0).collect();
    claude_events.sort();
    assert_eq!(
        claude_events,
        ["PostToolUse", "PostToolUseFailure", "SessionStart"]
    );
    let mut codex_events: Vec<String> = board_handlers(&codex()).into_iter().map(|h| h.0).collect();
    codex_events.sort();
    assert_eq!(codex_events, ["PostToolUse", "SessionStart"]);
}

#[test]
fn every_template_command_uses_cwd_resolution_and_is_fixed() {
    for (agent, template) in [("claude", claude()), ("codex", codex())] {
        for (event, hook) in board_handlers(&template) {
            let line = command(&hook).unwrap();
            assert_eq!(
                line,
                format!("agboard hook --agent {agent}"),
                "{agent} {event}"
            );
            assert_eq!(hook["type"], "command");
            assert_eq!(hook["timeout"], 10, "{agent} {event}");
            if agent == "codex" {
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
                    !line.contains(forbidden),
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
                command(hook).unwrap(),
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
fn session_start_downloads_in_the_background_before_the_progress_table() {
    for (agent, template) in [("claude", claude()), ("codex", codex())] {
        let starts: Vec<_> = handlers(&template)
            .into_iter()
            .filter(|(_, hook)| command(hook).is_none())
            .collect();
        assert_eq!(starts.len(), 1, "{agent}");
        let (event, hook) = &starts[0];
        assert_eq!(event, "SessionStart", "{agent}");
        let line = hook["command"].as_str().unwrap();
        assert!(
            line.ends_with(&format!("/scripts/session-start\" {agent}")),
            "{line}"
        );
        assert_eq!(hook["async"], true, "{agent}");
        assert_eq!(hook["timeout"], 180, "{agent}");
    }
}

#[test]
fn the_skill_sends_an_unbound_folder_to_the_user() {
    let text = board_core::skills::MAIN_SKILL;
    assert!(
        text.contains("folder_unbound"),
        "the Skill omits folder_unbound"
    );
    assert!(!text.contains("agboard connect"), "the Skill names connect");
    assert!(
        text.contains("Never create or bind a project"),
        "the Skill must leave the project to the user"
    );
    // Access to the shared folder is the user's step, through the board skill.
    assert!(
        text.contains("/agboard:board access"),
        "the Skill omits the access step"
    );
    assert!(
        text.contains("Do not run `agboard setup`"),
        "the Skill must not run setup"
    );
    for forbidden in ["setup --yes", "setup --json", "agboard update"] {
        assert!(!text.contains(forbidden), "found {forbidden}");
    }
}

#[test]
fn the_skill_plans_first_and_sends_only_when_the_user_says_so() {
    let skill = &full_skill();
    // A plan-only request becomes a plan on the board before any question.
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
            "decide whether it asks for the plan only (Backlog) or for the work to be carried out (Todo), and when that is unclear ask in the chat"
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
fn the_skill_asks_in_the_chat_and_not_on_the_board() {
    let skill = &full_skill();
    assert!(
        skill.contains("The board takes no questions: ask in this chat"),
        "questions must go to the chat"
    );
    assert!(
        skill.contains("AskUserQuestion"),
        "the Skill must name the chat's choice question"
    );
    assert!(
        skill.contains("may I...?"),
        "permission questions must be named"
    );
    assert!(
        skill.contains("in the language the user speaks with you"),
        "chat replies must follow the user's language"
    );
    for removed in ["message ask", "message wait", "message answer"] {
        assert!(!skill.contains(removed), "the Skill names {removed}");
    }
}
