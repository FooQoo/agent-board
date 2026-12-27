use super::CliError;

impl CliError {
    /// Machine-readable error code (snake_case).
    pub fn code(&self) -> &'static str {
        match self {
            CliError::ProjectNotFound { .. } => "project_not_found",
            CliError::ProjectNameExists { .. } => "project_name_exists",
            CliError::FolderBoundElsewhere { .. } => "folder_bound_elsewhere",
            CliError::FolderUnbound { .. } => "folder_unbound",
            CliError::BoundProjectMissing { .. } => "bound_project_missing",
            CliError::TaskNotFound { .. } => "task_not_found",
            CliError::ResultPlanNotFound { .. } => "result_plan_not_found",
            CliError::ResultPlanDelivered { .. } => "result_plan_delivered",
            CliError::TaskArchived { .. } => "task_archived",
            CliError::TaskNotArchived { .. } => "task_not_archived",
            CliError::NoReleaseVersion => "no_release_version",
            CliError::ArchiveTargetsChanged => "archive_targets_changed",
            CliError::TaskDocumentChanged { .. } => "task_document_changed",
            CliError::AttachmentNotFound { .. } => "attachment_not_found",
            CliError::AttachmentLimitExceeded => "attachment_limit_exceeded",
            CliError::EpicIdTaken { .. } => "epic_id_taken",
            CliError::EpicNotFound { .. } => "epic_not_found",
            CliError::EpicInUse { .. } => "epic_in_use",
            CliError::EpicOpenEnded { .. } => "epic_open_ended",
            CliError::InvalidArgument { .. } => "invalid_argument",
            CliError::InvalidValue { .. } => "invalid_value",
            CliError::InvalidStateForColumn { .. } => "invalid_state_for_column",
            CliError::InvalidStateForAssignee => "invalid_state_for_assignee",
            CliError::InvalidStateChange { .. } => "invalid_state_change",
            CliError::TaskIsDraft { .. } => "task_is_draft",
            CliError::TaskInBacklog { .. } => "task_in_backlog",
            CliError::EpicIsDraft { .. } => "epic_is_draft",
            CliError::SendWithOpenQuestions { .. } => "send_with_open_questions",
            CliError::HumanOnly { .. } => "human_only",
            CliError::TaskIsDone { .. } => "task_is_done",
            CliError::AcceptanceUnmet { .. } => "acceptance_unmet",
            CliError::AcceptanceRequired { .. } => "acceptance_required",
            CliError::TaskNotDraft { .. } => "task_not_draft",
            CliError::InvalidStateForDraft { .. } => "invalid_state_for_draft",
            CliError::MessageNotFound { .. } => "message_not_found",
            CliError::TaskStatusChanged { .. } => "task_status_changed",
            CliError::PlannedVersionChanged { .. } => "planned_version_changed",
            CliError::ConfirmationRequired { .. } => "confirmation_required",
            CliError::FileError { .. } => "file_error",
            CliError::FileInvalid { .. } => "file_invalid",
            CliError::FileUnreadable { .. } => "file_unreadable",
            CliError::FormatUnsupported { .. } => "format_unsupported",
            CliError::ContentLanguageMismatch { .. } => "content_language_mismatch",
            CliError::DatabaseBusy => "database_busy",
            CliError::DatabaseError { .. } => "database_error",
            CliError::AlreadyServing { .. } => "already_serving",
            CliError::PortInUse { .. } => "port_in_use",
            CliError::LocalNetworkDenied => "local_network_denied",
            CliError::BoardUnavailable { .. } => "board_unavailable",
            CliError::CursorInvalid { .. } => "cursor_invalid",
            CliError::DocsPathInvalid { .. } => "docs_path_invalid",
            CliError::DocsNotFound { .. } => "docs_not_found",
            CliError::DocsNotMarkdown { .. } => "docs_not_markdown",
            CliError::DocsTooLarge { .. } => "docs_too_large",
            CliError::DocsNotUtf8 { .. } => "docs_not_utf8",
            CliError::DocsAssetType { .. } => "docs_asset_type",
            CliError::DocsNotImplemented => "docs_not_implemented",
            CliError::DocsOpenFailed { .. } => "docs_open_failed",
            CliError::ReleaseDocRefused { .. } => "release_doc_refused",
            CliError::RemoteUnavailable { .. } => "remote_unavailable",
            CliError::BrowserOpenFailed { .. } => "browser_open_failed",
            CliError::ProjectHasNoFolder { .. } => "project_has_no_folder",
            CliError::SpecFeatureInvalid { .. } => "spec_feature_invalid",
            CliError::SpecEntryRequired { .. } => "spec_entry_required",
            CliError::SpecEntryNotFound { .. } => "spec_entry_not_found",
            CliError::SpecCommitNotFound { .. } => "spec_commit_not_found",
            CliError::SpecNotARepository { .. } => "spec_not_a_repository",
            CliError::SpecFolderNotBound { .. } => "spec_folder_not_bound",
            CliError::SpecGitFailed { .. } => "spec_git_failed",
            CliError::SpecPathExcluded { .. } => "spec_path_excluded",
            CliError::SpecPathNotFound { .. } => "spec_path_not_found",
            CliError::SpecLinesOutOfRange { .. } => "spec_lines_out_of_range",
            CliError::SpecReadTooLarge { .. } => "spec_read_too_large",
            CliError::SpecDraftInvalid { .. } => "spec_draft_invalid",
            CliError::SpecDraftUnchecked { .. } => "spec_draft_unchecked",
            CliError::SpecSaveConflict { .. } => "spec_save_conflict",
            CliError::Refused { .. } => "conflict",
        }
    }

    /// Process exit code for this error.
    pub fn exit_code(&self) -> i32 {
        match self {
            CliError::ProjectNotFound { .. } => 4,
            CliError::ProjectNameExists { .. } => 2,
            CliError::FolderBoundElsewhere { .. } => 2,
            CliError::FolderUnbound { .. } | CliError::BoundProjectMissing { .. } => 4,
            CliError::TaskNotFound { .. }
            | CliError::MessageNotFound { .. }
            | CliError::ResultPlanNotFound { .. } => 3,
            CliError::ResultPlanDelivered { .. } => 1,
            CliError::InvalidArgument { .. }
            | CliError::InvalidValue { .. }
            | CliError::ContentLanguageMismatch { .. }
            | CliError::SpecFeatureInvalid { .. }
            | CliError::SpecEntryRequired { .. }
            | CliError::SpecDraftInvalid { .. } => 2,
            CliError::InvalidStateForAssignee => 2,
            CliError::InvalidStateChange { .. } => 2,
            CliError::AcceptanceUnmet { .. } => 2,
            _ => 1,
        }
    }
}
