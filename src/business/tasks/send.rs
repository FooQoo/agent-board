//! Sending a plan to Todo: one card, or the cards of an epic.
//!
//! Sending is the only operation that takes a card out of the Backlog. A person
//! sends from the board; an agent sends only when the user told it to, and
//! records that in the reason. Saving, answering and checking conditions never do. An
//! open question is a warning the person confirms (`ack`). An epic is sent in
//! one batch: if any card cannot be sent, none is.

use std::path::Path;

use chrono::{DateTime, Utc};

use crate::business::decisions::record::{QaIndex, question_number};
use crate::business::store::FileStore;
use crate::business::store::history_language::HistoryLanguage;
use crate::business::store::layout;
use crate::business::store::model::{EpicView, HistoryRecord, TaskFile, TaskView};
use crate::business::store::ops::save::save_changes;
use crate::business::store::reader;
use crate::business::store::validate::EpicId;
use crate::business::versions::names::{current_release, plan_release_in};
use crate::domain::{
    Actor, ChangeContext, Changed, Column, Draft, ProjectId, check_send, check_sender,
};
use crate::error::CliError;

use crate::business::epics::{epic_view, read_epic_file};
use crate::business::store::ops::save::{save_task_with_markdown, task_pair_changes};
use crate::business::store::ops::{
    HistoryKind, Transition, lane_end, lock_project, stamp, transition_event,
};

/// What sending an epic changed: the epic as it is now and the numbers of the
/// cards that went to Todo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpicSent {
    pub epic: EpicView,
    pub sent: Vec<i64>,
}

/// The numbers of the open questions about any of `tasks`, lowest first.
pub(super) fn open_questions(
    shared: &Path,
    project: &ProjectId,
    tasks: &[i64],
) -> Result<Vec<String>, CliError> {
    let project_dir = layout::project_dir(shared, project);
    let index = QaIndex::load(shared, &project_dir)?;
    let mut open: Vec<_> = index
        .questions()
        .filter(|q| q.is_open_decision() && q.tasks.iter().any(|t| tasks.contains(t)))
        .map(|q| q.id.clone())
        .collect();
    open.sort_by_key(|id| question_number(id).unwrap_or(i64::MAX));
    Ok(open)
}

/// The note on a card that went to Todo with the other cards of its epic.
pub(super) fn series_note(language: HistoryLanguage) -> &'static str {
    language.text(
        "It moved to Todo as part of the epic's series.",
        "エピックの連なりの一部として Todo へ移りました。",
    )
}

fn send_event(
    task: &TaskFile,
    actor: Actor,
    note: &str,
    at: DateTime<Utc>,
    language: HistoryLanguage,
) -> Result<HistoryRecord, CliError> {
    let base = match actor {
        Actor::Human => language.text(
            "A person sent the task to Todo.",
            "人が Todo へ送りました。",
        ),
        Actor::Ai => language.text(
            "An agent sent the task to Todo.",
            "エージェントが Todo へ送りました。",
        ),
    };
    let reason = if note.trim().is_empty() {
        base.to_string()
    } else {
        format!("{base} {note}")
    };
    transition_event(Transition {
        language,
        kind: HistoryKind::Lane,
        reason: Some(&reason),
        from_task: Some(task.task_status),
        to_task: Column::Todo,
        from_agent: Some(task.agent_status),
        to_agent: task.agent_status,
        at,
    })
}

/// Put a Backlog card at the end of Todo and record who sent it.
pub(super) fn move_to_todo(
    task: &mut TaskFile,
    position: i64,
    actor: Actor,
    note: &str,
    at: DateTime<Utc>,
    language: HistoryLanguage,
) -> Result<(), CliError> {
    let event = send_event(task, actor, note, at, language)?;
    task.task_status = Column::Todo;
    task.position = position;
    task.task_status_changed_at = at;
    task.updated_at = at;
    task.history.push(event);
    Ok(())
}

impl FileStore {
    /// Send one Backlog card to Todo, and only that card: the send of the board's send route.
    /// The command line's `mv <id> todo` reaches the same [`FileStore::send_task_locked`] through
    /// the move. A card that is already out of the Backlog changes nothing.
    pub fn send_task(
        &self,
        project: &ProjectId,
        id: i64,
        ctx: &ChangeContext,
        ack: bool,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let task = reader::read_task_strict(shared, project, id)?;
        self.send_task_locked(project, &project_dir, task, ctx, ack, now)
    }

    /// Send one Backlog card to Todo, at the end of the lane, with the project lock held and the
    /// card read. A card that is already out of the Backlog changes nothing, so a retry is safe.
    /// A card a person is editing (`draft: human`) is refused with `task_is_draft`.
    pub(super) fn send_task_locked(
        &self,
        project: &ProjectId,
        project_dir: &Path,
        mut task: TaskFile,
        ctx: &ChangeContext,
        ack: bool,
        now: DateTime<Utc>,
    ) -> Result<Changed<TaskView>, CliError> {
        let (actor, note) = (ctx.actor, ctx.reason.as_str());
        let shared = self.shared_dir();
        let id = task.id;
        if !check_send(&task.snapshot())? {
            return Ok(Changed {
                value: reader::read_task_locked(shared, project, id)?,
                changed: false,
            });
        }
        check_sender(actor, ack, open_questions(shared, project, &[id])?)?;
        let language = self.history_language(project, &task)?;
        let position = lane_end(shared, project, Column::Todo)?;
        let release = current_release(shared, project)?;
        let markdown = self.ensure_ready_to_work(shared, project, &task, language)?;
        move_to_todo(&mut task, position, actor, note, stamp(now), language)?;
        plan_release_in(&mut task, release.as_deref(), language, now)?;
        save_task_with_markdown(shared, project_dir, &task, markdown.as_deref())?;
        Ok(Changed {
            value: reader::read_task_locked(shared, project, id)?,
            changed: true,
        })
    }

    /// Send the Backlog cards of an epic to Todo in one save: all of them, or
    /// only `task_ids`. Nothing is sent when any of them cannot be: a card a
    /// person is editing, or an open question an agent or an unconfirmed person
    /// meets. A card that is not in the Backlog is left as it is. A reason that is
    /// not blank is checked here for every caller, the screen and the command line
    /// alike: its length, and for an agent the saved language.
    #[allow(clippy::too_many_arguments)]
    pub fn send_epic(
        &self,
        project: &ProjectId,
        id: &EpicId,
        task_ids: Option<&[i64]>,
        actor: Actor,
        ack: bool,
        note: &str,
        now: DateTime<Utc>,
    ) -> Result<Changed<EpicSent>, CliError> {
        let note = if note.trim().is_empty() {
            String::new()
        } else {
            let note = crate::domain::validate_work_reason(note)?;
            if actor == Actor::Ai {
                crate::content_language::ensure(self.shared_dir(), &[&note])?;
            }
            note
        };
        let note = note.as_str();
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let (_, epic) = read_epic_file(shared, project, id)?;
        if epic.draft == Some(Draft::Human) {
            return Err(CliError::EpicIsDraft { id: id.to_string() });
        }
        let mut members = Vec::new();
        for task_id in reader::task_ids(&project_dir)? {
            let task = reader::read_task_strict(shared, project, task_id)?;
            if task.epic_id.as_deref() == Some(id.as_str()) && task.archived_at.is_none() {
                members.push(task);
            }
        }
        if let Some(stray) =
            task_ids.and_then(|ids| ids.iter().find(|n| !members.iter().any(|t| t.id == **n)))
        {
            return Err(CliError::InvalidValue {
                field: "taskIds".into(),
                reason: format!("task #{stray} is not an open card of epic {id}."),
            });
        }
        let mut chosen: Vec<TaskFile> = members
            .into_iter()
            .filter(|t| t.task_status == Column::Backlog)
            .filter(|t| task_ids.is_none_or(|ids| ids.contains(&t.id)))
            .collect();
        chosen.sort_by_key(|t| (t.position, t.id));
        for task in &chosen {
            check_send(&task.snapshot())?;
        }
        let sent: Vec<i64> = chosen.iter().map(|t| t.id).collect();
        if chosen.is_empty() {
            return Ok(Changed {
                value: EpicSent {
                    epic: epic_view(shared, project, id)?,
                    sent,
                },
                changed: false,
            });
        }
        check_sender(actor, ack, open_questions(shared, project, &sent)?)?;

        let at = stamp(now);
        let first = lane_end(shared, project, Column::Todo)?;
        let release = current_release(shared, project)?;
        let mut changes = Vec::new();
        let mut texts = Vec::new();
        for task in &chosen {
            let language = self.history_language(project, task)?;
            texts.push(self.ensure_ready_to_work(shared, project, task, language)?);
        }
        for ((position, task), markdown) in (first..).zip(chosen.iter_mut()).zip(texts) {
            let language = self.history_language(project, task)?;
            move_to_todo(task, position, actor, note, at, language)?;
            plan_release_in(task, release.as_deref(), language, now)?;
            changes.extend(task_pair_changes(
                shared,
                &project_dir,
                task,
                markdown.as_deref(),
            )?);
        }
        save_changes(&project_dir, changes)?;
        Ok(Changed {
            value: EpicSent {
                epic: epic_view(shared, project, id)?,
                sent,
            },
            changed: true,
        })
    }
}
