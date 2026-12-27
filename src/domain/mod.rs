//! Pure domain types and rules. No I/O.

mod column;
pub mod lamp;
mod limits;
mod mode;
mod open_ended_epic;
mod project;
mod rules;
mod run_state;
mod run_state_shown;
mod task;
mod version;
mod work;

pub use column::{Column, RunState};
pub use limits::{
    MAX_ANSWER_TEXT_CHARS, MAX_ATTACHMENT_BYTES, MAX_CHOICE_ID_CHARS, MAX_CHOICE_LABEL_CHARS,
    MAX_CHOICES, MAX_QUESTION_CHARS, MAX_TASK_ATTACHMENT_BYTES, MAX_TASK_ATTACHMENTS,
    MAX_TITLE_CHARS, MIN_CHOICES, normalize_and_validate_description, validate_attachment,
    validate_board_name, validate_project_name, validate_reason, validate_title,
    validate_work_reason,
};
pub use mode::{ModeKind, ProgressMode};
pub use open_ended_epic::is_open_ended_epic;
pub use project::{ChangeCursor, ProjectCatalog, ProjectId, ProjectMeta};
pub use run_state::{
    CardFacts, Policy, RunFacts, RunReason, RunStateInfo, StateSource, derive_run_state,
};
pub use run_state_shown::{shown_since, shown_state};
pub use task::BoardMeta;
pub use version::{
    MAX_VERSION_CHARS, MAX_VERSIONS, VersionFilter, compare_versions, validate_version_name,
};
pub use work::{
    Actor, Assignee, Attachment, AttachmentInput, ChangeContext, Changed, Draft, NewTask,
    ResultKind, TaskResult,
};

pub use rules::{
    CardSnapshot, MoveChecks, MoveMode, MovePlan, can_return_to_backlog, check_move_target,
    check_run_report, check_send, check_sender, check_state_change, check_work_state,
    draft_refusal, ensure_ai_task_not_done, is_board_managed, plan_move,
};
