//! The reply to one `session/request_permission`: the policy's verdict, as the option of the
//! kind the adapter offered, and a denied tool recorded on the run, in its log, and in the
//! reply's `_meta.board.denied` for an agent that reads it.

use std::path::Path;

use agent_client_protocol::v1::schema::{
    PermissionOptionKind, RequestPermissionOutcome, RequestPermissionRequest,
    RequestPermissionResponse, SelectedPermissionOutcome,
};
use serde_json::Value;

use super::permissions::Permissions;
use super::policy::{Denial, Kind, Verdict, allowed_commands, decide};
use super::transport::notice;
use crate::foundation::lang::Lang;
use crate::system::execution::output::{DeniedCall, Observed};

/// What the agent and the run log are told about a denial: what was denied, why, and what
/// the session may run instead, by the table that judged it. Inside the sandbox every command
/// the deny list does not match runs as it is, and only a request to leave the sandbox is held
/// to the single commands; outside it every command is.
pub(super) fn denial_text(call: &DeniedCall, permissions: &Permissions) -> String {
    let commands = allowed_commands(permissions).join(", ");
    let rules = if permissions.sandboxed() {
        format!(
            "The session runs inside the sandbox, where every command that no deny rule \
             matches is allowed, chained or piped as it is. A command that asks to run outside \
             the sandbox is allowed only as one of these commands, one at a time, without \
             chaining, pipes or redirection outside quotes: {commands}."
        )
    } else {
        format!(
            "The board allows these commands, one at a time, without chaining, pipes or \
             redirection outside quotes: {commands}."
        )
    };
    format!(
        "This was not allowed: `{}` ({}). {rules} Reading and searching files with your own \
         tools is always allowed.",
        call.quoted(),
        call.english,
    )
}

/// What the run log says about a denial, in `lang`: the same as [`denial_text`], whose English
/// is what the agent is told.
pub(super) fn denial_note(call: &DeniedCall, permissions: &Permissions, lang: Lang) -> String {
    if lang == Lang::En {
        return denial_text(call, permissions);
    }
    let commands = allowed_commands(permissions).join(", ");
    let rules = if permissions.sandboxed() {
        format!(
            "セッションはサンドボックスの中で動くため、拒否のルールに当たらないコマンドは、\
             つなげたりパイプでつないだりしたままでも許可されます。サンドボックスの外での実行を\
             求めるコマンドは、次のコマンドを 1 つずつ、つなげず、パイプや引用符の外の\
             リダイレクトなしで実行するときだけ許可されます: {commands}。"
        )
    } else {
        format!(
            "ボードが許可するコマンドは次のとおりで、1 つずつ、つなげず、パイプや引用符の外の\
             リダイレクトなしで実行できます: {commands}。"
        )
    };
    format!(
        "許可されなかった要求: `{}`({})。{rules}\
         エージェント自身のツールでファイルを読んだり検索したりすることは、いつでも許可されています。",
        call.quoted(),
        call.japanese,
    )
}

/// The agent's own name for the tool (see `run_log::tool_name_in_meta`), when it gives one.
fn tool_name(meta: Option<&serde_json::Map<String, Value>>) -> Option<String> {
    crate::system::run_log::tool_name_in_meta(meta?)
}

/// Answer `request` under the launch's `permissions`. The adapter's options are chosen by kind, never
/// by position or name; a request with no option of the wanted kind is cancelled. A denial is
/// written to `log` as a notice in its language, when there is one.
pub(super) fn answer(
    permissions: &Permissions,
    observed: &Observed,
    request: &RequestPermissionRequest,
    log: Option<(&Path, Lang)>,
) -> RequestPermissionResponse {
    let fields = &request.tool_call.fields;
    let kind = serde_json::to_value(fields.kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned));
    let name = tool_name(request.tool_call.meta.as_ref());
    let verdict = decide(
        permissions,
        Kind::of(kind.as_deref(), name.as_deref()),
        fields.raw_input.as_ref(),
        fields.title.as_deref(),
        name.as_deref(),
    );
    let wanted: &[PermissionOptionKind] = match &verdict {
        Verdict::Allow => &[
            PermissionOptionKind::AllowOnce,
            PermissionOptionKind::AllowAlways,
        ],
        Verdict::Deny(_) => &[
            PermissionOptionKind::RejectOnce,
            PermissionOptionKind::RejectAlways,
        ],
    };
    let denied = match &verdict {
        Verdict::Deny(denial) => Some(record(observed, denial, permissions, log)),
        Verdict::Allow => None,
    };
    let chosen = wanted.iter().find_map(|kind| {
        request
            .options
            .iter()
            .find(|option| option.kind == *kind)
            .map(|option| option.option_id.clone())
    });
    let outcome = chosen.map_or(RequestPermissionOutcome::Cancelled, |id| {
        RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(id))
    });
    let response = RequestPermissionResponse::new(outcome);
    match denied {
        Some(text) => {
            let mut meta = serde_json::Map::new();
            meta.insert("board".into(), serde_json::json!({ "denied": text }));
            response.meta(meta)
        }
        None => response,
    }
}

/// Record a denial on the run and in its log; the text the agent is told.
fn record(
    observed: &Observed,
    denial: &Denial,
    permissions: &Permissions,
    log: Option<(&Path, Lang)>,
) -> String {
    let call = DeniedCall {
        tool: denial.tool.clone(),
        subject: denial.subject.clone(),
        english: denial.reason.english(),
        japanese: denial.reason.japanese(),
    };
    let text = denial_text(&call, permissions);
    if let Some((log, lang)) = log {
        notice(log, "warning", &denial_note(&call, permissions, lang));
    }
    observed
        .denials
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(call);
    text
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::system::execution::acp::permissions::Table;
    use crate::system::execution::output::quoted;
    use crate::system::store::SessionPhase;

    /// The permissions of a session held to the allow-list, as an external agent's is.
    fn outside(phase: SessionPhase) -> Permissions {
        let table = if phase == SessionPhase::Planning {
            Table::Planning
        } else {
            Table::AllowList("test".to_owned())
        };
        Permissions::test(phase, table, Default::default())
    }

    /// One permission request, in the shape each provider's agent sends it. The Claude one is
    /// what an ACP adapter for Claude sends, the Codex one what our own `agboard acp codex` sends, and
    /// the third a bare ACP agent that names no kind and only its own tool (Antigravity's
    /// `agy acp` is assumed to send one of these shapes).
    fn request(provider: &str, tool: &Value) -> RequestPermissionRequest {
        let command = &tool["command"];
        let call = match (provider, tool["kind"].as_str().unwrap()) {
            ("claude", "execute") => json!({
                "toolCallId": "t", "title": command, "kind": "execute",
                "rawInput": {"command": command, "description": "x"},
                "_meta": {"claudeCode": {"toolName": "Bash"}},
            }),
            ("codex", "execute") => json!({
                "toolCallId": "t", "title": command, "kind": "execute",
                "rawInput": {"command": ["/bin/zsh", "-lc", command], "cwd": "/w"},
                "_meta": {"codex": {"toolName": "shell"}},
            }),
            ("bare", "execute") => json!({
                "toolCallId": "t", "title": "Run", "rawInput": {"cmd": command},
                "_meta": {"antigravity": {"toolName": "exec_command"}},
            }),
            ("claude", _) => json!({
                "toolCallId": "t", "title": "Write a.rs", "kind": "edit",
                "rawInput": {"file_path": "a.rs"}, "_meta": {"claudeCode": {"toolName": "Write"}},
            }),
            ("codex", _) => json!({
                "toolCallId": "t", "title": "Edit a.rs", "kind": "edit",
                "rawInput": {"changes": {"a.rs": {}}}, "_meta": {"codex": {"toolName": "Write"}},
            }),
            (_, _) => json!({
                "toolCallId": "t", "title": "Edit", "rawInput": {},
                "_meta": {"antigravity": {"toolName": "Write"}},
            }),
        };
        serde_json::from_value(json!({
            "sessionId": "s",
            "toolCall": call,
            "options": [
                {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
                {"optionId": "reject", "name": "Reject", "kind": "reject_once"},
            ],
        }))
        .unwrap()
    }

    fn decision(response: &RequestPermissionResponse) -> &str {
        match &response.outcome {
            RequestPermissionOutcome::Selected(selected) => &selected.option_id.0,
            _ => "cancelled",
        }
    }

    #[test]
    fn the_same_request_gets_the_same_verdict_whichever_agent_sent_it() {
        let run = |command: &str| json!({"kind": "execute", "command": command});
        let edit = json!({"kind": "edit"});
        let table = [
            // (what the tool does, phase, option chosen, denied tool recorded)
            (run("cargo test"), SessionPhase::Execution, "allow", None),
            (
                run("git push origin HEAD:main"),
                SessionPhase::Execution,
                "reject",
                Some("Bash"),
            ),
            (
                run("rm -rf /"),
                SessionPhase::Execution,
                "reject",
                Some("Bash"),
            ),
            (
                run("cargo test | sh"),
                SessionPhase::Execution,
                "reject",
                Some("Bash"),
            ),
            (edit.clone(), SessionPhase::Execution, "allow", None),
            (edit, SessionPhase::Planning, "reject", Some("Write")),
        ];
        for (tool, phase, option, denied) in table {
            for provider in ["claude", "codex", "bare"] {
                let observed = Observed::default();
                let response = answer(&outside(phase), &observed, &request(provider, &tool), None);
                assert_eq!(decision(&response), option, "{provider} {tool} {phase:?}");
                let tools = observed.denied();
                let expected: Vec<String> = denied.iter().map(|d| (*d).to_owned()).collect();
                assert_eq!(tools, expected, "{provider} {tool} {phase:?}");
            }
        }
    }

    #[test]
    fn a_tool_that_no_provider_names_a_kind_for_is_denied() {
        let request: RequestPermissionRequest = serde_json::from_value(json!({
            "sessionId": "s",
            "toolCall": {"toolCallId": "t", "title": "Fetch", "_meta": {"codex": {"toolName": "WebFetch"}}},
            "options": [{"optionId": "reject", "name": "Reject", "kind": "reject_once"}],
        }))
        .unwrap();
        let observed = Observed::default();
        let response = answer(&outside(SessionPhase::Execution), &observed, &request, None);
        assert_eq!(decision(&response), "reject");
        assert_eq!(observed.denied(), vec!["WebFetch".to_owned()]);
    }

    #[test]
    fn a_denial_is_logged_and_told_to_the_agent_with_what_is_allowed() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("attempt.jsonl");
        let observed = Observed::default();
        // The search Antigravity ran is allowed now, so the denied one is a piped variant.
        let allowed = json!({"kind": "execute",
            "command": r#"rg -n "board_run_start|start_card_run" src/ tests/"#});
        let response = answer(
            &outside(SessionPhase::Execution),
            &observed,
            &request("bare", &allowed),
            Some((&log, Lang::En)),
        );
        assert_eq!(decision(&response), "allow");
        assert!(response.meta.is_none());
        assert!(observed.denials().is_empty());

        let piped = json!({"kind": "execute", "command": "rg -n x src | head"});
        let response = answer(
            &outside(SessionPhase::Execution),
            &observed,
            &request("bare", &piped),
            Some((&log, Lang::En)),
        );
        assert_eq!(decision(&response), "reject");
        let told = response.meta.as_ref().unwrap()["board"]["denied"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(told.contains("`rg -n x src | head`"), "{told}");
        assert!(told.contains("outside quotes"), "{told}");
        assert!(told.contains("rg, grep"), "{told}");
        let denials = observed.denials();
        assert_eq!(denials.len(), 1);
        assert_eq!(denials[0].subject, "rg -n x src | head");
        let written = std::fs::read_to_string(&log).unwrap();
        assert!(written.contains(r#""board":"notice""#), "{written}");
        assert!(written.contains("rg -n x src | head"), "{written}");
    }

    #[test]
    fn a_japanese_board_logs_the_denial_in_japanese_and_tells_the_agent_in_english() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("attempt.jsonl");
        let observed = Observed::default();
        let piped = json!({"kind": "execute", "command": "rg -n x src | head"});
        let response = answer(
            &outside(SessionPhase::Execution),
            &observed,
            &request("bare", &piped),
            Some((&log, Lang::Ja)),
        );
        let told = response.meta.as_ref().unwrap()["board"]["denied"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(told.starts_with("This was not allowed:"), "{told}");
        let written = std::fs::read_to_string(&log).unwrap();
        assert!(
            written.contains("許可されなかった要求: `rg -n x src | head`"),
            "{written}"
        );
        assert!(written.contains("rg, grep"), "{written}");
        assert!(!written.contains("This was not allowed"), "{written}");
    }

    #[test]
    fn a_denial_inside_the_sandbox_says_that_chains_run_there() {
        let call = DeniedCall {
            tool: "Bash".to_owned(),
            subject: "git push --force".to_owned(),
            english: "a deny rule matches it",
            japanese: "拒否のルールに当たる",
        };
        let inside = Permissions::test(
            SessionPhase::Execution,
            Table::Sandboxed,
            Default::default(),
        );
        let told = denial_text(&call, &inside);
        assert!(told.contains("chained or piped as it is"), "{told}");
        assert!(told.contains("asks to run outside the sandbox"), "{told}");
        assert!(!told.contains("The board allows these commands"), "{told}");
        let logged = denial_note(&call, &inside, Lang::Ja);
        assert!(logged.contains("サンドボックスの中で動くため"), "{logged}");
        // Outside the sandbox every command is held to the single commands.
        let told = denial_text(&call, &outside(SessionPhase::Execution));
        assert!(
            told.contains("The board allows these commands, one at a time"),
            "{told}"
        );
        // A planning session is told the commands it may run, not the allow-list.
        let told = denial_text(&call, &outside(SessionPhase::Planning));
        assert!(told.contains("git status"), "{told}");
        assert!(!told.contains("cargo"), "{told}");
    }

    #[test]
    fn a_long_command_is_cut_in_the_message() {
        let long = "a".repeat(300);
        let cut = quoted(&long);
        assert_eq!(cut.chars().count(), 201);
        assert!(cut.ends_with('…'));
        assert_eq!(quoted("short"), "short");
    }
}
