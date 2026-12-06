//! The history record written for a lane, agent, draft, epic or archive change.

use chrono::{DateTime, Utc};

use crate::business::store::model::HistoryRecord;
use crate::domain::{Column, RunState};
use crate::error::CliError;

/// Context used to generate an informative default reason.
#[derive(Debug, Clone, Copy)]
pub(in crate::business) enum HistoryKind {
    Created,
    Lane,
    Agent,
    Draft,
    Epic,
    Archive,
    Restore,
    Acceptance,
}

pub(in crate::business) struct Transition<'a> {
    pub kind: HistoryKind,
    pub language: crate::business::store::history_language::HistoryLanguage,
    pub reason: Option<&'a str>,
    pub from_task: Option<Column>,
    pub to_task: Column,
    pub from_agent: Option<RunState>,
    pub to_agent: RunState,
    pub at: DateTime<Utc>,
}

/// The English history clause for a run state: "agent is paused".
pub(in crate::business) fn agent_clause(state: RunState) -> String {
    format!("agent is {}", state.as_str())
}

pub(in crate::business) fn transition_event(t: Transition<'_>) -> Result<HistoryRecord, CliError> {
    let fallback = match t.kind {
        HistoryKind::Created => format!(
            "Created task in {} with agent {}.",
            t.to_task.label(),
            t.to_agent.as_str()
        ),
        HistoryKind::Lane => format!(
            "Moved task from {} to {}; {}.",
            t.from_task.unwrap_or(t.to_task).label(),
            t.to_task.label(),
            agent_clause(t.to_agent)
        ),
        HistoryKind::Agent => format!(
            "Changed agent from {} to {} in {}.",
            t.from_agent.unwrap_or(t.to_agent).as_str(),
            t.to_agent.as_str(),
            t.to_task.label()
        ),
        HistoryKind::Draft => "Changed task draft status.".into(),
        HistoryKind::Epic => "Changed task epic.".into(),
        HistoryKind::Archive => format!("Archived task in {}; agent is idle.", t.to_task.label()),
        HistoryKind::Restore => format!("Restored task in {}.", t.to_task.label()),
        HistoryKind::Acceptance => "Changed an acceptance condition.".into(),
    };
    let japanese = match t.kind {
        HistoryKind::Created => format!(
            "タスクを{}に作成しました。エージェントは{}です。",
            t.to_task.label_ja(),
            t.to_agent.label_ja()
        ),
        HistoryKind::Lane => format!(
            "タスクを{}から{}に移動しました。エージェントは{}です。",
            t.from_task.unwrap_or(t.to_task).label_ja(),
            t.to_task.label_ja(),
            t.to_agent.label_ja()
        ),
        HistoryKind::Agent => format!(
            "{}でエージェントを{}から{}に変更しました。",
            t.to_task.label_ja(),
            t.from_agent.unwrap_or(t.to_agent).label_ja(),
            t.to_agent.label_ja()
        ),
        HistoryKind::Draft => "タスクの下書き状態を変更しました。".into(),
        HistoryKind::Epic => "所属エピックを変更しました。".into(),
        HistoryKind::Archive => format!(
            "{}のタスクをアーカイブしました。エージェントは未稼働です。",
            t.to_task.label_ja()
        ),
        HistoryKind::Restore => format!("タスクを{}に復元しました。", t.to_task.label_ja()),
        HistoryKind::Acceptance => "完了条件を変更しました。".into(),
    };
    let reason = reason_or_default(t.reason, t.language.text(&fallback, &japanese).to_owned())?;

    Ok(HistoryRecord {
        at: t.at,
        reason,
        by: crate::business::store::writer::by(),
    })
}

pub(in crate::business) fn reason_or_default(
    reason: Option<&str>,
    fallback: String,
) -> Result<String, CliError> {
    let reason = reason
        .filter(|reason| !reason.trim().is_empty())
        .unwrap_or(&fallback);
    crate::domain::validate_work_reason(reason)?;
    Ok(reason.to_owned())
}
