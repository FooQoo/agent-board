use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

use super::worker::{CliProviderAdapter, now_secs};
use super::{Provider, RapRunner};
use crate::rap::RapRuntime;

/// Runs the background RAP scheduler loop inside `agpj serve`, reconciling in-flight
/// attempts and dispatching the work items a person started as separate CLI sessions.
pub fn spawn_rap_worker(
    runtime: Arc<RapRuntime>,
    shared: std::path::PathBuf,
    log_dir: std::path::PathBuf,
    mut shutdown: watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    let adapter = Arc::new(
        CliProviderAdapter::with_board(runtime.store.clone(), &shared, &log_dir)
            .with_live(runtime.live.clone()),
    );
    tokio::spawn(async move {
        let providers = [Provider::Codex, Provider::ClaudeCode];
        loop {
            let rt = runtime.clone();
            let ad = adapter.clone();
            let _ = tokio::task::spawn_blocking(move || {
                let runner = RapRunner::new(&rt.store, &rt.scheduler, ad.as_ref());
                let _ = runner.reconcile();
                let now = now_secs();
                while let Some(work_id) = rt.take_manual_run() {
                    let _ = runner.dispatch_work_now(work_id, now, &providers);
                }
            })
            .await;

            tokio::select! {
                _ = runtime.woken() => {}
                _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                _ = shutdown.changed() => {
                    if *shutdown.borrow() {
                        break;
                    }
                }
            }
        }
    })
}
