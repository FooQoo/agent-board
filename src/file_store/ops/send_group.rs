//! A person's send of Backlog cards: the epic goes with its cards.
//!
//! When a person sends a Backlog card to Todo, every other Backlog card of the same epic goes with
//! it, in the same save. A card without an epic goes alone; a card that is already out of the
//! Backlog, archived, or a person's draft is left as it is, and a draft epic does not pull its
//! cards along. The cards that came along carry one history entry that says so. An agent's move
//! (`agboard mv`) never comes here: it sends exactly the card it names.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};

use crate::domain::{Actor, Changed, Column, Draft, ProjectId};
use crate::error::CliError;
use crate::file_store::FileStore;
use crate::file_store::model::TaskFile;
use crate::file_store::reader;
use crate::file_store::transaction::save_batch_locked;
use crate::file_store::validate::EpicId;

use super::epic::read_epic_file;
use super::save::task_pair_changes;
use super::send::{check_sender, move_to_todo, open_questions, series_note};
use super::{lane_end, lock_project, stamp};

/// How many cards of an epic went to Todo in one send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpicCount {
    pub epic_id: String,
    pub count: usize,
}

/// What a person's send moved: every card that went to Todo (the asked ones and the ones that came
/// along, in Backlog order) and how many of them each epic had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSent {
    pub sent: Vec<i64>,
    pub epics: Vec<EpicCount>,
}

impl FileStore {
    /// Send `ids` to Todo as a person, with the other Backlog cards of their epics, in one save.
    /// Nothing is sent when any of the asked cards cannot be (archived, a person's draft) or when an
    /// open question needs a confirmation (`ack`). An asked card that is not in the Backlog is left
    /// alone; when none moved the result is unchanged and `sent` is empty.
    pub fn send_tasks_with_epics(
        &self,
        project: &ProjectId,
        ids: &[i64],
        ack: bool,
        now: DateTime<Utc>,
    ) -> Result<Changed<GroupSent>, CliError> {
        let shared = self.shared_dir();
        let (project_dir, _lock) = lock_project(shared, project)?;
        let mut all = Vec::new();
        for task_id in reader::task_ids(&project_dir)? {
            all.push(reader::read_task_strict(shared, project, task_id)?);
        }
        let mut asked = Vec::new();
        for id in ids {
            let task = all
                .iter()
                .find(|t| t.id == *id)
                .ok_or(CliError::TaskNotFound { id: *id })?;
            if task.archived_at.is_some() {
                return Err(CliError::TaskArchived { id: *id });
            }
            if task.draft == Some(Draft::Human) {
                return Err(CliError::TaskIsDraft { id: *id });
            }
            if task.task_status == Column::Backlog && !asked.contains(id) {
                asked.push(*id);
            }
        }
        // The epics whose Backlog cards come along: those of the asked cards, unless a person is
        // still editing the epic.
        let mut epics: Vec<String> = Vec::new();
        for id in &asked {
            let epic = all
                .iter()
                .find(|t| t.id == *id)
                .and_then(|t| t.epic_id.clone());
            let Some(epic) = epic else { continue };
            if epics.contains(&epic) {
                continue;
            }
            let epic_id = EpicId::normalize(&epic)?;
            if read_epic_file(shared, project, &epic_id)?.1.draft != Some(Draft::Human) {
                epics.push(epic);
            }
        }
        let mut chosen: Vec<(TaskFile, bool)> = all
            .into_iter()
            .filter(|t| t.task_status == Column::Backlog && t.archived_at.is_none())
            .filter_map(|t| {
                let asked_card = asked.contains(&t.id);
                let along = t.draft != Some(Draft::Human)
                    && t.epic_id.as_ref().is_some_and(|e| epics.contains(e));
                (asked_card || along).then_some((t, !asked_card))
            })
            .collect();
        chosen.sort_by_key(|(t, _)| (t.position, t.id));
        let sent: Vec<i64> = chosen.iter().map(|(t, _)| t.id).collect();
        if chosen.is_empty() {
            return Ok(Changed {
                value: GroupSent {
                    sent,
                    epics: Vec::new(),
                },
                changed: false,
            });
        }
        check_sender(Actor::Human, ack, open_questions(shared, project, &sent)?)?;

        let at = stamp(now);
        let first = lane_end(shared, project, Column::Todo)?;
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut changes = Vec::new();
        let mut texts = Vec::new();
        for (task, _) in &chosen {
            let language = self.history_language(project, task)?;
            texts.push(self.ensure_ready_to_work(shared, project, task, language)?);
        }
        for ((position, (task, along)), markdown) in (first..).zip(chosen.iter_mut()).zip(texts) {
            let language = self.history_language(project, task)?;
            let note = if *along { series_note(language) } else { "" };
            move_to_todo(task, position, Actor::Human, note, at, language)?;
            if let Some(epic) = &task.epic_id {
                *counts.entry(epic.clone()).or_default() += 1;
            }
            changes.extend(task_pair_changes(
                shared,
                &project_dir,
                task,
                markdown.as_deref(),
            )?);
        }
        save_batch_locked(&project_dir, changes)?;
        let mut epics: Vec<EpicCount> = counts
            .into_iter()
            .map(|(epic_id, count)| EpicCount { epic_id, count })
            .collect();
        epics.sort_by(|a, b| b.count.cmp(&a.count).then(a.epic_id.cmp(&b.epic_id)));
        Ok(Changed {
            value: GroupSent { sent, epics },
            changed: true,
        })
    }
}
