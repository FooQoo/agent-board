//! Carrying out a plan: the shared folder is created, then the settings files
//! are written, all or none.

use std::fs;

use super::prepare::Prepared;
use super::report::{AgentReport, FileReport, SetupReport, Status};
use super::{apply, env};
use crate::error::{CliError, FileAction};

/// Runs the plan, or reports it when the plan is a dry run.
pub fn execute(prepared: Prepared) -> Result<SetupReport, CliError> {
    let targets: Vec<_> = prepared
        .agents
        .iter()
        .flat_map(|plan| plan.targets.iter().cloned())
        .collect();
    let mut backups = if prepared.dry_run {
        vec![None; targets.len()]
    } else {
        fs::create_dir_all(&prepared.shared_dir).map_err(|error| CliError::FileError {
            action: FileAction::Write,
            file: env::display(&prepared.shared_dir),
            reason: error.to_string(),
        })?;
        apply::apply(&targets)?
    }
    .into_iter();

    let mut agents = Vec::new();
    for plan in &prepared.agents {
        let files: Vec<FileReport> = plan
            .targets
            .iter()
            .map(|target| FileReport {
                path: target.config_path.clone(),
                status: match (&target.planned, prepared.dry_run) {
                    (None, _) => Status::Unchanged,
                    (Some(_), true) => Status::Planned,
                    (Some(_), false) => Status::Updated,
                },
                changes: target.changes.clone(),
                backup_path: backups.next().flatten(),
            })
            .collect();
        let status = files
            .iter()
            .map(|file| file.status)
            .find(|status| *status != Status::Unchanged)
            .unwrap_or(Status::Unchanged);
        agents.push(AgentReport {
            agent: plan.agent,
            status,
            files,
            manual: plan.manual.clone(),
            full_access: plan.full_access,
        });
    }
    Ok(SetupReport {
        data_dir: prepared.data_dir,
        shared_dir: prepared.shared_dir,
        dry_run: prepared.dry_run,
        agents,
    })
}
