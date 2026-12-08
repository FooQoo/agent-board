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
            CliError::FinalResultHeld { question_id, .. } => format!(
                "Nothing was recorded. Wait for the answer with \"agboard message wait {question_id}\", or meet the conditions and record the final result again. Do not retry in a loop."
            ),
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
            CliError::NotConnected => {
                "Only a session the board started can write. Ask the user to start the work from the board, or stop writing from this session."
                    .into()
            }
            CliError::NotAssignee { .. } => {
                "Pick a task of your own agent or an unassigned one.".into()
            }
            CliError::AgentInUse { .. } => {
                "Hand its Doing tasks to another agent, then stop its run.".into()
            }
            CliError::AgentNotFound { .. } => "List the agents with agboard agent ls.".into(),
            CliError::AgentNameTaken { .. } => "Choose another name.".into(),
            CliError::NoAgentForRole { role } => {
                format!("Give an agent the {role} role in settings.")
            }
            CliError::HumanOnly { action } if action.contains("approval request") => {
                "Only the user can approve or deny it, on the board. Wait for the answer.".into()
            }
            CliError::HumanOnly { .. } => {
                "Ask the user to do this in the web UI or run it with --actor human.".into()
            }
            CliError::OrchestratorRefused { reason } => match reason.as_str() {
                "board_session" => "A session the board started works as its card's agent and cannot become an orchestrator. Open your own chat and run it there.".into(),
                "no_session" => "Run it inside a Claude Code or Codex session you opened yourself.".into(),
                _ => "Wait until the user answers an open request or it expires after 10 minutes, then ask again.".into(),
            },
            CliError::ReturnRefused { reason } => match reason.as_str() {
                "board_session" => "A session the board started writes only its own card. Return the report from a chat you opened yourself.".into(),
                "no_session" => "Run it inside a Claude Code or Codex session you opened yourself, so the user can approve this one report.".into(),
                "too_many_requests" => "Wait until the user answers an open request or it expires after 10 minutes, then run the same command again.".into(),
                "changed" => "The approval was for another report or card. Nothing was written; run the command again to ask for this report.".into(),
                "expired" => "The approval ran out before the report was written. Nothing was written; run the same command again to ask again.".into(),
                _ => "The user has not approved this report. Nothing was written; run the same command again to ask.".into(),
            },
            CliError::AiOnly { .. } => {
                "An agent does this with --actor ai; a person has no way to do it.".into()
            }
            CliError::NoteTargetClosed { .. } => {
                "Send the note to a card that is not Done, or send it without a card.".into()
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
            CliError::QuestionsUnanswered { .. } => {
                "Wait for the answers with \"agboard message wait\", or see the questions with \"agboard message ls --task ID\".".into()
            }
            CliError::QuestionAnswered { .. } => {
                "The first recorded answer is kept. Compare it with the answer you have, and ask again if they differ.".into()
            }
            CliError::QuestionWithdrawn { .. } => {
                "A withdrawn question takes no answer. Ask a new question if one is still needed.".into()
            }
            CliError::StartBlockedByQuestions { .. } => {
                "Answer the questions (the board, or \"agboard message answer\"), then send again.".into()
            }
            CliError::MessageNotFound { .. } => {
                "Run \"agboard message ls --status all\" to see the messages of the project.".into()
            }
            CliError::MessageClosed { .. } => {
                "The message already has its reply; there is nothing to withdraw.".into()
            }
            CliError::MessageStillOpen { .. } => {
                "Answer the question or withdraw the request first, then set it aside.".into()
            }
            CliError::MessageTypeMismatch { expected, .. } => {
                format!("Name a {expected} for this command.")
            }
            CliError::RequestAccepted { .. } => {
                "Another agent accepted this request first. Leave it to that agent.".into()
            }
            CliError::AnswerAccepted { .. } => {
                "An agent took this answer in before. Read it with \"agboard message show ID\".".into()
            }
            CliError::QuestionOpen { .. } => {
                "Only an answered question can be accepted. Wait for the answer with \"agboard message wait\"."
                    .into()
            }
            CliError::RequestWithdrawn { .. } => {
                "The person withdrew this request. Nothing is written to a withdrawn request.".into()
            }
            CliError::TaskStatusChanged { .. } => {
                "Another change moved the task first. Check its current status and move it again."
                    .into()
            }
            CliError::CardRunning { .. } => {
                "The board is running this card. Stop the run, then change the agent again.".into()
            }
            CliError::EpicCardRunning { .. } => {
                "The cards of an epic share one agent. Stop the running card, then change the agent again."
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
            CliError::ChoiceUnknown { .. } => {
                "Choose one of the choices of the question.".into()
            }
            CliError::ContentLanguageMismatch { language, line } => format!(
                "The board's saved language is {}, and this line of the new text is not in it: \"{line}\". Nothing was saved. Rewrite the new text in {}, keeping quotes, names, code, and identifiers as they are, and run the command again.",
                language_name(language),
                language_name(language)
            ),
            CliError::DatabaseBusy => "Another agboard command is writing. Try again.".to_string(),
            CliError::DatabaseError { reason }
            | CliError::RequestInvalid { reason }
            | CliError::RecordNotFound { reason }
            | CliError::Refused { reason }
            | CliError::ServerFailed { reason } => reason.clone(),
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
            CliError::InvalidDomain => "Give a host name only, such as example.ngrok-free.dev, without https://, a path, or a port.".to_string(),
            CliError::KeychainUnavailable { reason } => reason.clone(),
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

#[cfg(test)]
mod tests {
    use crate::error::CliError;

    #[test]
    fn an_approval_request_is_never_answered_with_actor_human() {
        let approval = CliError::HumanOnly {
            action: "answering the approval request Q-1".into(),
        };
        assert!(!approval.reason().contains("--actor human"));
        assert!(approval.reason().contains("on the board"));
        let other = CliError::HumanOnly {
            action: "start".into(),
        };
        assert!(other.reason().contains("--actor human"));
    }

    #[test]
    fn a_refusal_without_a_chat_says_to_open_one() {
        let e = CliError::OrchestratorRefused {
            reason: "no_session".into(),
        };
        assert!(e.reason().contains("Claude Code or Codex"));
    }
}
