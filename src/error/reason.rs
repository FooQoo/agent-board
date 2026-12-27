use super::{CliError, PortHolder, language_name};

impl CliError {
    /// What to do about it, or why it happened.
    pub fn reason(&self) -> String {
        match self {
            CliError::ProjectNotFound { project } => format!(
                "No project matches \"{project}\". Run \"agboard project ls\" to see the projects."
            ),
            CliError::ProjectNameExists { .. } => {
                "Project names must be unique. Choose another name.".to_string()
            }
            CliError::FolderBoundElsewhere { .. } => {
                "A folder belongs to one project. Choose another folder.".to_string()
            }
            CliError::FolderUnbound { .. } => {
                "Create a project here with \"agboard project create NAME\", or bind this folder with \"agboard project bind NAME\".".to_string()
            }
            CliError::BoundProjectMissing { .. } => {
                "Bind this folder to a project with \"agboard project bind NAME\".".to_string()
            }
            CliError::TaskNotFound { id } => {
                format!("No task has ID {id}. Run \"agboard ls\" to see the tasks.")
            }
            CliError::ResultPlanNotFound { id, .. } => {
                format!("Run \"agboard show {id} --json\" and use an ID from resultPlans.")
            }
            CliError::ResultPlanDelivered { .. } => {
                "Pick a plan whose deliveredResultVersion is null, or record the result without --plan."
                    .into()
            }
            CliError::TaskArchived { .. } => "Restore the task before editing it.".into(),
            CliError::TaskNotArchived { .. } => "Only an archived task can be deleted here.".into(),
            CliError::NoReleaseVersion => {
                "Set one with \"version release <VERSION>\", or name a version.".into()
            }
            CliError::ArchiveTargetsChanged => "Read the latest Done tasks and confirm the archive again.".into(),
            CliError::TaskDocumentChanged { .. } => "Read the latest task document and confirm it again.".into(),
            CliError::AttachmentNotFound { .. } => "The attachment does not belong to this task.".into(),
            CliError::AttachmentLimitExceeded => "A task may contain at most 20 images and 50 MiB in total.".into(),
            CliError::EpicIdTaken { .. } => "Choose another EPIC-ID.".into(),
            CliError::EpicNotFound { .. } => "No epic has this EPIC-ID in the project.".into(),
            CliError::EpicInUse { .. } => "Move or clear the tasks that belong to this epic first.".into(),
            CliError::EpicOpenEnded { .. } => "The BUG and ENHANCEMENT epics sort bug reports and improvements and are kept. You can still change their names and colors.".into(),
            CliError::InvalidArgument { command, .. } => match command {
                Some(command) => format!("Run \"agboard {command} --help\" for usage."),
                None => "Run \"agboard --help\" for usage.".to_string(),
            },
            CliError::InvalidValue { reason, .. } => reason.clone(),
            CliError::InvalidStateForColumn { id, column, .. } => format!(
                "Only tasks in Doing can be running or paused. #{id} is in {column}."
            ),
            CliError::InvalidStateForAssignee => {
                "Only an AI-owned task in Doing can be running or paused.".into()
            }
            CliError::InvalidStateChange { .. } => {
                "In Doing a task goes from idle to running, from running to paused, and from paused to running. Move the card to change the other states.".into()
            }
            CliError::TaskIsDraft { .. } => {
                "Wait for the user to finalize it, then try again.".into()
            }
            CliError::TaskInBacklog { .. } => {
                "Send it to Todo first (agboard mv <id> todo --actor human), then try again.".into()
            }
            CliError::EpicIsDraft { .. } => {
                "Wait for the user to finalize it, then try again.".into()
            }
            CliError::SendWithOpenQuestions { .. } => {
                "Check the questions, then send again with --force (the API takes ack: true)."
                    .into()
            }
            CliError::HumanOnly { .. } => {
                "Ask the user to do this in the web UI or run it with --actor human.".into()
            }
            CliError::TaskIsDone { .. } => {
                "A person must move the task out of Done before you can change it.".into()
            }
            CliError::AcceptanceUnmet { .. } => {
                "Mark each condition done once it is verified, or ask a person to move the task.".into()
            }
            CliError::AcceptanceRequired { .. } => {
                "Add at least one acceptance condition that states the finished behavior, then send or move the card again.".into()
            }
            CliError::TaskNotDraft { id } => {
                format!("Only a draft can be saved or finalized this way. #{id} is not a draft.")
            }
            CliError::InvalidStateForDraft { id, .. } => format!(
                "Only tasks whose agent status is idle can become drafts. #{id} is not idle."
            ),
            CliError::MessageNotFound { .. } => {
                "Run \"agboard message ls --status all\" to see the messages of the project.".into()
            }
            CliError::TaskStatusChanged { .. } => {
                "Another change moved the task first. Check its current status and move it again."
                    .into()
            }
            CliError::PlannedVersionChanged { .. } => {
                "Another change set the planned version first. Read the task again and choose the version again."
                    .into()
            }
            CliError::ConfirmationRequired { .. } => {
                "Run this command yourself in a terminal. Agents cannot delete tasks or projects, or replace a board."
                    .to_string()
            }
            CliError::FileError { reason, .. } => reason.clone(),
            CliError::FileInvalid { field, reason, .. } => {
                if field.is_empty() {
                    reason.clone()
                } else {
                    format!("{field}: {reason}")
                }
            }
            CliError::FileUnreadable { reason, .. } => reason.clone(),
            CliError::FormatUnsupported {
                version, expected, ..
            } => format!(
                "Only formatVersion {expected} is supported, found {version}. The file is not converted."
            ),
            CliError::ContentLanguageMismatch { language, line } => format!(
                "The board's saved language is {}, and this line of the new text is not in it: \"{line}\". Nothing was saved. Rewrite the new text in {}, keeping quotes, names, code, and identifiers as they are, and run the command again.",
                language_name(language),
                language_name(language)
            ),
            CliError::DatabaseBusy => "Another agboard command is writing. Try again.".to_string(),
            CliError::DatabaseError { reason } | CliError::Refused { reason } => reason.clone(),
            CliError::AlreadyServing { port, auto: false } => {
                format!("Open http://127.0.0.1:{port}/ or stop the other \"agboard serve\".")
            }
            CliError::AlreadyServing { port, auto: true } => format!(
                "A server started automatically is running at http://127.0.0.1:{port}/. Run \"agboard serve -d\" to keep it running, or stop it with \"agboard stop\"."
            ),
            CliError::PortInUse { port, holder } => port_in_use_reason(*port, *holder),
            CliError::LocalNetworkDenied => LOCAL_NETWORK_DENIED.to_string(),
            CliError::BoardUnavailable { reason } => reason.clone(),
            CliError::CursorInvalid { reason } => reason.clone(),
            CliError::DocsPathInvalid { reason } => reason.clone(),
            CliError::DocsNotFound { .. } => {
                "No such file in the project's Docs. Choose a file from the tree.".to_string()
            }
            CliError::DocsNotMarkdown { .. } => {
                "Only files ending in .md or .mdx can be opened.".to_string()
            }
            CliError::DocsTooLarge { limit, .. } => {
                format!("Files larger than {limit} bytes cannot be opened here.")
            }
            CliError::DocsNotUtf8 { .. } => {
                "Only UTF-8 text can be opened here. The file is not changed.".to_string()
            }
            CliError::DocsAssetType { .. } => {
                "Only PNG, JPEG, WebP, GIF, AVIF and SVG images are served.".to_string()
            }
            CliError::DocsNotImplemented => {
                "The Docs API is still being built. Try again in a later version.".to_string()
            }
            CliError::DocsOpenFailed { reason } => reason.clone(),
            CliError::ReleaseDocRefused { reason, .. } => reason.clone(),
            CliError::RemoteUnavailable { reason } => reason.clone(),
            CliError::BrowserOpenFailed { url, reason } => {
                format!("{reason} Open {url} in your browser yourself.")
            }
            CliError::ProjectHasNoFolder { project } => format!(
                "Bind a folder to project {project} with \"agboard project bind\" in that folder."
            ),
            CliError::SpecFeatureInvalid { .. } => "A feature id starts with an upper-case letter and has only upper-case letters, digits, and underscores, such as AUTH_LOGIN.".to_string(),
            CliError::SpecEntryRequired { .. } => "Name the code to read with --entry PATH (a repository-relative file or folder), once for each entry.".to_string(),
            CliError::SpecEntryNotFound { entries, .. } => format!(
                "Every entry was missing or fully excluded: {}. Check the paths with git ls-tree, or name others with --entry.",
                entries.join("; ")
            ),
            CliError::SpecCommitNotFound { .. } => "Give a commit, tag, or branch of the repository with --commit, or leave it out to use HEAD.".to_string(),
            CliError::SpecNotARepository { .. } => "Bind a folder inside a git repository to the project, or choose one with --folder.".to_string(),
            CliError::SpecFolderNotBound { project, .. } => format!(
                "Choose a folder bound to project {project} (see \"agboard project ls\"), or bind it with \"agboard project bind\"."
            ),
            CliError::SpecGitFailed { reason } => reason.clone(),
            CliError::SpecPathExcluded { .. } => "Files that hold secrets, dependencies, generated output, binaries, or more than 1 MiB are never read. Name a source file, test, or document instead.".to_string(),
            CliError::SpecPathNotFound { .. } => "Only files committed at the commit can be read; uncommitted and untracked files are not. Check the path with git ls-tree, or give another commit with --commit.".to_string(),
            CliError::SpecLinesOutOfRange { .. } => "Give lines inside the file, as FILE:START-END with 1 <= START <= END <= the number of lines, or leave the range out to read the whole file.".to_string(),
            CliError::SpecReadTooLarge { .. } => "Narrow the targets: name fewer files or folders, or give line ranges with FILE:START-END. One read is at most 100 files and 1 MiB.".to_string(),
            CliError::SpecDraftInvalid { reason } => reason.clone(),
            CliError::SpecDraftUnchecked { .. } => "Only a draft that passes spec check is saved. Fix it until spec check prints Result: OK, then save again. Nothing was written.".to_string(),
            CliError::SpecSaveConflict { detail, .. } => format!(
                "{detail} Nothing was written. Run spec scope again, review the draft against the spec file as it is now, and save with its new destination revision."
            ),
        }
    }
}

/// Why `agboard` cannot listen on or reach 127.0.0.1, and the fix for Codex.
const LOCAL_NETWORK_DENIED: &str = "This environment does not allow local network connections, so the Agent Board server cannot be started or reached. In Codex, run \"agboard setup\" to allow agboard to run outside the sandbox.";

fn port_in_use_reason(port: u16, holder: PortHolder) -> String {
    match holder {
        PortHolder::AgentBoard { pid } => format!(
            "Port {port} is used by another Agent Board server (pid {pid}) with a different data folder. Choose another port with --port."
        ),
        PortHolder::OtherProgram => {
            format!("Port {port} is used by another program. Choose another port with --port.")
        }
        PortHolder::Unknown => "Choose another port with --port.".to_string(),
    }
}
