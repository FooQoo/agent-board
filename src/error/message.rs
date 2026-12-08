use super::{CliError, FileAction, language_name};

impl CliError {
    /// One-line summary of what went wrong.
    pub fn message(&self) -> String {
        match self {
            CliError::ProjectNotFound { .. } => "project not found.".to_string(),
            CliError::FolderBoundElsewhere { .. } => {
                "this folder already belongs to another project.".to_string()
            }
            CliError::FolderUnbound { .. } => "this folder is not bound to a project.".to_string(),
            CliError::BoundProjectMissing { .. } => {
                "the project bound to this folder no longer exists.".to_string()
            }
            CliError::ProjectNameExists { name } => {
                format!("project \"{name}\" already exists.")
            }
            CliError::TaskNotFound { id } => format!("task #{id} not found."),
            CliError::ResultPlanNotFound { id, plan } => {
                format!("task #{id} has no result plan {plan}.")
            }
            CliError::ResultPlanDelivered { id, plan, version } => {
                format!(
                    "result plan {plan} of task #{id} is already delivered by result v{version}."
                )
            }
            CliError::FinalResultHeld {
                id,
                question_id,
                unmet,
            } => format!(
                "the final result of task #{id} was held because acceptance conditions are not met ({}); question {question_id} asks the person what to do.",
                unmet.join(", ")
            ),
            CliError::TaskArchived { id } => format!("task #{id} is archived."),
            CliError::TaskNotArchived { id } => format!("task #{id} is not archived."),
            CliError::NoReleaseVersion => "the project has no release version.".into(),
            CliError::ArchiveTargetsChanged => "archive targets changed.".into(),
            CliError::TaskDocumentChanged { .. } => "task document changed after review.".into(),
            CliError::AttachmentNotFound { id } => format!("attachment {id} not found."),
            CliError::AttachmentLimitExceeded => "attachment limits were exceeded.".into(),
            CliError::EpicIdTaken { id } => format!("epic {id} already exists."),
            CliError::EpicNotFound { id } => format!("epic {id} not found."),
            CliError::EpicInUse { id } => format!("epic {id} is used by tasks."),
            CliError::EpicOpenEnded { id } => format!("epic {id} cannot be deleted."),
            CliError::InvalidArgument { message, .. } => message.clone(),
            CliError::InvalidValue { field, .. } => format!("{field} is invalid."),
            CliError::InvalidStateForColumn { id, state, .. } => {
                format!("cannot set #{id} to {state}.")
            }
            CliError::InvalidStateForAssignee => "state is invalid for this assignee.".into(),
            CliError::InvalidStateChange { from, to } => {
                format!("cannot change the state from {from} to {to}.")
            }
            CliError::TaskIsDraft { id } => {
                format!("task #{id} is a draft and read-only for agents.")
            }
            CliError::TaskInBacklog { id } => {
                format!("task #{id} is in the Backlog and has not been sent to Todo.")
            }
            CliError::EpicIsDraft { id } => {
                format!("epic {id} is a draft and read-only for the CLI.")
            }
            CliError::SendWithOpenQuestions { ids } => {
                format!("the plan has open questions: {}.", ids.join(", "))
            }
            CliError::NotConnected => "This session is not connected to an agent.".to_string(),
            CliError::NotAssignee { id } => {
                format!("Task #{id} is not assigned to this session's agent.")
            }
            CliError::AgentInUse { agent } => {
                format!("Agent {agent} still has a Doing task or an active connection.")
            }
            CliError::AgentNotFound { agent } => format!("There is no agent {agent}."),
            CliError::AgentNameTaken { name } => {
                format!("Another agent is already named {name}.")
            }
            CliError::NoAgentForRole { role } => format!("No agent has the {role} role."),
            CliError::HumanOnly { action } => format!("{action} is for a person only."),
            CliError::AiOnly { action } => format!("{action} is for an agent only."),
            CliError::OrchestratorRefused { reason } => {
                format!("the request to become an orchestrator was refused ({reason}).")
            }
            CliError::ReturnRefused { reason } => {
                format!("the report was not written ({reason}).")
            }
            CliError::NoteTargetClosed { id } => {
                format!("task #{id} is done or archived and takes no note.")
            }
            CliError::TaskIsDone { id } => {
                format!("task #{id} is done and read-only for agents.")
            }
            CliError::AcceptanceUnmet { id, unmet } => format!(
                "task #{id} has unmet acceptance conditions: {}.",
                unmet.join(", ")
            ),
            CliError::AcceptanceRequired { id } => format!(
                "task #{id} has no acceptance conditions, so it cannot go to Todo or Doing."
            ),
            CliError::TaskNotDraft { id } => format!("task #{id} is not a draft."),
            CliError::InvalidStateForDraft { id, state } => {
                format!("cannot make #{id} a draft while it is {state}.")
            }
            CliError::QuestionsUnanswered { id } => {
                format!("task #{id} waits for answers to its questions.")
            }
            CliError::QuestionAnswered { ids } => {
                format!("{} already answered.", ids.join(", "))
            }
            CliError::QuestionWithdrawn { ids } => {
                format!("{} withdrawn.", ids.join(", "))
            }
            CliError::StartBlockedByQuestions { ids } => {
                format!("cannot send while {} has no answer.", ids.join(", "))
            }
            CliError::MessageNotFound { id } => format!("message {id} not found."),
            CliError::MessageClosed { id } => {
                format!("message {id} already has its reply.")
            }
            CliError::MessageStillOpen { id } => {
                format!("message {id} still waits for an answer or an agent.")
            }
            CliError::MessageTypeMismatch { id, expected } => {
                format!("{id} is not a {expected}.")
            }
            CliError::RequestAccepted { id } => format!("request {id} was already accepted."),
            CliError::AnswerAccepted { id } => {
                format!("the answer of {id} was already accepted.")
            }
            CliError::QuestionOpen { id } => format!("question {id} has no answer yet."),
            CliError::RequestWithdrawn { id } => format!("request {id} was withdrawn."),
            CliError::TaskStatusChanged { id, current } => {
                format!("task #{id} is now {current}.")
            }
            CliError::CardRunning { id } => format!("Card #{id} is running on the board."),
            CliError::EpicCardRunning { id } => format!("Card #{id} is running."),
            CliError::PlannedVersionChanged { id, .. } => {
                format!("the planned version of task #{id} changed.")
            }
            CliError::ConfirmationRequired { operation } => {
                format!("{operation} needs confirmation from a human.")
            }
            CliError::FileError { action, file, .. } => match action {
                FileAction::Read => format!("cannot read {file}."),
                FileAction::Write => format!("cannot write {file}."),
            },
            CliError::FileInvalid { file, .. } => format!("{file} is not valid."),
            CliError::FileUnreadable { file, .. } => format!("cannot read {file}."),
            CliError::FormatUnsupported { file, .. } => {
                format!("{file} has an unsupported format version.")
            }
            CliError::ChoiceUnknown { .. } => "the choice is not part of this question.".into(),
            CliError::ContentLanguageMismatch { language, .. } => format!(
                "the text is not in the board's language ({}).",
                language_name(language)
            ),
            CliError::DatabaseBusy => "the board is busy.".to_string(),
            CliError::DatabaseError { .. } => "cannot open the board.".to_string(),
            CliError::RequestInvalid { .. } => "the request is invalid.".to_string(),
            CliError::RecordNotFound { .. } => "the record was not found.".to_string(),
            CliError::Refused { .. } => "the request was refused.".to_string(),
            CliError::ServerFailed { .. } => "the server failed.".to_string(),
            CliError::AlreadyServing { .. } => "the board is already being served.".to_string(),
            CliError::PortInUse { port, .. } => format!("port {port} is already in use."),
            CliError::LocalNetworkDenied => {
                "local network connections are not allowed.".to_string()
            }
            CliError::BoardUnavailable { .. } => "the board is unavailable.".to_string(),
            CliError::CursorInvalid { .. } => "the cursor is invalid.".to_string(),
            CliError::DocsPathInvalid { .. } => "the document path is invalid.".to_string(),
            CliError::DocsNotFound { path } => format!("document {path} not found."),
            CliError::DocsNotMarkdown { path } => format!("{path} is not a Markdown file."),
            CliError::DocsTooLarge { path, .. } => format!("{path} is too large."),
            CliError::DocsNotUtf8 { path } => format!("{path} is not UTF-8 text."),
            CliError::DocsAssetType { path } => format!("{path} is not a supported image."),
            CliError::DocsNotImplemented => {
                "this document operation is not available yet.".to_string()
            }
            CliError::DocsOpenFailed { .. } => "cannot open the Docs folder.".to_string(),
            CliError::ReleaseDocRefused { file, .. } => format!("did not write {file}."),
            CliError::RemoteUnavailable { .. } => {
                "the ngrok connection is not available.".to_string()
            }
            CliError::InvalidDomain => "the ngrok domain is not valid.".to_string(),
            CliError::KeychainUnavailable { .. } => {
                "secure storage on this computer is not available.".to_string()
            }
            CliError::BrowserOpenFailed { .. } => "cannot open the browser.".to_string(),
            CliError::ProjectHasNoFolder { .. } => "the project has no bound folder.".to_string(),
            CliError::SpecFeatureInvalid { feature } => {
                format!("feature id \"{feature}\" is invalid.")
            }
            CliError::SpecEntryRequired { feature } => {
                format!("feature {feature} has no entry to read.")
            }
            CliError::SpecEntryNotFound { commit, .. } => {
                format!("no entry exists in the scope at commit {commit}.")
            }
            CliError::SpecCommitNotFound { commit } => format!("commit \"{commit}\" not found."),
            CliError::SpecNotARepository { folder } => {
                format!("{folder} is not inside a git repository.")
            }
            CliError::SpecFolderNotBound { folder, .. } => {
                format!("{folder} is not a bound folder of the project.")
            }
            CliError::SpecGitFailed { .. } => "git could not finish.".to_string(),
            CliError::SpecPathExcluded { path, reason } => {
                format!("{path} is excluded from the scope ({reason}).")
            }
            CliError::SpecPathNotFound { path, commit } => {
                format!("{path} is not tracked at commit {commit}.")
            }
            CliError::SpecLinesOutOfRange {
                path,
                requested,
                lines,
            } => format!("{path} has {lines} lines; lines {requested} are out of range."),
            CliError::SpecReadTooLarge { detail } => {
                format!("too much to read at once: {detail}.")
            }
            CliError::SpecDraftInvalid { .. } => "the draft cannot be checked.".to_string(),
            CliError::SpecDraftUnchecked { draft, problems } => {
                format!("the draft {draft} has {problems} problem(s) in spec check.")
            }
            CliError::SpecSaveConflict { path, .. } => {
                format!("{path} was not saved.")
            }
        }
    }
}
