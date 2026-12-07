//! The release-work card that creating a version issues, and the release-version advance when
//! that card reaches Done.

use chrono::{DateTime, Utc};

use super::releases::{effective_release, listed_versions};
use crate::business::store::FileStore;
use crate::business::store::history_language::HistoryLanguage;
use crate::business::store::layout;
use crate::business::store::model::{HistoryRecord, ProjectFile, TaskFile, TaskMetadata};
use crate::business::store::reader;
use crate::domain::{Actor, Assignee, Column, NewTask, ProjectId, compare_versions};
use crate::error::CliError;

use crate::business::store::ops::{reason_or_default, save_project, stamp};

/// The `TASK.md` text of the release-work card of `name`: its acceptance conditions and its
/// planned final result in the frontmatter, and a body that says how the card is used. A version
/// name holds no line break; a quote in it is doubled inside the single-quoted YAML strings.
fn release_work_description(language: HistoryLanguage, name: &str) -> String {
    let quoted = name.replace('\'', "''");
    let english = format!(
        "---\n\
         acceptance:\n\
         - id: AC-1\n  \
           text: 'The release notes in `docs/release/{quoted}.md` are written from the template `docs/release/TEMPLATE.md`.'\n  \
           done: false\n\
         - id: AC-2\n  \
           text: 'The release is published, and it is confirmed that it reached users.'\n  \
           done: false\n\
         resultPlans:\n\
         - content: 'A report of the published release, with a link to it'\n  \
           condition: 'When the release is published and confirmed to have reached users'\n  \
           final: true\n\
         ---\n\n\
         Do the release work for {name}.\n\n\
         This card is a plan: start the work only after a person sends it to Todo.\n\
         When this card is Done and {name} is the release version, the release version moves to the next listed version.\n"
    );
    let japanese = format!(
        "---\n\
         acceptance:\n\
         - id: AC-1\n  \
           text: '`docs/release/{quoted}.md` のリリースノートが、テンプレート `docs/release/TEMPLATE.md` をもとに書かれている。'\n  \
           done: false\n\
         - id: AC-2\n  \
           text: 'リリースが公開され、利用者に届いたことが確かめられている。'\n  \
           done: false\n\
         resultPlans:\n\
         - content: '公開したリリースの報告と、そのリリースへのリンク'\n  \
           condition: 'リリースを公開し、利用者に届いたことを確かめたとき'\n  \
           final: true\n\
         ---\n\n\
         {name} のリリース作業をする。\n\n\
         このカードは計画です。人が Todo に送ってから着手してください。\n\
         このカードが Done になり、{name} がリリース版のときは、リリース版が次に登録された版へ進みます。\n"
    );
    language.text(&english, &japanese).to_owned()
}

impl FileStore {
    /// Issue the Backlog release-work card of `name`, unless a card carrying
    /// that version as its `releaseNotesVersion` exists (archived ones count). Returns whether a
    /// card was created. The caller holds the project's write lock.
    pub(super) fn ensure_release_notes_task(
        &self,
        project_dir: &std::path::Path,
        project: &ProjectId,
        name: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, CliError> {
        for id in reader::task_ids(project_dir)? {
            let path = layout::task_json(&layout::task_dir(project_dir, id));
            // A card that cannot be read cannot be the marked one; it must not block the add.
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let Ok(meta) = serde_json::from_slice::<TaskMetadata>(&bytes) else {
                continue;
            };
            if meta.release_notes_version.as_deref() == Some(name) {
                return Ok(false);
            }
        }
        let language = self.explicit_language().unwrap_or(HistoryLanguage::English);
        let title = language
            .text(
                &format!("Release {name}"),
                &format!("{name} をリリースする"),
            )
            .to_owned();
        let description = release_work_description(language, name);
        self.create_task_locked(
            project_dir,
            project,
            NewTask {
                title,
                description,
                assignee: Assignee::Ai,
                actor: Actor::Ai,
                draft: None,
            },
            Column::Backlog,
            Some(name.to_owned()),
            now,
        )?;
        Ok(true)
    }

    /// Save `task` as Done, advancing the release version first when it applies. Under the
    /// project's write lock. When saving the card fails, the release version is put back, so
    /// the card and the release version change together or not at all, and a retry advances.
    pub(in crate::business) fn save_done_task(
        &self,
        project: &ProjectId,
        project_dir: &std::path::Path,
        task: &mut TaskFile,
        now: DateTime<Utc>,
        expected_markdown: Option<&[u8]>,
    ) -> Result<(), CliError> {
        crate::business::store::ops::assignment::ensure_session_may_write(
            self.shared_dir(),
            project_dir,
            task,
        )?;
        let previous = self.advance_release_for_done(project, project_dir, task, now)?;
        if let Err(error) = crate::business::store::ops::save::save_task_expected(
            self.shared_dir(),
            project_dir,
            task,
            expected_markdown,
        ) {
            if let Some(previous) = previous
                && let Err(restore) = save_project(self.shared_dir(), project_dir, &previous)
            {
                // The release version stays advanced while the card is not Done, and a retry
                // finds nothing to advance: say so, beside the error the caller gets.
                eprintln!(
                    "release version of project {project}: the card #{} was not saved ({error}), and the release version could not be put back to {}: {restore}",
                    task.id,
                    previous.release_version.as_deref().unwrap_or("none"),
                );
            }
            return Err(error);
        }
        Ok(())
    }

    /// Called under the project's write lock just before `task` is saved as Done. When the task
    /// is a release-work card and its version is the project's release version, move the
    /// release version to the nearest newer listed version and record that in the task's
    /// history. When no newer version is listed, the release version stays and the history
    /// says so. A task that is not a release-work card, or one that already completed once, is left alone.
    fn advance_release_for_done(
        &self,
        project: &ProjectId,
        project_dir: &std::path::Path,
        task: &mut TaskFile,
        now: DateTime<Utc>,
    ) -> Result<Option<ProjectFile>, CliError> {
        let Some(version) = task.release_notes_version.clone() else {
            return Ok(None);
        };
        // Only the card's first completion can move the release version, so a card that is
        // reopened and finished again changes nothing, whatever versions are listed by then.
        if task.release_completed_at.is_some() {
            return Ok(None);
        }
        task.release_completed_at = Some(stamp(now));
        let shared = self.shared_dir();
        let mut file = reader::read_project_file(shared, project)?;
        let listed = listed_versions(project_dir);
        if effective_release(&listed, file.release_version.as_deref()).as_deref()
            != Some(version.as_str())
        {
            return Ok(None);
        }
        let next = listed
            .iter()
            .filter(|v| compare_versions(v, &version).is_gt())
            .min_by(|a, b| compare_versions(a, b))
            .cloned();
        let language = self.history_language(project, task)?;
        let (english, japanese) = match &next {
            Some(next) => (
                format!("Release version moved from {version} to {next}."),
                format!("リリース版を {version} から {next} に進めました。"),
            ),
            None => (
                format!("Release version stays at {version}: no newer version is listed."),
                format!(
                    "リリース版は {version} のままです。これより新しい版は登録されていません。"
                ),
            ),
        };
        let mut previous = None;
        if let Some(next) = next {
            previous = Some(file.clone());
            file.release_version = Some(next);
            save_project(shared, project_dir, &file)?;
        }
        let reason = reason_or_default(None, language.text(&english, &japanese).to_owned())?;
        task.history.push(HistoryRecord {
            at: stamp(now),
            reason,
            by: crate::business::store::writer::by(),
        });
        Ok(previous)
    }
}
