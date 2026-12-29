//! The result of a run, as JSON for programs and as text for a person.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::{Agent, env};

/// The outcome of one agent, or of one settings file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Updated,
    Unchanged,
    Planned,
}

impl Status {
    pub fn key(self) -> &'static str {
        match self {
            Status::Updated => "updated",
            Status::Unchanged => "unchanged",
            Status::Planned => "planned",
        }
    }
}

#[derive(Debug, Clone)]
pub struct FileReport {
    pub path: PathBuf,
    pub status: Status,
    pub changes: Vec<String>,
    pub backup_path: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct AgentReport {
    pub agent: Agent,
    pub status: Status,
    pub files: Vec<FileReport>,
    pub manual: Vec<String>,
    /// The agent runs without a sandbox and needs no access.
    pub full_access: bool,
}

#[derive(Debug, Clone)]
pub struct SetupReport {
    pub data_dir: PathBuf,
    pub shared_dir: PathBuf,
    pub dry_run: bool,
    pub agents: Vec<AgentReport>,
}

impl SetupReport {
    /// Whether an agent needs a new session to load a change (or would, for
    /// a dry run).
    pub fn restart_required(&self) -> bool {
        self.agents
            .iter()
            .any(|report| matches!(report.status, Status::Updated | Status::Planned))
    }

    pub fn to_json(&self) -> Value {
        let agents: Vec<Value> = self
            .agents
            .iter()
            .map(|report| {
                let files: Vec<Value> = report
                    .files
                    .iter()
                    .map(|file| {
                        json!({
                            "path": env::display(&file.path),
                            "status": file.status.key(),
                            "changes": file.changes,
                            "backupPath": file.backup_path.as_deref().map(env::display),
                        })
                    })
                    .collect();
                json!({
                    "agent": report.agent.key(),
                    "status": report.status.key(),
                    "files": files,
                    "fullAccess": report.full_access,
                    "manualSteps": report.manual,
                })
            })
            .collect();
        json!({
            "dataDir": env::display(&self.data_dir),
            "sharedDir": env::display(&self.shared_dir),
            "dryRun": self.dry_run,
            "agents": agents,
            "restartRequired": self.restart_required(),
        })
    }

    pub fn to_human(&self) -> String {
        let mut text = String::new();
        if self.dry_run {
            text.push_str("Dry run: nothing was created or changed.\n");
        }
        text.push_str(&format!(
            "Data directory: {}\nShared folder: {}\n",
            env::display(&self.data_dir),
            env::display(&self.shared_dir)
        ));
        for report in &self.agents {
            text.push_str(&format!(
                "{}: {}\n",
                report.agent.label(),
                report.status.key()
            ));
            if report.full_access {
                text.push_str("  runs without a sandbox, so it needs no access\n");
            }
            for file in &report.files {
                text.push_str(&format!(
                    "  {} {}\n",
                    file.status.key(),
                    env::display(&file.path)
                ));
                for change in &file.changes {
                    text.push_str(&format!("    - {change}\n"));
                }
                if let Some(backup) = &file.backup_path {
                    text.push_str(&format!("    backup: {}\n", env::display(backup)));
                }
            }
            for step in &report.manual {
                text.push_str(&format!("  manual step: {step}\n"));
            }
        }
        if self.restart_required() {
            text.push_str(
                "Start a new agent session to load the settings. Project or managed settings can still limit the shared folder, so confirm access in a new session.\n",
            );
        }
        text
    }
}
