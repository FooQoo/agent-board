//! The worktree limit, and each project's setup command and seed folders.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::setup::is_seed_path;
use crate::rap::{RapError, RapStore};

/// The setup command's default time limit.
pub const DEFAULT_SETUP_SECONDS: i64 = 600;
const LIMIT_EXTRA: i64 = 2;

/// What a project asks of each new worktree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectWorktreeSettings {
    /// A shell command run once in each new worktree, such as `pnpm install`; empty for none.
    pub setup_command: String,
    pub setup_timeout_seconds: i64,
    /// Ignored folders copied from the project's folder, relative paths such as `node_modules`.
    /// `None` (the default) picks the well-known dependency folders by itself; an empty list
    /// that a person set copies nothing.
    #[serde(default)]
    pub seed_paths: Option<Vec<String>>,
}

impl Default for ProjectWorktreeSettings {
    fn default() -> Self {
        Self {
            setup_command: String::new(),
            setup_timeout_seconds: DEFAULT_SETUP_SECONDS,
            seed_paths: None,
        }
    }
}

impl RapStore {
    /// The configured worktree limit, if any, and the limit in force: the configured one, else
    /// the execution limit plus two.
    pub fn worktree_limit(&self) -> Result<(Option<i64>, i64), RapError> {
        self.read(|conn| {
            let configured: Option<i64> = conn.query_row(
                "SELECT max_worktrees FROM board_worktree_settings WHERE id = 1",
                [],
                |row| row.get(0),
            )?;
            let sessions: i64 = conn.query_row(
                "SELECT max_sessions FROM scheduler_settings WHERE id = 1",
                [],
                |row| row.get(0),
            )?;
            Ok((configured, configured.unwrap_or(sessions + LIMIT_EXTRA)))
        })
    }

    /// Sets the worktree limit; `None` returns to the default.
    pub fn set_worktree_limit(&self, limit: Option<i64>) -> Result<(), RapError> {
        if limit.is_some_and(|n| n < 1) {
            return Err(RapError::InvalidInput(
                "the worktree limit must be positive",
            ));
        }
        self.write(|tx| {
            tx.execute(
                "UPDATE board_worktree_settings SET max_worktrees = ?1 WHERE id = 1",
                params![limit],
            )?;
            Ok(())
        })
    }

    /// How many worktrees count against the limit, except the one of one card: those on disk or
    /// being made. A removal that is under way or done counts for none (see `removal`).
    pub fn worktrees_in_use_except(&self, project_id: &str, task_id: i64) -> Result<i64, RapError> {
        self.read(|conn| {
            Ok(conn.query_row(
                "SELECT COUNT(*) FROM board_worktrees
                 WHERE mode = 'worktree' AND state NOT IN ('removing', 'removed')
                   AND NOT (project_id = ?1 AND task_id = ?2)",
                params![project_id, task_id],
                |row| row.get(0),
            )?)
        })
    }

    /// What the project asks of its worktrees; the defaults for a project that set nothing.
    pub fn worktree_project_settings(
        &self,
        project_id: &str,
    ) -> Result<ProjectWorktreeSettings, RapError> {
        self.read(|conn| {
            let row = conn
                .query_row(
                    "SELECT setup_command, setup_timeout_seconds, seed_paths, seed_explicit
                     FROM board_worktree_projects WHERE project_id = ?1",
                    [project_id],
                    |row| {
                        Ok(ProjectWorktreeSettings {
                            setup_command: row.get(0)?,
                            setup_timeout_seconds: row.get(1)?,
                            seed_paths: row.get::<_, bool>(3)?.then(|| {
                                row.get::<_, String>(2)
                                    .unwrap_or_default()
                                    .lines()
                                    .map(str::to_owned)
                                    .collect()
                            }),
                        })
                    },
                )
                .optional()?;
            Ok(row.unwrap_or_default())
        })
    }

    /// Replaces what the project asks of its worktrees.
    pub fn set_worktree_project_settings(
        &self,
        project_id: &str,
        settings: &ProjectWorktreeSettings,
    ) -> Result<(), RapError> {
        if settings.setup_timeout_seconds < 1 {
            return Err(RapError::InvalidInput(
                "the setup time limit must be positive",
            ));
        }
        if settings.setup_command.len() > 4000 {
            return Err(RapError::InvalidInput("the setup command is too long"));
        }
        if !settings
            .seed_paths
            .iter()
            .flatten()
            .all(|p| is_seed_path(p))
        {
            return Err(RapError::InvalidInput(
                "a seed folder must be a relative path inside the project",
            ));
        }
        self.write(|tx| {
            tx.execute(
                "INSERT INTO board_worktree_projects
                        (project_id, setup_command, setup_timeout_seconds, seed_paths, seed_explicit)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (project_id) DO UPDATE SET
                    setup_command = excluded.setup_command,
                    setup_timeout_seconds = excluded.setup_timeout_seconds,
                    seed_paths = excluded.seed_paths,
                    seed_explicit = excluded.seed_explicit",
                params![
                    project_id,
                    settings.setup_command,
                    settings.setup_timeout_seconds,
                    settings.seed_paths.as_deref().unwrap_or_default().join("\n"),
                    settings.seed_paths.is_some(),
                ],
            )?;
            Ok(())
        })
    }

    /// Keeps how a worktree's setup ended: its exit code and the end of its output.
    pub(super) fn record_worktree_setup(
        &self,
        project_id: &str,
        task_id: i64,
        exit: Option<i32>,
        log: &str,
    ) -> Result<(), RapError> {
        self.write(|tx| {
            tx.execute(
                "UPDATE board_worktrees SET setup_exit = ?3, setup_log = ?4
                 WHERE project_id = ?1 AND task_id = ?2",
                params![project_id, task_id, exit, log],
            )?;
            Ok(())
        })
    }
}
