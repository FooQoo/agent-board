//! Codex: `codex exec --json` one-shot, and `codex app-server` speaking JSON-RPC when live.

use std::process::Child;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread::JoinHandle;

use super::{LaunchMode, LiveDriver};
use crate::rap::scheduler::live::{Kind, LiveHub, exited_clean};
use crate::rap::scheduler::output::Observed;
use crate::rap::scheduler::providers::{
    ProviderCommand, build_provider_command, extract_session_id,
};
use crate::rap::scheduler::runner::{
    LaunchRequest, parse_permission_denials, parse_rate_limit_until,
};
use crate::rap::scheduler::{Provider, build_request_plan_command, codex_live};

pub(super) struct CodexDriver;

impl LiveDriver for CodexDriver {
    fn command(&self, request: &LaunchRequest, mode: &LaunchMode<'_>) -> ProviderCommand {
        match mode {
            LaunchMode::Live => codex_live::command(),
            LaunchMode::OneShot { prompt } => build_provider_command(request, prompt),
            LaunchMode::RequestPlan { brief, data_dir } => build_request_plan_command(
                Provider::Codex,
                request.claim.native_id.as_deref(),
                &request.claim.workspace,
                data_dir,
                brief,
            ),
        }
    }

    fn attach(
        &self,
        child: &mut Child,
        request: &LaunchRequest,
        prompt: &str,
        hub: &LiveHub,
        observed: Observed,
        done: Arc<AtomicBool>,
    ) -> Option<JoinHandle<()>> {
        codex_live::attach(child, request, prompt, hub, observed, done)
    }

    fn track_turns(&self, observed: &Observed, line: &str) {
        codex_live::track(observed, line);
    }

    fn session_id(&self, line: &str) -> Option<String> {
        extract_session_id(Provider::Codex, line)
    }

    fn permission_denials(&self, line: &str) -> Vec<String> {
        parse_permission_denials(Provider::Codex, line)
    }

    fn rate_limit_until(&self, line: &str, fallback_until: i64) -> Option<i64> {
        parse_rate_limit_until(Provider::Codex, line, fallback_until)
    }

    fn exited_clean(&self, live: bool, success: bool, observed: &Observed) -> bool {
        exited_clean(success, live.then_some(Kind::Codex), observed)
    }
}
