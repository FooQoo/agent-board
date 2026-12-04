//! Putting running tasks whose history went quiet back to waiting.

use super::*;

impl FileStore {
    /// Put AI tasks that are running in Doing back to waiting when `IDLE_RUN_MINUTES` have passed
    /// since the later of the current start time and the last history entry. The project lock is
    /// held while each task is read and judged, so a history entry saved a moment earlier is seen
    /// and the task stays running. The judgement uses only stored times, so it holds across a
    /// restart. The paused task is no longer running, so the reason is recorded once.
    pub fn release_idle_runs(
        &self,
        project: &ProjectId,
        now: DateTime<Utc>,
    ) -> Result<Vec<i64>, CliError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let now = stamp(now);
        let limit = Duration::minutes(IDLE_RUN_MINUTES);
        self.pause_runs_locked(
            project,
            &dir,
            |task| {
                let last = task
                    .history
                    .iter()
                    .map(|entry| entry.at)
                    .fold(task.agent_status_changed_at, |a, b| a.max(b));
                task.assignee == Assignee::Ai
                    && task.task_status == Column::Doing
                    && task.draft.is_none()
                    && now - last >= limit
            },
            (
                "No history was recorded for 60 minutes; the task is waiting.",
                "60分間履歴の記録がなかったため、タスクを待機にしました。",
            ),
            now,
        )
    }
}
