mod epic_open_ended;
mod language;
mod messages;
mod serve_reasons;

use super::*;

pub(super) fn all_errors() -> Vec<CliError> {
    vec![
        CliError::ProjectNotFound {
            project: "Alpha".into(),
        },
        CliError::ProjectNameExists {
            name: "Alpha".into(),
        },
        CliError::TaskNotFound { id: 7 },
        CliError::ResultPlanNotFound {
            id: 7,
            plan: "RP-9".into(),
        },
        CliError::ResultPlanDelivered {
            id: 7,
            plan: "RP-1".into(),
            version: 2,
        },
        CliError::InvalidArgument {
            message: "unexpected argument '--x'".into(),
            command: Some("add".into()),
        },
        CliError::InvalidValue {
            field: "title".into(),
            reason: "r".into(),
        },
        CliError::InvalidStateForColumn {
            id: 11,
            state: "running",
            column: "Todo",
        },
        CliError::InvalidStateForAssignee,
        CliError::InvalidStateChange {
            from: "running",
            to: "idle",
        },
        CliError::NoReleaseVersion,
        CliError::TaskIsDraft { id: 5 },
        CliError::TaskInBacklog { id: 5 },
        CliError::EpicIsDraft { id: "E".into() },
        CliError::SendWithOpenQuestions {
            ids: vec!["Q-1".into()],
        },
        CliError::HumanOnly {
            action: "start".into(),
        },
        CliError::NoteTargetClosed { id: 5 },
        CliError::TaskIsDone { id: 5 },
        CliError::AcceptanceUnmet {
            id: 5,
            unmet: vec!["AC-2".into()],
        },
        CliError::AcceptanceRequired { id: 5 },
        CliError::TaskNotDraft { id: 5 },
        CliError::InvalidStateForDraft {
            id: 6,
            state: "running",
        },
        CliError::QuestionsUnanswered { id: 5 },
        CliError::QuestionAnswered {
            ids: vec!["Q-1".into()],
        },
        CliError::QuestionWithdrawn {
            ids: vec!["Q-2".into()],
        },
        CliError::StartBlockedByQuestions {
            ids: vec!["Q-2".into()],
        },
        CliError::MessageNotFound { id: "Q-3".into() },
        CliError::MessageClosed { id: "Q-3".into() },
        CliError::MessageStillOpen { id: "Q-3".into() },
        CliError::MessageTypeMismatch {
            id: "Q-3".into(),
            expected: "request".into(),
        },
        CliError::RequestAccepted { id: "Q-4".into() },
        CliError::AnswerAccepted { id: "Q-4".into() },
        CliError::QuestionOpen { id: "Q-4".into() },
        CliError::RequestWithdrawn { id: "Q-4".into() },
        CliError::AiOnly {
            action: "withdrawing a question".into(),
        },
        CliError::OrchestratorRefused {
            reason: "board_session".into(),
        },
        CliError::ReturnRefused {
            reason: "not_approved".into(),
        },
        CliError::TaskStatusChanged {
            id: 5,
            current: "done",
        },
        CliError::CardRunning { id: 5 },
        CliError::EpicCardRunning { id: 5 },
        CliError::PlannedVersionChanged {
            id: 5,
            current: Some("v1".into()),
        },
        CliError::ConfirmationRequired {
            operation: "deleting a task".into(),
        },
        CliError::FileError {
            action: FileAction::Read,
            file: "a.json".into(),
            reason: "No such file or directory (os error 2)".into(),
        },
        CliError::FileInvalid {
            file: "projects/p/tasks/1/task.json".into(),
            field: "title".into(),
            reason: "Titles must be 1 to 100 characters on one line.".into(),
        },
        CliError::FileUnreadable {
            file: "projects/p/project.json".into(),
            reason: "Permission denied (os error 13)".into(),
        },
        CliError::FormatUnsupported {
            file: "workspace.json".into(),
            version: "2".into(),
            expected: 1,
        },
        CliError::ChoiceUnknown {
            question_id: "Q-1".into(),
            choice_id: "b".into(),
        },
        CliError::DatabaseBusy,
        CliError::DatabaseError {
            reason: "boom".into(),
        },
        CliError::AlreadyServing {
            port: 7420,
            auto: false,
        },
        CliError::PortInUse {
            port: 7420,
            holder: PortHolder::Unknown,
        },
        CliError::LocalNetworkDenied,
        CliError::BoardUnavailable {
            reason: "no running server".into(),
        },
        CliError::CursorInvalid {
            reason: "wrong project".into(),
        },
        CliError::DocsPathInvalid {
            reason: "Paths are relative and use /.".into(),
        },
        CliError::DocsNotFound {
            path: "a/b.md".into(),
        },
        CliError::DocsNotMarkdown {
            path: "a.txt".into(),
        },
        CliError::DocsTooLarge {
            path: "a.md".into(),
            limit: 2_097_152,
        },
        CliError::DocsNotUtf8 {
            path: "a.md".into(),
        },
        CliError::DocsAssetType {
            path: "a.svg".into(),
        },
        CliError::DocsNotImplemented,
        CliError::DocsOpenFailed {
            reason: "xdg-open is not installed".into(),
        },
        CliError::ReleaseDocRefused {
            file: "docs/release/v1.8.0.md".into(),
            reason: "The file changed while it was generated.".into(),
        },
        CliError::RemoteUnavailable {
            reason: "No server is running.".into(),
        },
        CliError::InvalidDomain,
        CliError::KeychainUnavailable {
            reason: "The keychain is not available.".into(),
        },
        CliError::BrowserOpenFailed {
            url: "http://127.0.0.1:7420/?project=0123456789abcdef0123456789abcdef".into(),
            reason: "Cannot start xdg-open: No such file or directory (os error 2).".into(),
        },
        CliError::ProjectHasNoFolder {
            project: "demo".into(),
        },
        CliError::SpecFeatureInvalid {
            feature: "auth".into(),
        },
        CliError::SpecEntryRequired {
            feature: "AUTH".into(),
        },
        CliError::SpecEntryNotFound {
            commit: "abc1234".into(),
            entries: vec![
                "src/a.rs (not found)".into(),
                "src/b.rs (only excluded files)".into(),
            ],
        },
        CliError::SpecCommitNotFound {
            commit: "nope".into(),
        },
        CliError::SpecNotARepository {
            folder: "/work".into(),
        },
        CliError::SpecFolderNotBound {
            folder: "/other".into(),
            project: "demo".into(),
        },
        CliError::SpecGitFailed {
            reason: "git timed out.".into(),
        },
    ]
}

#[test]
fn codes_and_exit_codes_follow_the_design_table() {
    let got: Vec<(&str, i32)> = all_errors()
        .iter()
        .map(|e| (e.code(), e.exit_code()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("project_not_found", 4),
            ("project_name_exists", 2),
            ("task_not_found", 3),
            ("result_plan_not_found", 3),
            ("result_plan_delivered", 1),
            ("invalid_argument", 2),
            ("invalid_value", 2),
            ("invalid_state_for_column", 1),
            ("invalid_state_for_assignee", 2),
            ("invalid_state_change", 2),
            ("no_release_version", 1),
            ("task_is_draft", 1),
            ("task_in_backlog", 1),
            ("epic_is_draft", 1),
            ("send_with_open_questions", 1),
            ("human_only", 1),
            ("note_target_closed", 2),
            ("task_is_done", 1),
            ("acceptance_unmet", 2),
            ("acceptance_required", 1),
            ("task_not_draft", 1),
            ("invalid_state_for_draft", 1),
            ("questions_unanswered", 1),
            ("question_answered", 1),
            ("question_withdrawn", 1),
            ("start_blocked_by_questions", 1),
            ("message_not_found", 3),
            ("message_closed", 1),
            ("message_still_open", 1),
            ("message_type_mismatch", 2),
            ("request_accepted", 1),
            ("answer_accepted", 1),
            ("question_open", 1),
            ("request_withdrawn", 1),
            ("ai_only", 1),
            ("orchestrator_refused", 1),
            ("return_refused", 1),
            ("task_status_changed", 1),
            ("card_running", 1),
            ("epic_card_running", 1),
            ("planned_version_changed", 1),
            ("confirmation_required", 1),
            ("file_error", 1),
            ("file_invalid", 1),
            ("file_unreadable", 1),
            ("format_unsupported", 1),
            ("choice_unknown", 2),
            ("database_busy", 1),
            ("database_error", 1),
            ("already_serving", 1),
            ("port_in_use", 1),
            ("local_network_denied", 1),
            ("board_unavailable", 1),
            ("cursor_invalid", 1),
            ("docs_path_invalid", 1),
            ("docs_not_found", 1),
            ("docs_not_markdown", 1),
            ("docs_too_large", 1),
            ("docs_not_utf8", 1),
            ("docs_asset_type", 1),
            ("docs_not_implemented", 1),
            ("docs_open_failed", 1),
            ("release_doc_refused", 1),
            ("remote_unavailable", 1),
            ("invalid_domain", 2),
            ("keychain_unavailable", 1),
            ("browser_open_failed", 1),
            ("project_has_no_folder", 1),
            ("spec_feature_invalid", 2),
            ("spec_entry_required", 2),
            ("spec_entry_not_found", 1),
            ("spec_commit_not_found", 1),
            ("spec_not_a_repository", 1),
            ("spec_folder_not_bound", 1),
            ("spec_git_failed", 1),
        ]
    );
}

#[test]
fn invalid_argument_without_command_points_to_top_level_help() {
    let e = CliError::InvalidArgument {
        message: "bad".into(),
        command: None,
    };
    assert_eq!(e.reason(), "Run \"agboard --help\" for usage.");
}

#[test]
fn write_file_error_says_cannot_write() {
    let e = CliError::FileError {
        action: FileAction::Write,
        file: "out.json".into(),
        reason: "denied".into(),
    };
    assert_eq!(e.message(), "cannot write out.json.");
}

#[test]
fn display_is_the_message() {
    assert_eq!(CliError::DatabaseBusy.to_string(), "the board is busy.");
}
