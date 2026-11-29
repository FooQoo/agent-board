//! A person stopping the run of a card.

use super::*;

impl FileStore {
    /// A person stopped the run of an AI card: a running card goes to Paused with one history
    /// entry, and its connection is cleared so the run's own end adds nothing. A card that is not
    /// running is left as it is and `false` is returned. The project lock is held while the card
    /// is judged and saved.
    pub fn stop_run_by_person(
        &self,
        project: &ProjectId,
        id: i64,
        now: DateTime<Utc>,
    ) -> Result<bool, AgpjError> {
        let shared = self.shared_dir();
        let (dir, _lock) = lock_project(shared, project)?;
        let task = reader::read_task_strict(shared, project, id)?;
        let language = self.history_language(project, &task)?;
        let reason = language.text("A person stopped the run.", "人が実行を止めました。");
        let paused =
            self.pause_runs_locked(project, &dir, |task| task.id == id, reason, stamp(now))?;
        Ok(!paused.is_empty())
    }
}
