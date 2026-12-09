//! Shared-file storage: every project's canonical state as files below the
//! shared directory (see MODEL.md, "共有領域の形式"), and each project's row in
//! the database.
//!
//! Text (TASK.md, README.md) and operational state (task.json) are kept apart. JSON writes take the project's write lock, read the latest
//! file, change only the required items, and replace the file atomically.

pub mod bindings;
pub mod detail_version;
pub mod file_intents;
pub mod frontmatter;
pub mod history;
pub mod history_language;
pub mod image_size;
pub mod index;
pub mod io;
pub mod layout;
pub use crate::foundation::lock;
pub mod model;
pub mod notify;
pub mod onboarding_model;
pub mod onboarding_state;
pub(crate) mod ops;
pub mod project;
pub(crate) mod project_rows;
pub mod projection;
pub mod reader;
pub(crate) mod records;
pub mod session_secret;
pub mod transaction;
pub mod validate;
mod versions;
pub mod watch;
pub mod write_lease;
pub mod writer;

use std::path::{Path, PathBuf};

use crate::domain::{Draft, ProjectId, ProjectMeta};
use crate::error::CliError;
use model::TaskView;
pub use ops::{
    AgentRef, AgentRole, AgentRoles, AgentScope, AgentView, AgentsFile, ApprovedRequest,
    ApprovedVia, Connected, ConnectionRole, ConnectionView, EpicAssignReport, EpicAssignRow,
    EpicAssignState, IDLE_RUN_MINUTES, NewOrchestrator, ORCHESTRATOR_IDLE_HOURS,
    OrchestratorConnected, OrchestratorView, PlanningAgent, PutRunState, RunCards, RunScope,
    RunsBoardWork, STALE_RUN_SECONDS, SessionWrites, Verified, enter_session_writes,
};
pub use ops::{Reporter, RunReport};
use reader::ProjectSnapshot;

/// Optional TASK.md fields applied together to the latest stored Markdown.
#[derive(Debug, Clone, Copy, Default)]
pub struct TaskTextParts<'a> {
    pub body: Option<&'a str>,
    pub acceptance: Option<&'a [frontmatter::AcceptanceItem]>,
    pub result_plans: Option<&'a [frontmatter::ResultPlan]>,
}

/// How a saved draft ends: `target` is the draft it leaves (`None` keeps it, `Some(None)`
/// finalizes it).
#[derive(Debug, Default, Clone, Copy)]
pub struct DraftSave {
    pub target: Option<Option<Draft>>,
}

impl DraftSave {
    /// The save of a plain `finalize` flag.
    pub fn from_finalize(finalize: bool) -> Self {
        Self {
            target: finalize.then_some(None),
        }
    }
}

/// The file-based store of one shared directory. Opening it reads nothing and
/// creates nothing; the first project creation writes `workspace.json`.
#[derive(Debug, Clone)]
pub struct FileStore {
    shared: PathBuf,
    request_language: Option<history_language::HistoryLanguage>,
}

impl FileStore {
    pub fn open(shared_dir: &Path) -> FileStore {
        FileStore {
            shared: shared_dir.to_path_buf(),
            request_language: None,
        }
    }

    /// Apply a browser's explicit language to this request's generated history only. The
    /// language saved in the settings still wins: the request's language is used only when no
    /// usable setting is saved.
    pub fn with_history_language(
        mut self,
        language: Option<history_language::HistoryLanguage>,
    ) -> Self {
        self.request_language = language;
        self
    }

    /// The language of generated text set outside any card: the saved setting, read now, or
    /// else the request's language. `None` leaves the choice to the card's own text.
    pub(crate) fn explicit_language(&self) -> Option<history_language::HistoryLanguage> {
        history_language::HistoryLanguage::saved(&self.shared).or(self.request_language)
    }

    pub(crate) fn history_language(
        &self,
        project: &ProjectId,
        task: &model::TaskFile,
    ) -> Result<history_language::HistoryLanguage, CliError> {
        if let Some(language) = self.explicit_language() {
            return Ok(language);
        }
        let body = reader::read_body(self.shared_dir(), project, task.id)?;
        Ok(history_language::HistoryLanguage::infer(&body, &task.title))
    }

    pub fn shared_dir(&self) -> &Path {
        &self.shared
    }

    /// Every project, sorted by name.
    pub fn projects(&self) -> Result<Vec<ProjectMeta>, CliError> {
        reader::list_projects(&self.shared)
    }

    /// One project with its tasks and the defects tolerated while reading.
    pub fn snapshot(&self, id: &ProjectId) -> Result<ProjectSnapshot, CliError> {
        reader::read_snapshot(&self.shared, id)
    }

    /// One task, read strictly, with the state its files hold. The board's view of a card, with
    /// the run state derived from its runs, is `crate::system::runs::state::view::task`.
    pub fn task(&self, id: &ProjectId, task_id: i64) -> Result<TaskView, CliError> {
        reader::read_task(&self.shared, id, task_id)
    }

    /// The place of a card in its lane as the board holds it now. Only `task.json` is read.
    pub fn card_position(&self, id: &ProjectId, task_id: i64) -> Result<i64, CliError> {
        reader::read_task_metadata_strict(&self.shared, id, task_id).map(|task| task.position)
    }
}
