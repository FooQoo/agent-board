//! Claude Code over stream-json: `claude -p` with JSON user messages on stdin.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;

use serde_json::Value;

use super::{Attach, LaunchMode, LiveDriver};
use crate::rap::scheduler::idle::{Process, close_when_idle};
use crate::rap::scheduler::live::{
    ClaudeDialect, Kind, LiveInput, build_live_command, exited_clean, now_millis, user_message,
};
use crate::rap::scheduler::output::Observed;
use crate::rap::scheduler::providers::{
    ProviderCommand, build_provider_command, extract_session_id,
};
use crate::rap::scheduler::runner::{
    LaunchRequest, parse_permission_denials, parse_rate_limit_until,
};
use crate::rap::scheduler::{Provider, build_request_plan_command};

pub(super) struct ClaudeDriver;

impl LiveDriver for ClaudeDriver {
    fn command(&self, request: &LaunchRequest, mode: &LaunchMode<'_>) -> ProviderCommand {
        match mode {
            LaunchMode::Live => build_live_command(request),
            LaunchMode::OneShot { prompt } => build_provider_command(request, prompt),
            LaunchMode::RequestPlan { brief, data_dir } => build_request_plan_command(
                Provider::ClaudeCode,
                request.claim.native_id.as_deref(),
                &request.claim.workspace,
                data_dir,
                brief,
            ),
        }
    }

    fn attach(&self, attach: Attach<'_>) -> Option<JoinHandle<()>> {
        let Attach {
            child,
            request,
            prompt,
            hub,
            observed,
            done,
            ..
        } = attach;
        let input = LiveInput::new(child.stdin.take()?, Arc::new(ClaudeDialect));
        input.write_line(&user_message(prompt)).ok()?;
        hub.register(request.claim.work_id.0, input.clone());
        let process = Process::of(child.id());
        Some(std::thread::spawn(move || {
            close_when_idle(&input, &observed, &done, &process);
        }))
    }

    fn track_turns(&self, observed: &Observed, line: &str) {
        // Most lines are none of these; only parse the three that can be.
        let tasks = line.contains("\"background_tasks_changed\"");
        if !tasks && !line.contains("\"init\"") && !line.contains("\"result\"") {
            return;
        }
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            return;
        };
        if tasks
            && value.get("type").and_then(Value::as_str) == Some("system")
            && value.get("subtype").and_then(Value::as_str) == Some("background_tasks_changed")
        {
            let count = value
                .get("tasks")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            observed.background_tasks.store(count, Ordering::SeqCst);
            return;
        }
        let kind = value.get("type").and_then(Value::as_str);
        let started =
            kind == Some("system") && value.get("subtype").and_then(Value::as_str) == Some("init");
        let ended = kind == Some("result");
        if started || ended {
            observed.turn_active.store(started, Ordering::SeqCst);
            if ended {
                observed.turns_ended.fetch_add(1, Ordering::SeqCst);
            }
            observed
                .last_turn_event_ms
                .store(now_millis(), Ordering::SeqCst);
        }
    }

    fn session_id(&self, line: &str) -> Option<String> {
        extract_session_id(Provider::ClaudeCode, line)
    }

    fn permission_denials(&self, line: &str) -> Vec<String> {
        parse_permission_denials(Provider::ClaudeCode, line)
    }

    fn rate_limit_until(&self, line: &str, fallback_until: i64) -> Option<i64> {
        parse_rate_limit_until(Provider::ClaudeCode, line, fallback_until)
    }

    fn exited_clean(&self, live: bool, success: bool, observed: &Observed) -> bool {
        exited_clean(success, live.then_some(Kind::Claude), observed)
    }
}
